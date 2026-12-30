//! Cash-up: count first, compare afterwards.
use crate::{App, Error, Result, audit, new_id, settings};
use rusqlite::OptionalExtension;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct CashCheck {
    pub since: i64,
    pub float_amount: i64,
    pub sales: i64,
    pub refunds: i64,
    pub expected: i64,
}

impl App {
    /// What should be in the drawer. Only the owner sees it, and only after counting.
    pub fn cash_check(&mut self) -> Result<CashCheck> {
        self.require_owner()?;
        let last: Option<(i64, i64)> = self
            .db
            .query_row("SELECT at, float_amount FROM day_close ORDER BY at DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let (since, float_amount) = match last {
            Some(l) => l,
            None => {
                let opened = settings::get(&self.db, "opened_at")?.and_then(|t| t.parse().ok()).unwrap_or(0);
                (opened - 1, settings::shop(&self.db)?.float_amount)
            }
        };
        let sum = |sql: &str| -> Result<i64> { Ok(self.db.query_row(sql, [since], |r| r.get(0))?) };
        let sales = sum("SELECT coalesce(sum(p.amount), 0) FROM sale s CROSS JOIN payment p ON s.id = p.sale_id WHERE p.method = 'cash' AND s.at > ?1")?;
        let refunds = sum("SELECT coalesce(sum(total), 0) FROM refund WHERE method = 'cash' AND at > ?1")?;
        Ok(CashCheck { since, float_amount, sales, refunds, expected: float_amount + sales - refunds })
    }

    /// `leave` stays in the drawer for the next day.
    pub fn day_close(&mut self, counted: i64, leave: i64, note: &str) -> Result<i64> {
        let check = self.cash_check()?;
        if counted < 0 || leave < 0 || leave > counted {
            return Err(Error::new("bad_request"));
        }
        if counted != check.expected && note.trim().is_empty() {
            return Err(Error::new("reason_needed"));
        }
        let now = self.now();
        self.db.execute(
            "INSERT INTO day_close VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (new_id(), now, leave, check.expected, counted, note.trim()),
        )?;
        audit(&self.db, now, "day_closed", &(counted - check.expected).to_string())?;
        if let Err(e) = self.backup_now() {
            audit(&self.db, now, "backup_failed", &e.about)?; // the day is closed either way
        }
        Ok(counted - leave)
    }
}
