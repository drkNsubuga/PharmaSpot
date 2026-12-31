//! PharmaSpot's rules: money, stock, permissions. No user interface and no Tauri in here.
pub mod api;
mod backup;
mod cash;
mod catalog;
mod clock;
mod delivery;
mod error;
mod export;
mod import;
mod many;
mod owner;
mod past;
mod picture;
mod recall;
mod refund;
mod report;
mod sale;
mod settings;
mod sheet;
mod stock;
mod strength;
mod time;
mod v1;
mod vat;

pub use backup::CopyOut;
pub use error::{Error, Result};
pub use export::{ExportInput, SheetFile};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Of the database tables. Raise it together with a migration.
const VERSION: i64 = MIGRATIONS.len() as i64;
/// Each brings the database from the version before it to its own. Never change one that has been released: add another.
const MIGRATIONS: [&str; 10] = [
    include_str!("schema.sql"),
    include_str!("migration-2.sql"),
    include_str!("migration-3.sql"),
    include_str!("migration-4.sql"),
    include_str!("migration-5.sql"),
    include_str!("migration-6.sql"),
    include_str!("migration-7.sql"),
    include_str!("migration-8.sql"),
    include_str!("migration-9.sql"),
    include_str!("migration-10.sql"),
];

/// One open shop database, plus whether the owner is unlocked right now.
pub struct App {
    db: Connection,
    clock: clock::Clock,
    owner_until: std::cell::Cell<i64>,
    backup_folder: Option<PathBuf>,
    v1_folder: Option<PathBuf>,
    v1: Option<v1::V1>,
    v1_pictures: Option<v1::Waiting>,
    /// The spreadsheet that is being looked at, until its products come in.
    sheet: Option<import::Sheet>,
    /// Filled by the first search, emptied when a product changes.
    search_index: std::cell::OnceCell<Vec<catalog::Entry>>,
}

fn version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Every step happens completely or not at all.
fn migrate(db: &Connection) -> Result<()> {
    let from = version(db)?;
    if from > VERSION {
        return Err(Error::new("newer_database"));
    }
    for (at, step) in MIGRATIONS.iter().enumerate().skip(from as usize) {
        db.execute_batch(&format!("BEGIN; {step} PRAGMA user_version = {}; COMMIT;", at + 1))?;
    }
    Ok(())
}

impl App {
    pub fn open(path: &Path) -> Result<Self> {
        // Before an update changes the tables, keep the shop as it was.
        let before = Connection::open(path)?;
        if (1..VERSION).contains(&version(&before)?) {
            let copy = path.with_extension("before-update.db");
            let _ = std::fs::remove_file(&copy);
            before.execute("VACUUM INTO ?1", [copy.to_string_lossy()])?;
        }
        drop(before);
        Self::start(Connection::open(path)?, Box::new(|| jiff::Timestamp::now().as_millisecond()))
    }

    /// An empty shop in memory with a clock you control. For tests.
    pub fn in_memory(clock: Box<dyn Fn() -> i64 + Send>) -> Result<Self> {
        Self::start(Connection::open_in_memory()?, clock)
    }

    fn start(db: Connection, clock: Box<dyn Fn() -> i64 + Send>) -> Result<Self> {
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "FULL")?; // a power cut must not lose a finished sale
        db.pragma_update(None, "foreign_keys", true)?;
        migrate(&db)?;
        let clock = clock::Clock::new(clock);
        Ok(Self {
            db,
            clock,
            owner_until: 0.into(),
            backup_folder: None,
            v1_folder: None,
            v1: None,
            v1_pictures: None,
            sheet: None,
            search_index: std::cell::OnceCell::new(),
        })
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
