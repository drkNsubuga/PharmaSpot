use crate::{App, Result, catalog::Product, settings, time};
use jiff::ToSpan;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Day {
    /// Start of the day in Unix milliseconds.
    pub at: i64,
    pub sales: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Paid {
    pub method: String,
    pub amount: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Best {
    pub product_id: String,
    pub name: String,
    /// In how many sales.
    pub sales: i64,
    pub total: i64,
}

/// Out of date and still on the shelf, also when a newer batch is there.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Expired {
    pub product_id: String,
    pub name: String,
    pub shelf: String,
}

/// The shelf that nobody has counted for the longest time.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Shelf {
    pub shelf: String,
    pub days: i64,
}

/// Added by staff. The owner should look at the price.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct NewProduct {
    pub product_id: String,
    pub name: String,
    pub unit: String,
    pub price: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Today {
    pub cash_waiting: i64,
    pub new_products: Vec<NewProduct>,
    /// Days since a copy last went to the second folder. None: no second folder was chosen.
    pub copy_outside_days: Option<i64>,
    /// Paid from the drawer today, for expenses and suppliers.
    pub paid_out: i64,
    pub at: i64,
    /// After refunds.
    pub sales: i64,
    /// The same weekday last week, up to the same time of day. None when nothing was sold on that day.
    pub last_week: Option<i64>,
    /// The VAT inside `sales`. It belongs to the tax authority.
    pub vat: i64,
    /// Sales without VAT, minus what the medicine cost.
    pub profit: i64,
    /// Lines sold today whose cost is not known, so profit looks too high.
    pub unknown_cost: i64,
    pub customers: i64,
    pub paid: Vec<Paid>,
    /// Oldest first, today last.
    pub week: Vec<Day>,
    pub deliveries_waiting: i64,
    /// Everything with an alert, except expired products: those are in `expired`.
    pub attention: Vec<Product>,
    pub best: Vec<Best>,
    pub expired: Vec<Expired>,
    /// Recalled and still in the shop.
    pub recalled: Vec<Product>,
    pub shelf: Option<Shelf>,
    /// This month: what was sold in the last two months before it expired.
    pub in_time: i64,
    /// This month: what was thrown away, at cost, or at its price when the cost is not known.
    pub lost: i64,
    /// '2026-12-30 1905', or empty.
    pub backup: String,
    pub backup_today: bool,
}

