//! PharmaSpot's rules: money, stock, permissions. No user interface and no Tauri in here.
pub mod api;
mod backup;
mod cash;
mod catalog;
mod delivery;
mod error;
mod owner;
mod refund;
mod report;
mod sale;
mod settings;
mod stock;
mod time;

pub use error::{Error, Result};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Of the database tables. Raise it together with a migration.
const VERSION: i64 = 1;

type Clock = Box<dyn Fn() -> i64 + Send>;

/// One open shop database, plus whether the owner is unlocked right now.
pub struct App {
    db: Connection,
    clock: Clock,
    owner_until: i64,
    backup_folder: Option<PathBuf>,
    /// Filled by the first search, emptied when a product changes.
    search_index: std::cell::OnceCell<Vec<catalog::Entry>>,
}

impl App {
    pub fn open(path: &Path) -> Result<Self> {
        Self::start(Connection::open(path)?, Box::new(|| jiff::Timestamp::now().as_millisecond()))
    }

    /// An empty shop in memory with a clock you control. For tests.
    pub fn in_memory(clock: Clock) -> Result<Self> {
        Self::start(Connection::open_in_memory()?, clock)
    }

    fn start(db: Connection, clock: Clock) -> Result<Self> {
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "FULL")?; // a power cut must not lose a finished sale
        db.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 {
            db.execute_batch(&format!(
                "BEGIN; {} PRAGMA user_version = {VERSION}; COMMIT;",
                include_str!("schema.sql")
            ))?;
        } else if version > VERSION {
            return Err(Error::new("newer_database"));
        }
        Ok(Self { db, clock, owner_until: 0, backup_folder: None, search_index: std::cell::OnceCell::new() })
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Reads for tests and diagnostics.
    pub fn count(&self, sql: &str) -> Result<i64> {
        Ok(self.db.query_row(sql, [], |r| r.get(0))?)
    }

    /// Raw access, so tests can prove the database refuses forbidden changes.
    pub fn execute_raw(&self, sql: &str) -> Result<usize> {
        Ok(self.db.execute(sql, [])?)
    }
}

fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

fn audit(db: &Connection, at: i64, action: &str, detail: &str) -> Result<()> {
    db.execute("INSERT INTO audit_log (at, action, detail) VALUES (?1, ?2, ?3)", (at, action, detail))?;
    Ok(())
}
