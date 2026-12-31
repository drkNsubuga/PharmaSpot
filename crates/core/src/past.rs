//! Looking back: old sales, approved deliveries, and what was changed. Nothing in here writes.
//! Old cash-ups are in `cash`, because only the drawer knows what belongs to which one.
use crate::{
    App, Error, Result,
    delivery::DeliveryLine,
    refund::SECOND,
    report::Paid,
    sale::{self, Receipt},
    settings, time,
};
use jiff::{ToSpan, civil::Date};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many rows go to the screen at once. A shop has 100,000 sales after a few years.
const ROWS: usize = 50;

/// The last row of a page. The next page begins after it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PastMark {
    pub at: i64,
    pub row: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PastPage<T> {
    /// Newest first.
    pub rows: Vec<T>,
    /// Send it back to get the next page. None: that was all.
    pub next: Option<PastMark>,
}

/// Ask for one row more than fits, so we know whether there is a next page.
pub fn page<R, T>(mut found: Vec<R>, most: usize, mark: impl Fn(&R) -> PastMark, show: impl Fn(R) -> Result<T>) -> Result<PastPage<T>> {
    let more = found.len() > most;
    found.truncate(most);
    let next = if more { found.last().map(mark) } else { None };
    Ok(PastPage { rows: found.into_iter().map(show).collect::<Result<_>>()?, next })
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PastTotals {
    /// "2026-12-28". Ask for the sales with these two, so they stay right when midnight passes.
    pub from: String,
    pub to: String,
    /// When these two days begin.
    pub from_at: i64,
    pub to_at: i64,
    /// gross - discounts - refunds = sales, as in Reports.
    pub gross: i64,
    pub discounts: i64,
    /// Money that went back in this period, also for older sales.
    pub refunds: i64,
    pub sales: i64,
    /// Inside the sales, after refunds. For the tax return.
    pub vat: i64,
    pub customers: i64,
    pub paid: Vec<Paid>,
}

/// A sale, or money that went back. All amounts of a period add up to its sales.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PastSale {
    pub sale_id: String,
    pub number: String,
    pub at: i64,
    pub refund: bool,
    /// Below 0 for a refund.
    pub amount: i64,
    /// One, or two when the money came or went back in two ways.
    pub methods: Vec<String>,
    /// Of a sale: what went back until now.
    pub refunded: i64,
    /// The first medicine, and how many lines there are.
    pub first: String,
    pub lines: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PastRefundLine {
    pub name: String,
    pub unit: String,
    pub qty: i64,
    pub amount: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PastRefund {
    pub at: i64,
    pub total: i64,
    /// Together exactly `total`.
    pub ways: Vec<Paid>,
    pub reason: String,
    pub to_shelf: bool,
    pub lines: Vec<PastRefundLine>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PastReceipt {
    pub receipt: Receipt,
    /// Oldest first.
    pub refunds: Vec<PastRefund>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PastDeliveryLine {
    pub name: String,
    /// The pack that was counted, how many of them, and what one cost.
    pub pack: String,
    pub qty: i64,
    pub cost: i64,
    /// As corrected later, the same as on receipts.
    pub batch: String,
    /// "2028-05"
    pub expires: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct PastDelivery {
    pub id: String,
    pub supplier: String,
    pub invoice: String,
    pub counted_at: i64,
    /// When it was approved.
    pub at: i64,
    /// The total on the invoice, when the owner typed it.
    pub stated: Option<i64>,
    pub total: i64,
    pub lines: Vec<PastDeliveryLine>,
}

/// One line of the record of changes, taken apart so that every language can say it.
#[derive(Debug, Default, Serialize, TS)]
#[ts(export)]
pub struct Change {
    pub at: i64,
    /// The text is `change_<action>`. An action that this list does not know has everything in `about`.
    pub action: String,
    /// A name, a receipt number, a batch or a folder.
    pub about: String,
    /// Money, a number of things, or a time: what the action needs.
    pub amount: i64,
    /// Stored in English, such as "wrong_item" or "expense".
    pub reason: String,
    /// What somebody typed, the pack of `amount`, or the new batch.
    pub note: String,
}

/// Every action that `audit` writes, and the filter it belongs to. A test looks for forgotten ones.
pub const ACTIONS: [(&str, &str); 36] = [
    ("refund", "money"),
    ("large_discount", "money"),
    ("cash_move", "money"),
    ("cash_undone", "money"),
    ("cash_counted", "money"),
    ("day_closed", "money"),
    ("delivery_approved", "stock"),
    ("count", "stock"),
    ("disposal", "stock"),
    ("batch_corrected", "stock"),
    ("recall_started", "stock"),
    ("recall_lifted", "stock"),
    ("product_added", "products"),
    ("product_changed", "products"),
    ("product_retired", "products"),
    ("product_back", "products"),
    ("products_checked", "products"),
    ("products_shelf", "products"),
    ("product_strength", "products"),
    ("product_vat", "products"),
    ("product_exempt", "products"),
    ("products_imported", "products"),
    ("setup", "shop"),
    ("settings", "shop"),
    ("vat_rate", "shop"),
    ("wrong_pin", "shop"),
    ("wrong_recovery", "shop"),
    ("pin_recovered", "shop"),
    ("pin_changed", "shop"),
    ("recovery_changed", "shop"),
    ("clock_right", "shop"),
    ("backup_failed", "shop"),
    ("second_folder", "shop"),
    ("restored", "shop"),
    ("moved_from_v1", "shop"),
    ("exported", "shop"),
];

/// Refunds stand among the sales. Their rows come after all sales of the same moment.
/// A refund whose money went back in two ways is one row here: see `refund::SECOND`.
const REFUND_ROWS: i64 = 1 << 40;
const SALES: &str = "SELECT at, rowid, id, total FROM sale WHERE at >= ?1 AND at <= ?2 AND (at < ?2 OR rowid < ?3)
    UNION ALL SELECT at, rowid + 1099511627776, sale_id, -total - coalesce((SELECT total FROM refund WHERE id = r.id || '+'), 0)
    FROM refund r WHERE id NOT LIKE '%+' AND at >= ?1 AND at <= ?2 AND (at < ?2 OR rowid + 1099511627776 < ?3)
    ORDER BY 1 DESC, 2 DESC LIMIT ?4";
const SOLD: &str = "SELECT coalesce(sum(gross), 0), coalesce(sum(discount), 0), count(*) FROM sale WHERE at >= ?1 AND at < ?2";
const BACK: &str = "SELECT coalesce(sum(total), 0) FROM refund WHERE at >= ?1 AND at < ?2";

fn day(text: &str) -> Result<Date> {
    let day: Date = text.parse().map_err(|_| Error::new("bad_period"))?;
    if (1970..=2100).contains(&day.year()) { Ok(day) } else { Err(Error::new("bad_period")) }
}

fn days(from: &str, to: &str) -> Result<(Date, Date)> {
    let (from, to) = (day(from)?, day(to)?);
    if from > to { Err(Error::new("bad_period")) } else { Ok((from, to)) }
}

/// "P63 2028-05" → "P63 05/2028"
fn batch_text(stored: &str) -> String {
    match stored.trim().rsplit_once(' ') {
        Some((code, expires)) if expires.len() == 7 => match expires.split_once('-') {
            Some((year, month)) => format!("{code} {month}/{year}"),
            None => stored.trim().into(),
        },
        _ => stored.trim().into(),
    }
}

impl App {
    /// `period`: "today", "yesterday", "week" (from Monday), "month", or "dates" with the first and the last day.
    /// It is never compared with another period: a part of a day beside a whole one would mislead.
    pub fn past_totals(&mut self, period: &str, from: &str, to: &str) -> Result<PastTotals> {
        self.require_owner()?;
        let today = self.today()?;
        let (from, to) = match period {
            "today" => (today, today),
            "yesterday" => (today - 1.day(), today - 1.day()),
            "week" => (today - today.weekday().to_monday_zero_offset().days(), today),
            "month" => (today.first_of_month(), today),
            "dates" => days(from, to)?,
            _ => return Err(Error::new("bad_request")),
        };
        let zone = settings::shop(&self.db)?.time_zone;
        let (from_at, _) = time::day_bounds(from, &zone)?;
        let (to_at, end) = time::day_bounds(to, &zone)?;
        let (gross, discounts, customers): (i64, i64, i64) = self.db.query_row(SOLD, [from_at, end], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let refunds: i64 = self.db.query_row(BACK, [from_at, end], |r| r.get(0))?;
        let paid = self.paid((from_at, end))?;
        Ok(PastTotals {
            from: from.to_string(),
            to: to.to_string(),
            from_at,
            to_at,
            gross,
            discounts,
            refunds,
            sales: gross - discounts - refunds,
            vat: self.vat((from_at, end))?,
            customers,
            paid,
        })
    }

    /// Sales and refunds from the first to the last day.
    pub fn past_sales(&mut self, from: &str, to: &str, after: Option<PastMark>) -> Result<PastPage<PastSale>> {
        self.require_owner()?;
        let (from, to) = days(from, to)?;
        let zone = settings::shop(&self.db)?.time_zone;
        let (start, last) = (time::day_bounds(from, &zone)?.0, time::day_bounds(to, &zone)?.1 - 1);
        let after = after.unwrap_or(PastMark { at: i64::MAX, row: i64::MAX });
        let (last, row) = if after.at <= last { (after.at, after.row) } else { (last, i64::MAX) };
        let found: Vec<(PastMark, String, i64)> = self
            .db
            .prepare_cached(SALES)?
            .query_map((start, last, row, ROWS as i64 + 1), |r| Ok((PastMark { at: r.get(0)?, row: r.get(1)? }, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        page(
            found,
            ROWS,
            |r| r.0,
            |(mark, sale_id, amount)| {
                let refund = mark.row >= REFUND_ROWS;
                let (number, refunded) = self
                    .db
                    .prepare_cached(
                        "SELECT s.old_number, s.number, (SELECT coalesce(sum(total), 0) FROM refund WHERE sale_id = s.id) FROM sale s WHERE s.id = ?1",
                    )?
                    .query_row([&sale_id], |r| {
                        let old: String = r.get(0)?;
                        Ok((if old.is_empty() { sale::number_text(r.get(1)?) } else { old }, r.get(2)?))
                    })?;
                let (sql, ways, id): (_, _, &dyn rusqlite::ToSql) = if refund {
                    (
                        "SELECT l.name, (SELECT count(*) FROM refund_line WHERE refund_id = r.id) FROM refund r JOIN refund_line b ON b.refund_id = r.id
                         JOIN sale_line l ON l.id = b.sale_line_id WHERE r.rowid = ?1 ORDER BY l.pos LIMIT 1",
                        "SELECT w.method FROM refund r JOIN refund w ON w.id IN (r.id, r.id || '+') WHERE r.rowid = ?1 ORDER BY w.rowid",
                        &(mark.row - REFUND_ROWS),
                    )
                } else {
                    (
                        "SELECT name, (SELECT count(*) FROM sale_line WHERE sale_id = ?1) FROM sale_line WHERE sale_id = ?1 ORDER BY pos LIMIT 1",
                        "SELECT method FROM payment WHERE sale_id = ?1 ORDER BY rowid",
                        &sale_id,
                    )
                };
                let (first, lines) = self.db.prepare_cached(sql)?.query_row([id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.unwrap_or_default();
                let methods = self.db.prepare_cached(ways)?.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                Ok(PastSale { number, at: mark.at, refund, amount, methods, refunded: if refund { 0 } else { refunded }, first, lines, sale_id })
            },
        )
    }

    /// One sale with everything that belongs to it. No PIN, as with `receipts`: anybody may look at a receipt.
    pub fn past_sale(&self, id: &str) -> Result<PastReceipt> {
        let receipt = sale::receipt(&self.db, id)?;
        let rows: Vec<(String, PastRefund)> = self
            .db
            .prepare_cached("SELECT id, at, total, method, reason, to_shelf FROM refund WHERE sale_id = ?1 ORDER BY rowid")?
            .query_map([id], |r| {
                let ways = vec![Paid { method: r.get(3)?, amount: r.get(2)? }];
                Ok((r.get(0)?, PastRefund { at: r.get(1)?, total: r.get(2)?, ways, reason: r.get(4)?, to_shelf: r.get(5)?, lines: vec![] }))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut found: Vec<(String, PastRefund)> = vec![];
        for (id, mut refund) in rows {
            match found.last_mut() {
                Some((_, first)) if id.ends_with(SECOND) => {
                    first.total += refund.total;
                    first.ways.append(&mut refund.ways);
                }
                _ => found.push((id, refund)),
            }
        }
        let refunds = found
            .into_iter()
            .map(|(id, refund)| {
                let lines = self
                    .db
                    .prepare_cached(
                        "SELECT l.name, l.unit, b.qty, b.amount FROM refund_line b JOIN sale_line l ON l.id = b.sale_line_id WHERE b.refund_id = ?1 ORDER BY l.pos",
                    )?
                    .query_map([id], |r| Ok(PastRefundLine { name: r.get(0)?, unit: r.get(1)?, qty: r.get(2)?, amount: r.get(3)? }))?
                    .collect::<rusqlite::Result<_>>()?;
                Ok(PastRefund { lines, ..refund })
            })
            .collect::<Result<_>>()?;
        Ok(PastReceipt { receipt, refunds })
    }

    /// Approved deliveries. Only for the owner, because of the costs.
    pub fn past_deliveries(&mut self, after: Option<PastMark>) -> Result<PastPage<PastDelivery>> {
        self.require_owner()?;
        let after = after.unwrap_or(PastMark { at: i64::MAX, row: i64::MAX });
        let found: Vec<(PastMark, PastDelivery, String)> = self
            .db
            .prepare_cached(
                "SELECT approved_at, rowid, id, supplier, invoice, counted_at, stated, lines FROM delivery
                 WHERE status = 'approved' AND (approved_at, rowid) < (?1, ?2) ORDER BY approved_at DESC, rowid DESC LIMIT ?3",
            )?
            .query_map((after.at, after.row, ROWS as i64 + 1), |r| {
                let at = r.get(0)?;
                let delivery = PastDelivery {
                    id: r.get(2)?,
                    supplier: r.get(3)?,
                    invoice: r.get(4)?,
                    counted_at: r.get(5)?,
                    at,
                    stated: r.get(6)?,
                    total: 0,
                    lines: vec![],
                };
                Ok((PastMark { at, row: r.get(1)? }, delivery, r.get(7)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        page(
            found,
            ROWS,
            |r| r.0,
            |(_, d, text)| {
                let counted: Vec<DeliveryLine> = serde_json::from_str(&text)?;
                // One movement for each line, in the same order. Its batch has the number that was corrected later.
                let batches: Vec<(String, String)> = self
                    .db
                    .prepare_cached(
                        "SELECT b.code, b.expires FROM stock_movement m JOIN batch b ON b.id = m.batch_id WHERE m.ref = ?1 AND m.kind = 'delivery' ORDER BY m.id",
                    )?
                    .query_map([&d.id], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                let lines: Vec<PastDeliveryLine> = counted
                    .into_iter()
                    .enumerate()
                    .map(|(i, l)| {
                        let name = self.name_of(&l.product_id)?.unwrap_or_default();
                        let (batch, expires) = batches.get(i).cloned().unwrap_or((l.batch, l.expires));
                        Ok(PastDeliveryLine { name, pack: l.pack, qty: l.qty, cost: l.cost, batch, expires })
                    })
                    .collect::<Result<_>>()?;
                Ok(PastDelivery { total: lines.iter().map(|l| l.cost * l.qty).sum(), lines, ..d })
            },
        )
    }

    fn name_of(&self, product: &str) -> Result<Option<String>> {
        Ok(self.db.prepare_cached("SELECT trim(name || ' ' || strength) FROM product WHERE id = ?1")?.query_row([product], |r| r.get(0)).optional()?)
    }

    /// What was changed. `kind`: "" for everything, or a filter of `ACTIONS`. Nobody signs in, so it cannot say who did it.
    pub fn past_changes(&mut self, kind: &str, after: Option<PastMark>) -> Result<PastPage<Change>> {
        self.require_owner()?;
        let wanted: Vec<&str> = ACTIONS.iter().filter(|a| a.1 == kind).map(|a| a.0).collect();
        if !kind.is_empty() && wanted.is_empty() {
            return Err(Error::new("bad_request"));
        }
        let found: Vec<(PastMark, String, String)> = self
            .db
            .prepare_cached(
                "SELECT at, id, action, detail FROM audit_log WHERE id < ?1 AND (?2 = '' OR action IN (SELECT value FROM json_each(?3)))
                 ORDER BY id DESC LIMIT ?4",
            )?
            .query_map((after.map_or(i64::MAX, |m| m.row), kind, serde_json::to_string(&wanted)?, ROWS as i64 + 1), |r| {
                Ok((PastMark { at: r.get(0)?, row: r.get(1)? }, r.get(2)?, r.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        page(found, ROWS, |r| r.0, |(mark, action, detail)| self.change(mark.at, action, &detail))
    }

    /// The details were written for a record, not for a screen. What cannot be taken apart stays whole.
    fn change(&self, at: i64, action: String, detail: &str) -> Result<Change> {
        let number = |text: &str| text.parse::<i64>().unwrap_or(0);
        let whole = Change { at, about: detail.trim().into(), ..Change::default() };
        let change = match action.as_str() {
            // "T1-000001 3000 wrong_item". A number from 1.x could have a space.
            "refund" => match detail.rsplitn(3, ' ').collect::<Vec<_>>()[..] {
                [reason, amount, receipt] => Change { about: receipt.into(), amount: number(amount), reason: reason.into(), ..whole },
                _ => whole,
            },
            "large_discount" => match detail.rsplit_once(' ') {
                Some((receipt, amount)) => Change { about: receipt.into(), amount: number(amount), ..whole },
                None => whole,
            },
            // "-3000 expense Soap"
            "cash_move" | "cash_undone" => match detail.splitn(3, ' ').collect::<Vec<_>>()[..] {
                [amount, kind, note] => Change { about: String::new(), amount: number(amount), reason: kind.into(), note: note.trim().into(), ..whole },
                _ => whole,
            },
            "cash_counted" | "day_closed" | "products_checked" | "wrong_pin" | "clock_right" => {
                Change { about: String::new(), amount: number(detail), ..whole }
            }
            // "12 products, 300 sales", "12 products, 9 batches" and "3 products, Damaged"
            "count" | "moved_from_v1" | "products_imported" => match detail.split_once(" products, ") {
                Some((many, rest)) => {
                    Change { about: String::new(), amount: number(many), reason: if action == "count" { rest.into() } else { String::new() }, ..whole }
                }
                None => whole,
            },
            // "sales 2026-12-01 2026-12-31". For the other files, the day is the day it was made.
            "exported" => match detail.split_once(' ') {
                Some((what, days)) => {
                    Change {
                        about: String::new(), reason: what.into(), note: if what == "sales" { days.replace(' ', " – ") } else { String::new() }, ..whole
                    }
                }
                None => whole,
            },
            // "10 expired". Which medicine it was, only the stock knows: both were written at the same moment.
            "disposal" => match detail.split_once(' ') {
                Some((qty, reason)) => {
                    let amount = number(qty);
                    let found: Option<(String, String)> = self
                        .db
                        .prepare_cached(
                            "SELECT trim(p.name || ' ' || p.strength), u.name FROM stock_movement m JOIN product p ON p.id = m.product_id
                             JOIN product_unit u ON u.product_id = p.id AND u.pos = 0 WHERE m.kind = 'disposal' AND m.at = ?1 AND m.qty = -?2 AND m.note = ?3 LIMIT 1",
                        )?
                        .query_row((at, amount, reason), |r| Ok((r.get(0)?, r.get(1)?)))
                        .optional()?;
                    let (about, note) = found.unwrap_or_default();
                    Change { about, amount, reason: reason.into(), note, ..whole }
                }
                None => whole,
            },
            // "120 B3"
            "products_shelf" => match detail.split_once(' ') {
                Some((many, shelf)) => Change { about: shelf.into(), amount: number(many), ..whole },
                None => whole,
            },
            // "Paracetamol 500mg → Paracetamol, 500mg"
            "product_strength" => match detail.split_once(" → ") {
                Some((old, new)) => Change { about: old.into(), note: new.into(), ..whole },
                None => whole,
            },
            "batch_corrected" => match detail.split_once(" → ") {
                Some((old, new)) => Change { about: batch_text(old), note: batch_text(new), ..whole },
                None => whole,
            },
            // "<id of the product> P63"
            "recall_lifted" => match detail.split_once(' ') {
                Some((id, code)) => Change { about: self.name_of(id)?.map_or_else(|| code.to_string(), |name| format!("{name} {code}")), ..whole },
                None => whole,
            },
            "backup_failed" => Change { about: String::new(), note: detail.trim().into(), ..whole },
            _ => whole,
        };
        Ok(Change { action, ..change })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A year of sales must never be read to show fifty of them.
    #[test]
    fn long_lists_use_an_index() {
        assert!(SALES.contains(&REFUND_ROWS.to_string()));
        let app = App::in_memory(Box::new(|| 1_798_610_400_000)).unwrap();
        for (sql, indexes) in [(SALES, vec!["sale_at", "refund_at"]), (SOLD, vec!["sale_at"]), (BACK, vec!["refund_at"])] {
            let mut query = app.db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
            for i in 1..=query.parameter_count() {
                query.raw_bind_parameter(i, 1).unwrap();
            }
            let mut rows = query.raw_query();
            let mut plan = String::new();
            while let Some(row) = rows.next().unwrap() {
                plan += &(row.get::<_, String>(3).unwrap() + "\n");
            }
            assert!(!plan.contains("SCAN "), "{plan}");
            assert!(!plan.contains("USE TEMP B-TREE FOR ORDER BY"), "{plan}");
            for index in indexes {
                assert!(plan.contains(index), "{plan}");
            }
        }
    }
}
