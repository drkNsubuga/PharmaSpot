//! The drawer: money in and out during the day, and the cash-up. Count first, compare afterwards.
use crate::{App, Error, Result, audit, new_id, settings};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Money that leaves the drawer without a refund, and money that comes in without a sale.
const OUT: [&str; 4] = ["expense", "supplier", "bank", "owner"];
const IN: [&str; 2] = ["change", "other"];
/// For these, the word alone does not explain where the money went or came from.
const NEEDS_NOTE: [&str; 2] = ["expense", "other"];

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct CashInput {
    /// Made by the screen, so pressing twice saves once.
    pub id: String,
    /// Out: "expense", "supplier", "bank" or "owner". In: "change" or "other".
    pub kind: String,
    /// Always above 0. The kind says whether it goes in or out.
    pub amount: i64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct CashMove {
    pub id: String,
    pub at: i64,
    pub kind: String,
    /// Below 0 when it left the drawer.
    pub amount: i64,
    pub note: String,
    /// It was a mistake and does not count.
    pub undone: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct CashCheck {
    pub since: i64,
    pub float_amount: i64,
    pub sales: i64,
    pub refunds: i64,
    pub cash_in: i64,
    pub cash_out: i64,
    pub expected: i64,
    /// Newest first.
    pub moves: Vec<CashMove>,
}

/// What the last cash-up counted to. Numbers, not times: the drawer is right whatever the clock says.
struct Closed {
    at: i64,
    float_amount: i64,
    sale: i64,
    refund: i64,
    cash: i64,
}

impl App {
    fn last_close(&self) -> Result<Closed> {
        let last = self
            .db
            .query_row("SELECT at, float_amount, sale_to, refund_to, cash_to FROM day_close ORDER BY rowid DESC LIMIT 1", [], |r| {
                Ok(Closed { at: r.get(0)?, float_amount: r.get(1)?, sale: r.get(2)?, refund: r.get(3)?, cash: r.get(4)? })
            })
            .optional()?;
        if let Some(last) = last {
            return Ok(last);
        }
        let at = settings::get(&self.db, "opened_at")?.and_then(|t| t.parse().ok()).unwrap_or(0);
        // Sales from PharmaSpot 1.x have numbers below 0: that money is not in this drawer.
        Ok(Closed { at, float_amount: settings::shop(&self.db)?.float_amount, sale: 0, refund: 0, cash: 0 })
    }

    /// Everybody may write down that money went in or out, because the owner is not always there.
    /// It always needs a reason, it cannot be deleted, and the owner sees every line at the cash-up.
    pub fn cash_move(&mut self, m: CashInput) -> Result<()> {
        if self.db.query_row("SELECT 1 FROM cash_move WHERE id = ?1", [&m.id], |_| Ok(())).optional()?.is_some() {
            return Ok(());
        }
        let note = m.note.trim();
        let amount = match m.kind.as_str() {
            k if OUT.contains(&k) => -m.amount,
            k if IN.contains(&k) => m.amount,
            _ => return Err(Error::new("bad_request")),
        };
        if uuid::Uuid::parse_str(&m.id).is_err() || !(1..=1_000_000_000_000).contains(&m.amount) || note.chars().count() > 300 {
            return Err(Error::new("bad_request"));
        }
        if note.is_empty() && NEEDS_NOTE.contains(&m.kind.as_str()) {
            return Err(Error::new("reason_needed"));
        }
        let now = self.now();
        let tx = self.db.transaction()?;
        tx.execute("INSERT INTO cash_move (id, at, amount, kind, note) VALUES (?1, ?2, ?3, ?4, ?5)", (&m.id, now, amount, &m.kind, note))?;
        audit(&tx, now, "cash_move", &format!("{amount} {} {note}", m.kind))?;
        Ok(tx.commit()?)
    }

    /// Since the last cash-up, newest first.
    pub fn cash_moves(&self) -> Result<Vec<CashMove>> {
        Ok(self
            .db
            .prepare(
                "SELECT id, at, kind, amount, note, EXISTS (SELECT 1 FROM cash_move u WHERE u.undoes = m.id)
                 FROM cash_move m WHERE rowid > ?1 AND undoes IS NULL ORDER BY rowid DESC",
            )?
            .query_map([self.last_close()?.cash], |r| {
                Ok(CashMove { id: r.get(0)?, at: r.get(1)?, kind: r.get(2)?, amount: r.get(3)?, note: r.get(4)?, undone: r.get(5)? })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Takes back a line that was a mistake. Only until the next cash-up: that one was already compared.
    pub fn cash_undo(&mut self, id: &str) -> Result<()> {
        let line = self.cash_moves()?.into_iter().find(|m| m.id == id && !m.undone).ok_or_else(|| Error::new("already_done"))?;
        let now = self.now();
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO cash_move (id, at, amount, kind, note, undoes) VALUES (?1, ?2, ?3, ?4, '', ?5)",
            (new_id(), now, -line.amount, &line.kind, id),
        )?;
        audit(&tx, now, "cash_undone", &format!("{} {} {}", line.amount, line.kind, line.note))?;
        Ok(tx.commit()?)
    }

    /// What should be in the drawer. Only the owner sees it, and only after counting.
    pub fn cash_check(&mut self) -> Result<CashCheck> {
        self.require_owner()?;
        let last = self.last_close()?;
        let sum = |sql: &str, after: i64| -> Result<i64> { Ok(self.db.query_row(sql, [after], |r| r.get(0))?) };
        let sales =
            sum("SELECT coalesce(sum(p.amount), 0) FROM sale s CROSS JOIN payment p ON s.id = p.sale_id WHERE p.method = 'cash' AND s.number > ?1", last.sale)?;
        let refunds = sum("SELECT coalesce(sum(total), 0) FROM refund WHERE method = 'cash' AND rowid > ?1", last.refund)?;
        let moves = self.cash_moves()?;
        let total = |out: bool| moves.iter().filter(|m| !m.undone && (m.amount < 0) == out).map(|m| m.amount.abs()).sum::<i64>();
        let (cash_in, cash_out) = (total(false), total(true));
        let expected = last.float_amount + sales - refunds + cash_in - cash_out;
        Ok(CashCheck { since: last.at, float_amount: last.float_amount, sales, refunds, cash_in, cash_out, expected, moves })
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
            "INSERT INTO day_close (id, at, float_amount, expected, counted, note, sale_to, refund_to, cash_to)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, (SELECT coalesce(max(number), 0) FROM sale), (SELECT coalesce(max(rowid), 0) FROM refund),
                     (SELECT coalesce(max(rowid), 0) FROM cash_move))",
            (new_id(), now, leave, check.expected, counted, note.trim()),
        )?;
        audit(&self.db, now, "day_closed", &(counted - check.expected).to_string())?;
        if let Err(e) = self.backup_now() {
            audit(&self.db, now, "backup_failed", &e.about)?; // the day is closed either way
        }
        Ok(counted - leave)
    }
}
