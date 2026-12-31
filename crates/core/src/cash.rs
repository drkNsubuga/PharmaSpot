//! The drawer: money in and out during the day, and the cash-up. Count first, compare afterwards.
use crate::{
    App, Error, Result, audit, new_id,
    past::{self, PastMark, PastPage},
    settings,
};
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

/// A drawer that was counted while the owner was away.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct CashWaiting {
    pub id: String,
    pub at: i64,
    pub counted: i64,
    pub note: String,
    pub check: CashCheck,
}

/// A finished cash-up, as it was written down then.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct CashUp {
    pub id: String,
    /// When the drawer was counted.
    pub at: i64,
    pub counted: i64,
    /// What stayed in the drawer for the next day.
    pub left: i64,
    pub note: String,
    pub check: CashCheck,
}

/// Up to where a drawer was counted. Numbers, not times: the drawer is right whatever the clock says.
#[derive(Clone)]
struct Mark {
    at: i64,
    /// What was in the drawer then.
    left: i64,
    sale: i64,
    refund: i64,
    cash: i64,
}

/// Everything until now.
const NOW: Mark = Mark { at: 0, left: 0, sale: i64::MAX, refund: i64::MAX, cash: i64::MAX };
const HERE: &str =
    "(SELECT max(coalesce(max(number), 0), 0) FROM sale), (SELECT coalesce(max(rowid), 0) FROM refund), (SELECT coalesce(max(rowid), 0) FROM cash_move)";

impl App {
    fn last_close(&self) -> Result<Mark> {
        let last = self
            .db
            .query_row("SELECT at, float_amount, sale_to, refund_to, cash_to FROM day_close ORDER BY rowid DESC LIMIT 1", [], |r| {
                Ok(Mark { at: r.get(0)?, left: r.get(1)?, sale: r.get(2)?, refund: r.get(3)?, cash: r.get(4)? })
            })
            .optional()?;
        if let Some(last) = last {
            return Ok(last);
        }
        self.opened(settings::shop(&self.db)?.float_amount)
    }

    /// The first drawer of a new shop.
    fn opened(&self, left: i64) -> Result<Mark> {
        let at = settings::get(&self.db, "opened_at")?.and_then(|t| t.parse().ok()).unwrap_or(0);
        // Sales from PharmaSpot 1.x have numbers below 0: that money is not in this drawer.
        Ok(Mark { at, left, sale: 0, refund: 0, cash: 0 })
    }

