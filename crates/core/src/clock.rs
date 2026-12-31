//! Old computers forget the date. Then expired medicine would count as good and sales would get a wrong day.
use crate::{App, Error, Result, audit, settings};
use rusqlite::OptionalExtension;
use serde::Serialize;
use std::cell::Cell;
use ts_rs::TS;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
/// 1 November 2026. Nobody can use this app before it existed, so an earlier clock is wrong. Raise it with a release.
const EARLIEST: i64 = 1_793_491_200_000;
/// A shop that was closed this long gets a question, because the clock may be ahead.
const LONG_CLOSED: i64 = 45 * DAY;

pub struct Clock {
    computer: Box<dyn Fn() -> i64 + Send>,
    /// Added to a computer clock that is behind, so time goes on from the newest record.
    shift: Cell<i64>,
    last_read: Cell<i64>,
}

impl Clock {
    pub fn new(computer: Box<dyn Fn() -> i64 + Send>) -> Self {
        let now = computer();
        Self { computer, shift: Cell::new(0), last_read: Cell::new(now) }
    }
}

/// Why the computer's clock looks wrong.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ClockDoubt {
    /// The clock may be ahead. Nothing works until somebody answers. Otherwise it is behind, and selling goes on.
    pub ahead: bool,
    /// False for a date before this app existed.
    pub possible: bool,
    pub computer: i64,
    /// When the shop was last used.
    pub last: i64,
}

impl App {
    /// The newest record, or the earliest possible moment.
    fn last_used(&self) -> i64 {
        let read = || -> rusqlite::Result<Option<String>> {
            self.db.prepare_cached("SELECT value FROM setting WHERE key = 'last_at'")?.query_row([], |r| r.get(0)).optional()
        };
        read().ok().flatten().and_then(|t| t.parse().ok()).unwrap_or(0).max(EARLIEST)
    }

    /// The time for every rule and record. It is never before the newest record.
    pub(crate) fn now(&self) -> i64 {
        let (computer, last) = ((self.clock.computer)(), self.last_used());
        let passed = computer - self.clock.last_read.replace(computer);
        let mut shift = self.clock.shift.get();
        if !(0..=DAY).contains(&passed) {
            self.owner_until.set(0); // somebody changed the clock: that must not keep the owner's pages open
            shift = 0;
        }
        if computer >= last {
            shift = 0;
        } else if computer + shift < last {
            shift = last - computer;
        }
        self.clock.shift.set(shift);
        computer + shift
    }

    /// The app was open now, also when nobody sold anything. Without this, medicine that expired
    /// since the last sale would count as good again. The screens ask for the status every few minutes.
    pub(crate) fn remember_time(&self) -> Result<()> {
        let (now, last) = (self.now(), self.last_used());
        if now - last > HOUR && self.clock_doubt().is_none() && settings::get(&self.db, "last_at")?.is_some() {
            settings::put(&self.db, "last_at", &now.to_string())?;
        }
        Ok(())
    }

    pub(crate) fn clock_doubt(&self) -> Option<ClockDoubt> {
        let (computer, last) = ((self.clock.computer)(), self.last_used());
        let used = settings::get(&self.db, "last_at").ok().flatten().is_some();
        let ahead = used && computer - last > LONG_CLOSED;
        (ahead || last - computer > HOUR).then_some(ClockDoubt { ahead, possible: computer >= EARLIEST, computer, last })
    }

    /// Somebody looked at the date and says it is right. Going back in time needs the owner,
    /// because expired medicine could be sold again.
    pub fn clock_right(&mut self) -> Result<()> {
        let Some(doubt) = self.clock_doubt() else { return Ok(()) };
        if !doubt.possible {
            return Err(Error::new("clock_impossible"));
        }
        if !doubt.ahead {
            self.require_owner()?;
        }
        audit(&self.db, doubt.computer, "clock_right", &doubt.last.to_string())
    }
}
