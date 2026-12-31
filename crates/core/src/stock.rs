//! Stock is the sum of its movements. Nothing here ever edits a number without recording why.
use crate::{
    App, Error, Result, audit,
    catalog::{self, Product},
    new_id, recall, time,
};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub struct State {
    pub sellable: i64,
    /// Out of date, but still on the shelf.
    pub expired: i64,
    /// Recalled, but still in the shop, and the numbers of those batches.
    pub recalled: i64,
    pub recalled_codes: String,
    pub next_batch: String,
    pub next_expires: String,
    /// Everything on the shelf is out of date.
    pub only_expired: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Batch {
    pub id: String,
    pub code: String,
    pub expires: String,
    pub qty: i64,
    pub expired: bool,
    pub recalled: bool,
    #[serde(skip)]
    #[ts(skip)]
    pub cost: (i64, i64),
}

impl Batch {
    /// May be sold.
    pub fn good(&self) -> bool {
        !self.expired && !self.recalled
    }
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Movement {
    pub at: i64,
    pub kind: String,
    pub qty: i64,
    pub note: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct StockDetail {
    pub product: Product,
    pub batches: Vec<Batch>,
    pub movements: Vec<Movement>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct Counted {
    pub product_id: String,
    pub qty: i64,
    /// `stock_mark` from when somebody counted. What was sold since then is not a mistake.
    #[serde(default)]
    pub after: Option<i64>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Difference {
    pub product_id: String,
    pub expected: i64,
    pub counted: i64,
    /// Selling value of the difference.
    pub value: i64,
}

/// Batches with stock, first to expire first. Unknown expiry comes last.
pub fn batches(db: &Connection, product: &str, today: Date) -> Result<Vec<Batch>> {
    let stopped = recall::open(db, product)?;
    let list = db
        .prepare_cached(
            "SELECT id, code, expires, qty, cost, cost_size FROM batch WHERE product_id = ?1 AND qty <> 0
             ORDER BY expires = '', expires, id",
        )?
        .query_map([product], |r| {
            let expires: String = r.get(2)?;
            let code: String = r.get(1)?;
            let recalled = !stopped.is_empty() && stopped.contains(&recall::plain(&code));
            Ok(Batch { id: r.get(0)?, code, recalled, expired: time::expired(&expires, today), expires, qty: r.get(3)?, cost: (r.get(4)?, r.get(5)?) })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(list)
}

pub fn state(db: &Connection, product: &str, today: Date) -> Result<State> {
    let all = batches(db, product, today)?;
    let next = all.iter().find(|b| b.good() && b.qty > 0);
    let recalled: Vec<&Batch> = all.iter().filter(|b| b.recalled && b.qty > 0).collect();
    Ok(State {
        sellable: all.iter().filter(|b| b.good()).map(|b| b.qty).sum(),
        recalled: recalled.iter().map(|b| b.qty).sum(),
        recalled_codes: recalled.iter().map(|b| b.code.as_str()).collect::<Vec<_>>().join(", "),
        expired: all.iter().filter(|b| b.expired && !b.recalled && b.qty > 0).map(|b| b.qty).sum(),
        only_expired: next.is_none() && all.iter().any(|b| b.expired && b.qty > 0),
        next_batch: next.map(|b| b.code.clone()).unwrap_or_default(),
        next_expires: next.map(|b| b.expires.clone()).unwrap_or_default(),
    })
}

/// Finds or creates a batch. The same batch at another cost is kept apart, so profit stays right.
pub fn batch_id(db: &Connection, product: &str, code: &str, expires: &str, cost: (i64, i64)) -> Result<String> {
    let found: Option<String> = db
        .query_row(
            "SELECT id FROM batch WHERE product_id = ?1 AND code = ?2 AND expires = ?3 AND cost = ?4 AND cost_size = ?5",
            (product, code, expires, cost.0, cost.1),
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = found {
        return Ok(id);
    }
    let id = new_id();
    db.execute(
        "INSERT INTO batch (id, product_id, code, expires, cost, cost_size) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (&id, product, code, expires, cost.0, cost.1),
    )?;
    Ok(id)
}

pub struct Move<'a> {
    pub product: &'a str,
    pub batch: &'a str,
    pub qty: i64,
    pub kind: &'a str,
    pub reference: &'a str,
    pub note: &'a str,
}

/// The only way stock changes.
pub fn record(db: &Connection, at: i64, m: Move) -> Result<()> {
    if m.qty == 0 {
        return Ok(());
    }
    db.prepare_cached("INSERT INTO stock_movement (product_id, batch_id, qty, kind, ref, note, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?.execute((
        m.product,
        m.batch,
        m.qty,
        m.kind,
        m.reference,
        m.note,
        at,
    ))?;
    db.prepare_cached("UPDATE batch SET qty = qty + ?1 WHERE id = ?2")?.execute((m.qty, m.batch))?;
    Ok(())
}

/// What one base unit cost most recently, for stock whose batch is unknown.
pub fn last_cost(db: &Connection, product: &str) -> Result<(i64, i64)> {
    Ok(db
        .query_row("SELECT cost, cost_size FROM batch WHERE product_id = ?1 AND cost > 0 ORDER BY id DESC LIMIT 1", [product], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .unwrap_or((0, 1)))
}

fn difference(db: &Connection, c: &Counted, today: Date) -> Result<(Difference, Vec<Batch>)> {
    if c.qty < 0 {
        return Err(Error::new("bad_request"));
    }
    let product = catalog::find(db, &c.product_id, today)?;
    let all = batches(db, &c.product_id, today)?;
    let expected = all.iter().map(|b| b.qty).sum();
    let since: i64 = match c.after {
        Some(mark) => {
            db.query_row("SELECT coalesce(sum(qty), 0) FROM stock_movement WHERE product_id = ?1 AND id > ?2", (&c.product_id, mark), |r| r.get(0))?
        }
        None => 0,
    };
    let counted = (c.qty + since).max(0);
    let value = (counted - expected) * product.units[0].price;
    Ok((Difference { product_id: c.product_id.clone(), expected, counted, value }, all))
}

impl App {
    /// `alert`: "" for everything, or one of the alerts on `Product`.
    pub fn stock_list(&self, query: &str) -> Result<Vec<Product>> {
        self.search(query, usize::MAX)
    }

    pub fn stock_detail(&self, id: &str) -> Result<StockDetail> {
        let today = self.today()?;
        let movements = self
            .db
            .prepare_cached("SELECT at, kind, qty, note FROM stock_movement WHERE product_id = ?1 ORDER BY id DESC LIMIT 20")?
            .query_map([id], |r| Ok(Movement { at: r.get(0)?, kind: r.get(1)?, qty: r.get(2)?, note: r.get(3)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(StockDetail { product: catalog::find(&self.db, id, today)?, batches: batches(&self.db, id, today)?, movements })
    }

    /// Medicine that leaves the shop unsold. The record stays, so the loss can be seen.
    pub fn dispose(&mut self, batch: &str, qty: i64, reason: &str) -> Result<()> {
        self.require_owner()?;
        if !["expired", "damaged", "recalled"].contains(&reason) {
            return Err(Error::new("reason_needed"));
        }
        let now = self.now();
        let tx = self.db.transaction()?;
        let found: Option<(String, i64)> =
            tx.query_row("SELECT product_id, qty FROM batch WHERE id = ?1", [batch], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let (product, have) = found.ok_or_else(|| Error::new("bad_request"))?;
        if !(1..=have).contains(&qty) {
            return Err(Error::new("bad_quantity"));
        }
        record(&tx, now, Move { product: &product, batch, qty: -qty, kind: "disposal", reference: "", note: reason })?;
        audit(&tx, now, "disposal", &format!("{qty} {reason}"))?;
        tx.commit()?;
        Ok(())
    }

    /// Corrects a batch number or expiry date that was typed wrongly. The old receipts show the right one too.
    pub fn batch_correct(&mut self, batch: &str, code: &str, expires: &str) -> Result<()> {
        self.require_owner()?;
        let (code, expires) = (code.trim().to_uppercase(), time::parse_month(expires)?);
        let (now, today) = (self.now(), self.today()?);
        let tx = self.db.transaction()?;
        let (product, old_code, old_expires, qty, cost): (String, String, String, i64, (i64, i64)) = tx
            .query_row("SELECT product_id, code, expires, qty, cost, cost_size FROM batch WHERE id = ?1", [batch], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, (r.get(4)?, r.get(5)?)))
            })
            .optional()?
            .ok_or_else(|| Error::new("bad_request"))?;
        if code.is_empty() {
            return Err(Error::about("line_incomplete", catalog::find(&tx, &product, today)?.name));
        }
        if (&code, &expires) == (&old_code, &old_expires) {
            return Ok(());
        }
        let same: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM batch WHERE product_id = ?1 AND code = ?2 AND expires = ?3 AND cost = ?4 AND cost_size = ?5)",
            (&product, &code, &expires, cost.0, cost.1),
            |r| r.get(0),
        )?;
        if same || old_code.is_empty() {
            // The right batch is there already, or this was stock without a batch. Then only what is left moves over.
            if qty <= 0 {
                return Err(Error::new("bad_quantity"));
            }
            let right = batch_id(&tx, &product, &code, &expires, cost)?;
            for (id, qty) in [(batch, -qty), (right.as_str(), qty)] {
                record(&tx, now, Move { product: &product, batch: id, qty, kind: "count", reference: "", note: "Corrected batch" })?;
            }
        } else {
            tx.execute("UPDATE batch SET code = ?2, expires = ?3 WHERE id = ?1", (batch, &code, &expires))?;
        }
        audit(&tx, now, "batch_corrected", &format!("{old_code} {old_expires} → {code} {expires}"))?;
        tx.commit()?;
        Ok(())
    }

    /// Send this back with a count: see `Counted`.
    pub fn stock_mark(&self) -> Result<i64> {
        self.count("SELECT coalesce(max(id), 0) FROM stock_movement")
    }

    /// Shows what a count would change. Changes nothing.
    pub fn count_compare(&self, lines: Vec<Counted>) -> Result<Vec<Difference>> {
        let today = self.today()?;
        lines.iter().map(|c| difference(&self.db, c, today).map(|d| d.0)).collect()
    }

    /// Makes the records match the shelf. A shortage comes off the batches that expire first.
    pub fn count_apply(&mut self, lines: Vec<Counted>, reason: &str) -> Result<Vec<Difference>> {
        self.require_owner()?;
        let (now, today) = (self.now(), self.today()?);
        let tx = self.db.transaction()?;
        let mut out = vec![];
        for c in &lines {
            let (d, all) = difference(&tx, c, today)?;
            let mut change = d.counted - d.expected;
            if change != 0 && reason.trim().is_empty() {
                return Err(Error::new("reason_needed"));
            }
            let step = |batch: &str, qty: i64| record(&tx, now, Move { product: &c.product_id, batch, qty, kind: "count", reference: "", note: reason.trim() });
            // A count settles shortages first: goods sold before they were entered.
            for b in all.iter().filter(|b| b.qty < 0) {
                step(&b.id, -b.qty)?;
                change += b.qty;
            }
            for b in all.iter().filter(|b| b.qty > 0) {
                if change < 0 {
                    let take = b.qty.min(-change);
                    step(&b.id, -take)?;
                    change += take;
                }
            }
            if change > 0 {
                let unknown = batch_id(&tx, &c.product_id, "", "", last_cost(&tx, &c.product_id)?)?;
                step(&unknown, change)?;
            }
            tx.execute("UPDATE product SET recount = 0, counted_at = ?2 WHERE id = ?1", (&c.product_id, now))?;
            out.push(d);
        }
        audit(&tx, now, "count", &format!("{} products, {}", lines.len(), reason.trim()))?;
        tx.commit()?;
        Ok(out)
    }
}