impl App {
    /// How customers paid from the first moment until the second, after refunds.
    pub(crate) fn paid(&self, span: (i64, i64)) -> Result<Vec<Paid>> {
        Ok(self
            .db
            .prepare(
                "SELECT method, sum(amount) FROM (
                   SELECT p.method, p.amount FROM sale s CROSS JOIN payment p ON s.id = p.sale_id WHERE s.at >= ?1 AND s.at < ?2
                   UNION ALL SELECT method, -total FROM refund WHERE at >= ?1 AND at < ?2)
                 GROUP BY method ORDER BY 2 DESC",
            )?
            .query_map(span, |r| Ok(Paid { method: r.get(0)?, amount: r.get(1)? }))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// The VAT inside those sales, after refunds.
    pub(crate) fn vat(&self, span: (i64, i64)) -> Result<i64> {
        Ok(self.db.query_row(
            "SELECT (SELECT coalesce(sum(l.vat), 0) FROM sale s CROSS JOIN sale_line l ON l.sale_id = s.id WHERE s.at >= ?1 AND s.at < ?2)
                  - (SELECT coalesce(sum(l.vat), 0) FROM refund r CROSS JOIN refund_line l ON l.refund_id = r.id WHERE r.at >= ?1 AND r.at < ?2)",
            span,
            |r| r.get(0),
        )?)
    }

    pub fn report_today(&mut self) -> Result<Today> {
        self.require_owner()?;
        let zone = settings::shop(&self.db)?.time_zone;
        let today = self.today()?;
        let one = |sql: &str, span: (i64, i64)| -> Result<i64> { Ok(self.db.query_row(sql, span, |r| r.get(0))?) };
        let net = |span| -> Result<i64> {
            Ok(one("SELECT coalesce(sum(total), 0) FROM sale WHERE at >= ?1 AND at < ?2", span)?
                - one("SELECT coalesce(sum(total), 0) FROM refund WHERE at >= ?1 AND at < ?2", span)?)
        };
        let week = (0..7)
            .rev()
            .map(|back| {
                let span = time::day_bounds(today - back.days(), &zone)?;
                Ok(Day { at: span.0, sales: net(span)? })
            })
            .collect::<Result<Vec<_>>>()?;
        let span = time::day_bounds(today, &zone)?;
        let cost = one("SELECT coalesce(sum(l.cost), 0) FROM sale_line l JOIN sale s ON s.id = l.sale_id WHERE s.at >= ?1 AND s.at < ?2", span)?
            - one("SELECT coalesce(sum(l.cost), 0) FROM refund_line l JOIN refund r ON r.id = l.refund_id WHERE r.at >= ?1 AND r.at < ?2", span)?;
        let vat = self.vat(span)?;
        let paid = self.paid(span)?;
        let sales = net(span)?;
        let before = time::day_bounds(today - 7.days(), &zone)?;
        let that_day = one("SELECT count(*) FROM sale WHERE at >= ?1 AND at < ?2", before)?;
        let last_week = if that_day > 0 { Some(net((before.0, before.0 + self.now() - span.0))?) } else { None };
        let best = self
            .db
            .prepare(
                "SELECT l.product_id, max(l.name), count(DISTINCT s.id), sum(l.net) FROM sale s CROSS JOIN sale_line l ON l.sale_id = s.id
                 WHERE s.at >= ?1 AND s.at < ?2 GROUP BY l.product_id ORDER BY 4 DESC LIMIT 5",
            )?
            .query_map(span, |r| Ok(Best { product_id: r.get(0)?, name: r.get(1)?, sales: r.get(2)?, total: r.get(3)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let expired = self
            .db
            .prepare(
                "SELECT DISTINCT p.id, trim(p.name || ' ' || p.strength), p.shelf FROM batch b JOIN product p ON p.id = b.product_id
                 WHERE b.qty > 0 AND b.expires <> '' AND b.expires < ?1 ORDER BY p.name",
            )?
            .query_map([today.strftime("%Y-%m").to_string()], |r| Ok(Expired { product_id: r.get(0)?, name: r.get(1)?, shelf: r.get(2)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let shelf = self
            .db
            .query_row(
                "SELECT shelf, (?1 - min(max(counted_at, created_at))) / 86400000 FROM product WHERE archived = 0 AND shelf <> ''
                 GROUP BY shelf ORDER BY 2 DESC, shelf LIMIT 1",
                [self.now()],
                |r| Ok(Shelf { shelf: r.get(0)?, days: r.get(1)? }),
            )
            .optional()?
            .filter(|s| s.days >= 14);
        let month = (time::day_bounds(today.first_of_month(), &zone)?.0, span.1);
        let in_time = one(
            "SELECT coalesce(sum(l.net * -m.qty / (l.qty * l.unit_size)), 0)
             FROM sale s CROSS JOIN sale_line l ON l.sale_id = s.id
             JOIN stock_movement m ON m.ref = l.id AND m.kind = 'sale' JOIN batch b ON b.id = m.batch_id
             WHERE s.at >= ?1 AND s.at < ?2 AND b.expires <> ''
             AND b.expires <= strftime('%Y-%m', s.at / 1000, 'unixepoch', 'start of month', '+2 months')",
            month,
        )?;
        let lost = one(
            "SELECT coalesce(sum(-m.qty * CASE WHEN b.cost > 0 THEN b.cost ELSE u.price END / CASE WHEN b.cost > 0 THEN b.cost_size ELSE 1 END), 0)
             FROM stock_movement m JOIN batch b ON b.id = m.batch_id JOIN product_unit u ON u.product_id = m.product_id AND u.pos = 0
             WHERE m.kind = 'disposal' AND m.at >= ?1 AND m.at < ?2",
            month,
        )?;
        let newest = self.backups().ok().and_then(|b| b.list.into_iter().find(|b| b.name.starts_with("PharmaSpot ")));
        let backup: String = newest.map(|b| b.name.trim_start_matches("PharmaSpot ").chars().take(15).collect()).unwrap_or_default();
        let paid_out = one("SELECT coalesce(-sum(amount), 0) FROM cash_move WHERE kind IN ('expense', 'supplier') AND at >= ?1 AND at < ?2", span)?;
        let new_products = self
            .db
            .prepare(
                "SELECT p.id, trim(p.name || ' ' || p.strength), u.name, u.price FROM product p JOIN product_unit u ON u.product_id = p.id
                 WHERE p.unchecked = 1 AND p.archived = 0 AND u.pos = (SELECT min(1, max(pos)) FROM product_unit WHERE product_id = p.id) ORDER BY p.created_at DESC, p.id DESC",
            )?
            .query_map([], |r| Ok(NewProduct { product_id: r.get(0)?, name: r.get(1)?, unit: r.get(2)?, price: r.get(3)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let (recalled, attention): (Vec<_>, Vec<_>) =
            self.stock_list("")?.into_iter().filter(|p| !["", "expired"].contains(&p.alert.as_str())).partition(|p| p.alert == "recalled");
        Ok(Today {
            recalled,
            cash_waiting: self.count("SELECT count(*) FROM cash_count WHERE approved_at IS NULL")?,
            new_products,
            copy_outside_days: self.copy_outside_at()?.map(|at| (self.now() - at).max(0) / 86_400_000),
            paid_out,
            at: span.0,
            sales,
            last_week,
            vat,
            profit: sales - vat - cost,
            unknown_cost: one("SELECT count(*) FROM sale_line l JOIN sale s ON s.id = l.sale_id WHERE l.cost = 0 AND s.at >= ?1 AND s.at < ?2", span)?,
            customers: one("SELECT count(*) FROM sale WHERE at >= ?1 AND at < ?2", span)?,
            paid,
            week,
            deliveries_waiting: self.count("SELECT count(*) FROM delivery WHERE status = 'waiting'")?,
            attention,
            best,
            expired,
            shelf,
            in_time,
            lost,
            backup_today: backup.starts_with(&today.to_string()),
            backup,
        })
    }
}
