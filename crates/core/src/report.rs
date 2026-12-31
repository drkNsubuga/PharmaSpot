use crate::{App, Result, catalog::Product, settings, time};
use jiff::ToSpan;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Day {
    /// Start of the day in Unix milliseconds.
    pub at: i64,
    pub sales: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Paid {
    pub method: String,
    pub amount: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Today {
    pub at: i64,
    /// After refunds.
    pub sales: i64,
    pub profit: i64,
    /// Lines sold today whose cost is not known, so profit looks too high.
    pub unknown_cost: i64,
    pub customers: i64,
    pub paid: Vec<Paid>,
    /// Oldest first, today last.
    pub week: Vec<Day>,
    pub deliveries_waiting: i64,
    pub attention: Vec<Product>,
}

impl App {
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
        let paid = self
            .db
            .prepare(
                "SELECT method, sum(amount) FROM (
                   SELECT p.method, p.amount FROM sale s CROSS JOIN payment p ON s.id = p.sale_id WHERE s.at >= ?1 AND s.at < ?2
                   UNION ALL SELECT method, -total FROM refund WHERE at >= ?1 AND at < ?2)
                 GROUP BY method ORDER BY 2 DESC",
            )?
            .query_map(span, |r| Ok(Paid { method: r.get(0)?, amount: r.get(1)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let sales = net(span)?;
        Ok(Today {
            at: span.0,
            sales,
            profit: sales - cost,
            unknown_cost: one("SELECT count(*) FROM sale_line l JOIN sale s ON s.id = l.sale_id WHERE l.cost = 0 AND s.at >= ?1 AND s.at < ?2", span)?,
            customers: one("SELECT count(*) FROM sale WHERE at >= ?1 AND at < ?2", span)?,
            paid,
            week,
            deliveries_waiting: self.count("SELECT count(*) FROM delivery WHERE status = 'waiting'")?,
            attention: self.stock_list("")?.into_iter().filter(|p| !["", "low"].contains(&p.alert.as_str())).collect(),
        })
    }
}