    /// Counts that wait for the owner, oldest first: id, note, and up to where.
    fn waiting(&self) -> Result<Vec<(String, String, Mark)>> {
        Ok(self
            .db
            .prepare_cached("SELECT id, note, at, counted, sale_to, refund_to, cash_to FROM cash_count WHERE approved_at IS NULL ORDER BY rowid")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, Mark { at: r.get(2)?, left: r.get(3)?, sale: r.get(4)?, refund: r.get(5)?, cash: r.get(6)? })))?
            .collect::<rusqlite::Result<_>>()?)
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

    fn moves(&self, from: &Mark, to: &Mark) -> Result<Vec<CashMove>> {
        Ok(self
            .db
            .prepare_cached(
                "SELECT id, at, kind, amount, note, EXISTS (SELECT 1 FROM cash_move u WHERE u.undoes = m.id)
                 FROM cash_move m WHERE rowid > ?1 AND rowid <= ?2 AND undoes IS NULL ORDER BY rowid DESC",
            )?
            .query_map([from.cash, to.cash], |r| {
                Ok(CashMove { id: r.get(0)?, at: r.get(1)?, kind: r.get(2)?, amount: r.get(3)?, note: r.get(4)?, undone: r.get(5)? })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Since somebody last counted the drawer, newest first.
    pub fn cash_moves(&self) -> Result<Vec<CashMove>> {
        let from = match self.waiting()?.pop() {
            Some((_, _, mark)) => mark,
            None => self.last_close()?,
        };
        self.moves(&from, &NOW)
    }

    /// Takes back a line that was a mistake. Only until somebody counts the drawer: then it is part of that count.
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

    fn between(&self, from: &Mark, to: &Mark) -> Result<CashCheck> {
        let sum = |sql: &str, after: i64, until: i64| -> Result<i64> { Ok(self.db.query_row(sql, [after, until], |r| r.get(0))?) };
        let sales = sum(
            "SELECT coalesce(sum(p.amount), 0) FROM sale s CROSS JOIN payment p ON s.id = p.sale_id WHERE p.method = 'cash' AND s.number > ?1 AND s.number <= ?2",
            from.sale,
            to.sale,
        )?;
        let refunds = sum("SELECT coalesce(sum(total), 0) FROM refund WHERE method = 'cash' AND rowid > ?1 AND rowid <= ?2", from.refund, to.refund)?;
        let moves = self.moves(from, to)?;
        let total = |out: bool| moves.iter().filter(|m| !m.undone && (m.amount < 0) == out).map(|m| m.amount.abs()).sum::<i64>();
        let (cash_in, cash_out) = (total(false), total(true));
        let expected = from.left + sales - refunds + cash_in - cash_out;
        Ok(CashCheck { since: from.at, float_amount: from.left, sales, refunds, cash_in, cash_out, expected, moves })
    }

    /// What should be in the drawer. Only the owner sees it, and only after counting.
    pub fn cash_check(&mut self) -> Result<CashCheck> {
        self.require_owner()?;
        if !self.waiting()?.is_empty() {
            return Err(Error::new("counts_waiting")); // each day is compared by itself, in order
        }
        self.between(&self.last_close()?, &NOW)
    }

    /// The owner is not here: the count is kept, and the money stays in the drawer. No PIN, and no answer whether it is right.
    pub fn cash_send(&mut self, id: &str, counted: i64, note: &str) -> Result<()> {
        if self.db.query_row("SELECT 1 FROM cash_count WHERE id = ?1", [id], |_| Ok(())).optional()?.is_some() {
            return Ok(()); // pressed twice
        }
        if uuid::Uuid::parse_str(id).is_err() || !(0..=1_000_000_000_000).contains(&counted) || note.chars().count() > 300 {
            return Err(Error::new("bad_request"));
        }
        let now = self.now();
        let tx = self.db.transaction()?;
        tx.execute(
            &format!("INSERT INTO cash_count (id, at, counted, note, sale_to, refund_to, cash_to) SELECT ?1, ?2, ?3, ?4, {HERE}"),
            (id, now, counted, note.trim()),
        )?;
        audit(&tx, now, "cash_counted", &counted.to_string())?;
        tx.commit()?;
        if let Err(e) = self.backup_now() {
            audit(&self.db, now, "backup_failed", &e.about)?;
        }
        Ok(())
    }

    /// Every count that waits, compared with its own day.
    pub fn cash_waiting(&mut self) -> Result<Vec<CashWaiting>> {
        self.require_owner()?;
        let mut from = self.last_close()?;
        let mut all = vec![];
        for (id, note, to) in self.waiting()? {
            all.push(CashWaiting { id, at: to.at, counted: to.left, note, check: self.between(&from, &to)? });
            from = to;
        }
        Ok(all)
    }

    /// Closes the oldest day that waits. The money stayed in the drawer, so the next day starts with it.
    pub fn cash_approve(&mut self, id: &str, note: &str) -> Result<()> {
        let count = self.cash_waiting()?.into_iter().next().filter(|c| c.id == id).ok_or_else(|| Error::new("already_done"))?;
        let note = [count.note.as_str(), note.trim()].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" / ");
        if count.counted != count.check.expected && note.is_empty() {
            return Err(Error::new("reason_needed"));
        }
        let now = self.now();
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO day_close (id, at, float_amount, expected, counted, note, sale_to, refund_to, cash_to)
             SELECT ?1, at, counted, ?3, counted, ?4, sale_to, refund_to, cash_to FROM cash_count WHERE id = ?2",
            (new_id(), id, count.check.expected, note),
        )?;
        tx.execute("UPDATE cash_count SET approved_at = ?2 WHERE id = ?1", (id, now))?;
        audit(&tx, now, "day_closed", &(count.counted - count.check.expected).to_string())?;
        Ok(tx.commit()?)
    }

    /// Finished cash-ups, newest first, each with the money that belonged to it.
    pub fn past_cash_ups(&mut self, after: Option<PastMark>) -> Result<PastPage<CashUp>> {
        const DAYS: usize = 30;
        self.require_owner()?;
        let found: Vec<(PastMark, CashUp, i64, Mark)> = self
            .db
            .prepare_cached(
                "SELECT rowid, id, at, counted, float_amount, note, expected, sale_to, refund_to, cash_to FROM day_close WHERE rowid < ?1 ORDER BY rowid DESC LIMIT ?2",
            )?
            .query_map((after.map_or(i64::MAX, |m| m.row), DAYS as i64 + 1), |r| {
                let (at, left) = (r.get(2)?, r.get(4)?);
                let check = CashCheck { since: 0, float_amount: 0, sales: 0, refunds: 0, cash_in: 0, cash_out: 0, expected: 0, moves: vec![] };
                let one = CashUp { id: r.get(1)?, at, counted: r.get(3)?, left, note: r.get(5)?, check };
                Ok((PastMark { at, row: r.get(0)? }, one, r.get(6)?, Mark { at, left, sale: r.get(7)?, refund: r.get(8)?, cash: r.get(9)? }))
            })?
            .collect::<rusqlite::Result<_>>()?;
        // Each begins where the one before it ended.
        let before: Vec<Option<Mark>> = found.iter().skip(1).map(|f| Some(f.3.clone())).chain([None]).collect();
        past::page(
            found.into_iter().zip(before).collect(),
            DAYS,
            |(f, _)| f.0,
            |((_, one, expected, to), before)| {
                let check = match before {
                    Some(from) => self.between(&from, &to)?,
                    None => {
                        // Nobody wrote down what the first drawer started with, and the setting may be another one by now.
                        let check = self.between(&self.opened(0)?, &to)?;
                        CashCheck { float_amount: expected - check.expected, ..check }
                    }
                };
                Ok(CashUp { check: CashCheck { expected, ..check }, ..one })
            },
        )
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
            &format!(
                "INSERT INTO day_close (id, at, float_amount, expected, counted, note, sale_to, refund_to, cash_to) SELECT ?1, ?2, ?3, ?4, ?5, ?6, {HERE}"
            ),
            (new_id(), now, leave, check.expected, counted, note.trim()),
        )?;
        audit(&self.db, now, "day_closed", &(counted - check.expected).to_string())?;
        if let Err(e) = self.backup_now() {
            audit(&self.db, now, "backup_failed", &e.about)?; // the day is closed either way
        }
        Ok(counted - leave)
    }
}
