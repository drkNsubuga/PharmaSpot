//! Refunds are new entries. The original sale never changes.
use crate::{
    App, Error, Result, audit, new_id,
    report::Paid,
    sale::{self, Receipt, ReceiptLine, ReceiptPart},
    settings,
    stock::{self, Move},
    vat,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Money that goes back in two ways is two rows. The first has the lines. The second has only its part of the
/// money, and the same id with this at the end. So every sum over `refund.total` or `refund_line` stays right.
pub const SECOND: &str = "+";
const REASONS: [&str; 4] = ["wrong_item", "changed_mind", "damaged", "recalled"];

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct ReturnLine {
    pub line_id: String,
    pub qty: i64,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct RefundInput {
    pub sale_id: String,
    pub lines: Vec<ReturnLine>,
    /// "wrong_item", "changed_mind", "damaged" or "recalled".
    pub reason: String,
    /// False sets the medicine aside for disposal.
    pub to_shelf: bool,
    /// How the money goes back. Empty: the way it was paid, and with two ways as `suggest` says.
    #[serde(default)]
    pub ways: Vec<Paid>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RefundDone {
    pub total: i64,
    /// Together exactly `total`.
    pub ways: Vec<Paid>,
    pub receipt: Receipt,
}

/// The part of `net` for `more` items after `before` were already returned.
/// Returning everything gives back exactly `net`, whatever the steps.
fn part(net: i64, qty: i64, before: i64, more: i64) -> i64 {
    upto(net, qty, before + more) - upto(net, qty, before)
}

fn upto(net: i64, qty: i64, n: i64) -> i64 {
    (i128::from(net) * i128::from(n) / i128::from(qty)) as i64
}

/// The VAT that goes back: what was inside the money returned so far, less what already went back.
/// So all steps together are exactly the VAT of the sale, and no step holds more VAT than money.
fn vat_part(line: &ReceiptLine, more: i64) -> i64 {
    let inside = |n: i64| vat::inside(upto(line.net, line.qty, n), line.vat_rate);
    inside(line.returned + more) - inside(line.returned)
}

/// In one way if that is possible, cash first. Otherwise everything that is left of the first, and the rest by the second.
fn suggest(paid: &[ReceiptPart], total: i64) -> Vec<Paid> {
    let left = |p: &ReceiptPart| p.amount - p.returned;
    if let Some(p) = paid.iter().find(|p| left(p) >= total) {
        return vec![Paid { method: p.method.clone(), amount: total }];
    }
    let mut need = total;
    let mut take = |p: &ReceiptPart| {
        let amount = need.min(left(p));
        need -= amount;
        Paid { method: p.method.clone(), amount }
    };
    paid.iter().map(&mut take).collect()
}

/// Never more by one method than was paid by it and has not gone back yet.
fn check(ways: &[Paid], paid: &[ReceiptPart], total: i64) -> Result<()> {
    let mut sum = 0;
    for (i, w) in ways.iter().enumerate() {
        let p = paid.iter().find(|p| p.method == w.method).ok_or_else(|| Error::new("too_much_way"))?;
        if w.amount < 1 || ways[..i].iter().any(|before| before.method == w.method) {
            return Err(Error::new("bad_request"));
        }
        if w.amount > p.amount - p.returned {
            return Err(Error::new("too_much_way"));
        }
        sum += w.amount;
    }
    if sum == total { Ok(()) } else { Err(Error::new("bad_request")) }
}

impl App {
    /// The newest 20 sales that match a receipt number, a total or a medicine. Empty: the newest 20.
    /// Every way uses an index, so it stays fast after years of sales.
    pub fn receipts(&self, query: &str) -> Result<Vec<Receipt>> {
        let q = query.trim().to_lowercase().replace(',', "");
        let q = q.strip_prefix("t1-").unwrap_or(&q);
        let ids = |sql: &str, args: &[&dyn rusqlite::ToSql]| -> Result<Vec<String>> {
            Ok(self.db.prepare_cached(sql)?.query_map(args, |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
        };
        let found = if q.is_empty() {
            ids("SELECT id FROM sale ORDER BY number DESC LIMIT 20", &[])?
        } else if let Ok(n) = q.replace(' ', "").parse::<i64>() {
            let total = n.saturating_mul(10_i64.pow(u32::from(settings::shop(&self.db)?.decimals)));
            ids(
                "SELECT id FROM sale WHERE number = ?1 OR old_number = CAST(?1 AS TEXT) OR total = ?2 ORDER BY number = ?1 DESC, number DESC LIMIT 20",
                &[&n, &total],
            )?
        } else {
            let products = serde_json::to_string(&self.search_ids(q, usize::MAX)?)?;
            ids(
                "SELECT DISTINCT s.id FROM json_each(?1) p CROSS JOIN sale_line l
                 ON l.rowid IN (SELECT rowid FROM sale_line WHERE product_id = p.value ORDER BY rowid DESC LIMIT 20)
                 JOIN sale s ON s.id = l.sale_id ORDER BY s.number DESC LIMIT 20",
                &[&products],
            )?
        };
        found.iter().map(|id| sale::receipt(&self.db, id)).collect()
    }

    pub fn refund(&mut self, r: RefundInput) -> Result<RefundDone> {
        if !REASONS.contains(&r.reason.as_str()) {
            return Err(Error::new("reason_needed"));
        }
        if r.to_shelf && ["damaged", "recalled"].contains(&r.reason.as_str()) {
            return Err(Error::new("not_for_sale"));
        }
        self.require_owner()?;
        let now = self.now();
        let tx = self.db.transaction()?;
        let receipt = sale::receipt(&tx, &r.sale_id)?;
        let id = new_id();
        let mut parts = vec![];
        for back in r.lines.iter().filter(|l| l.qty != 0) {
            let line = receipt.lines.iter().find(|l| l.id == back.line_id).ok_or_else(|| Error::new("bad_request"))?;
            if back.qty < 0 || line.returned + back.qty > line.qty || parts.iter().any(|(b, _, _, _): &(&ReturnLine, _, _, _)| b.line_id == back.line_id) {
                return Err(Error::about("too_many_back", &line.name));
            }
            let cost: i64 = tx.query_row("SELECT cost FROM sale_line WHERE id = ?1", [&line.id], |q| q.get(0))?;
            parts.push((back, part(line.net, line.qty, line.returned, back.qty), part(cost, line.qty, line.returned, back.qty), vat_part(line, back.qty)));
        }
        if parts.is_empty() {
            return Err(Error::new("nothing_back"));
        }
        let total: i64 = parts.iter().map(|p| p.1).sum();
        let ways = if total == 0 || r.ways.is_empty() {
            suggest(&receipt.paid, total)
        } else {
            check(&r.ways, &receipt.paid, total)?;
            r.ways
        };
        for (way, row) in ways.iter().zip([id.clone(), format!("{id}{SECOND}")]) {
            tx.execute("INSERT INTO refund VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", (row, &r.sale_id, now, way.amount, &r.reason, r.to_shelf, &way.method))?;
        }
        for (back, amount, cost, vat) in &parts {
            // Medicine that is set aside is lost, so its cost stays with the shop.
            let cost = if r.to_shelf { *cost } else { 0 };
            tx.execute(
                "INSERT INTO refund_line (refund_id, sale_line_id, qty, amount, cost, vat) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (&id, &back.line_id, back.qty, amount, cost, vat),
            )?;
            if r.to_shelf {
                let (product, size): (String, i64) =
                    tx.query_row("SELECT product_id, unit_size FROM sale_line WHERE id = ?1", [&back.line_id], |q| Ok((q.get(0)?, q.get(1)?)))?;
                put_back(&tx, &product, &back.line_id, size * back.qty, now)?;
            }
        }
        audit(&tx, now, "refund", &format!("{} {total} {}", receipt.number, r.reason))?;
        let done = RefundDone { total, ways, receipt: sale::receipt(&tx, &r.sale_id)? };
        tx.commit()?;
        Ok(done)
    }
}

/// Returns stock to the batches it was sold from, last taken first.
fn put_back(db: &rusqlite::Connection, product: &str, line: &str, mut qty: i64, at: i64) -> Result<()> {
    let taken: Vec<(String, i64)> = db
        .prepare(
            "SELECT batch_id, -sum(qty) FROM stock_movement WHERE ref = ?1 AND kind IN ('sale', 'refund')
             GROUP BY batch_id HAVING sum(qty) < 0 ORDER BY max(id) DESC",
        )?
        .query_map([line], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (batch, sold) in taken {
        let back = qty.min(sold);
        stock::record(db, at, Move { product, batch: &batch, qty: back, kind: "refund", reference: line, note: "" })?;
        qty -= back;
    }
    if qty > 0 {
        // Sold in 1.x, so nobody knows the batch.
        let batch = stock::batch_id(db, product, "", "", stock::last_cost(db, product)?)?;
        stock::record(db, at, Move { product, batch: &batch, qty, kind: "refund", reference: line, note: "" })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ReceiptPart, part, suggest};

    #[test]
    fn returning_one_by_one_gives_back_exactly_what_was_paid() {
        assert_eq!((0..3).map(|n| part(1000, 3, n, 1)).sum::<i64>(), 1000);
        assert_eq!(part(1000, 3, 0, 3), 1000);
    }

    #[test]
    fn the_suggestion_is_one_way_when_that_is_enough() {
        let part = |method: &str, amount: i64, returned: i64| ReceiptPart { method: method.into(), amount, given: amount, reference: String::new(), returned };
        let paid = [part("cash", 3000, 1000), part("mobile", 5000, 0)];
        let ways = |total| suggest(&paid, total).into_iter().map(|w| (w.method, w.amount)).collect::<Vec<_>>();
        assert_eq!(ways(2000), [("cash".into(), 2000)]);
        assert_eq!(ways(2001), [("mobile".into(), 2001)]);
        assert_eq!(ways(7000), [("cash".into(), 2000), ("mobile".into(), 5000)]);
        assert_eq!(ways(0), [("cash".into(), 0)], "a gift is given back too");
    }
}
