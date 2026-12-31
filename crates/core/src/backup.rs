//! Copies of the whole shop, so a broken disk or a mistake never loses it.
use crate::{App, Error, Result, audit, settings, time};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use ts_rs::TS;

/// The newest copies, one of each of the last days that have one, and one of each of the last months.
/// Pressing the button many times must never push the older days out.
const KEEP: (usize, usize, usize) = (10, 30, 12);

/// The names of copies that are not needed any more. `names` are ours, newest first.
fn too_old<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let (mut days, mut months) = (vec![], vec![]);
    names
        .iter()
        .enumerate()
        .filter(|(i, name)| {
            let when = name.trim_start_matches("PharmaSpot ");
            let new = |seen: &mut Vec<&'a str>, part: Option<&'a str>, most: usize| match part {
                Some(p) if seen.last() != Some(&p) => {
                    seen.push(p);
                    seen.len() <= most
                }
                _ => false,
            };
            let (day, month) = (new(&mut days, when.get(..10), KEEP.1), new(&mut months, when.get(..7), KEEP.2));
            *i >= KEEP.0 && !day && !month
        })
        .map(|(_, name)| *name)
        .collect()
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Backup {
    pub name: String,
    pub size: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Backups {
    pub folder: String,
    /// Newest first.
    pub list: Vec<Backup>,
}

fn failed(e: io::Error) -> Error {
    Error::about("backup_failed", e)
}

/// Opens a copy and reads all of it. A copy that was never checked is not a backup.
fn check(path: &Path) -> Result<Connection> {
    let broken = |_| Error::new("backup_broken");
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(broken)?;
    let state: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(broken)?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(broken)?;
    if version > crate::VERSION {
        return Err(Error::new("newer_database"));
    }
    if state != "ok" || version == 0 || settings::shop(&db).is_err() {
        return Err(Error::new("backup_broken"));
    }
    Ok(db)
}

impl App {
    pub fn keep_backups_in(&mut self, folder: PathBuf) {
        self.backup_folder = Some(folder);
    }

    fn backup_folder(&self) -> Result<&Path> {
        self.backup_folder.as_deref().ok_or_else(|| Error::about("backup_failed", "no folder"))
    }

    pub fn backups(&self) -> Result<Backups> {
        let folder = self.backup_folder()?;
        fs::create_dir_all(folder).map_err(failed)?;
        let mut list = vec![];
        for file in fs::read_dir(folder).map_err(failed)? {
            let file = file.map_err(failed)?;
            let name = file.file_name().to_string_lossy().into_owned();
            if name.ends_with(".db") {
                list.push(Backup { name, size: file.metadata().map_err(failed)?.len() as i64 });
            }
        }
        list.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(Backups { folder: folder.display().to_string(), list })
    }

    pub fn backup_now(&self) -> Result<String> {
        let zone = settings::shop(&self.db)?.time_zone;
        let folder = self.backup_folder()?;
        fs::create_dir_all(folder).map_err(failed)?;
        let mut name = format!("PharmaSpot {}.db", time::stamp(self.now(), &zone)?);
        while folder.join(&name).exists() {
            name = name.replace(".db", "_.db"); // never write over another copy; "_" sorts after "."
        }
        let part = folder.join(format!("{name}.part"));
        if part.exists() {
            fs::remove_file(&part).map_err(failed)?;
        }
        self.db.execute("VACUUM INTO ?1", [part.to_string_lossy()]).map_err(|e| Error::about("backup_failed", e))?;
        drop(check(&part)?);
        fs::OpenOptions::new().write(true).open(&part).and_then(|f| f.sync_all()).map_err(failed)?;
        fs::rename(&part, folder.join(&name)).map_err(failed)?;
        let all = self.backups()?.list;
        let ours: Vec<&str> = all.iter().map(|b| b.name.as_str()).filter(|n| n.starts_with("PharmaSpot ")).collect();
        for old in too_old(&ours) {
            fs::remove_file(folder.join(old)).map_err(failed)?;
        }
        Ok(name)
    }

    /// The app calls this every few minutes. It makes the first copy of each day.
    pub fn backup_if_due(&self) -> Result<()> {
        // A copy with a wrong date in its name would count as the newest one for a long time.
        if settings::get(&self.db, "shop")?.is_none() || self.clock_doubt().is_some_and(|d| d.ahead) {
            return Ok(());
        }
        let today = format!("PharmaSpot {}", self.today()?);
        if self.backups()?.list.iter().any(|b| b.name.starts_with(&today)) {
            return Ok(());
        }
        self.backup_now().map(|_| ())
    }

    /// Brings back a copy. The shop as it is now is saved first, so a restore can be undone.
    /// A new computer has no owner yet, so there it needs no PIN.
    pub fn restore(&mut self, name: &str) -> Result<()> {
        let running = settings::get(&self.db, "shop")?.is_some();
        if running {
            self.require_owner()?;
        }
        let all = self.backups()?;
        let known = all.list.iter().find(|b| b.name == name).ok_or_else(|| Error::new("backup_broken"))?;
        let copy = check(&self.backup_folder()?.join(&known.name))?;
        if running {
            self.backup_now()?;
        }
        // SQLite replaces everything in one step: after a power cut it is the old shop or the new one.
        rusqlite::backup::Backup::new(&copy, &mut self.db)?.run_to_completion(1000, std::time::Duration::ZERO, None)?;
        crate::migrate(&self.db)?; // the copy may be older than this version
        self.search_index.take();
        self.owner_lock();
        audit(&self.db, self.now(), "restored", name)
    }
}
