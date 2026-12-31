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
    pub second: Option<Second>,
}

/// Another folder that gets every copy: a USB stick, or one that a cloud program sends away.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Second {
    pub folder: String,
    /// False while the stick is not in the computer.
    pub there: bool,
    /// When a copy last went there.
    pub at: i64,
}

/// A copy that should go to the second folder. It runs without the shop, so a slow stick never holds up the till.
pub struct CopyOut {
    from: PathBuf,
    chosen: PathBuf,
    shop: String,
}

impl CopyOut {
    /// Returns the name to give to `copied_out`.
    pub fn run(&self) -> Result<String> {
        let wrong = |e: io::Error| Error::about("second_failed", e);
        if !self.chosen.is_dir() {
            return Err(Error::about("second_failed", self.chosen.display()));
        }
        // A folder for each shop, because an owner may use one stick for two shops.
        let folder = self.chosen.join(&self.shop);
        fs::create_dir_all(&folder).map_err(wrong)?;
        let name = self.from.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (part, whole) = (folder.join(format!("{name}.part")), folder.join(&name));
        fs::copy(&self.from, &part).map_err(wrong)?;
        fs::OpenOptions::new().write(true).open(&part).and_then(|f| f.sync_all()).map_err(wrong)?;
        drop(check(&part)?);
        fs::rename(&part, &whole).map_err(wrong)?;
        clean(&folder)?;
        Ok(name)
    }
}

/// All copies in a folder, newest first.
fn copies(folder: &Path) -> Result<Vec<Backup>> {
    let mut list = vec![];
    for file in fs::read_dir(folder).map_err(failed)? {
        let file = file.map_err(failed)?;
        let name = file.file_name().to_string_lossy().into_owned();
        if name.ends_with(".db") {
            list.push(Backup { name, size: file.metadata().map_err(failed)?.len() as i64 });
        }
    }
    list.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(list)
}

/// Deletes our own copies that are not needed any more.
fn clean(folder: &Path) -> Result<()> {
    let all = copies(folder)?;
    let ours: Vec<&str> = all.iter().map(|b| b.name.as_str()).filter(|n| n.starts_with("PharmaSpot ")).collect();
    for old in too_old(&ours) {
        fs::remove_file(folder.join(old)).map_err(failed)?;
    }
    Ok(())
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
        let second = settings::get(&self.db, "second_folder")?.map(|folder| Second { there: Path::new(&folder).is_dir(), at: 0, folder });
        let second = second.map(|s| Ok::<_, Error>(Second { at: self.copy_outside_at()?.unwrap_or(0), ..s })).transpose()?;
        Ok(Backups { folder: folder.display().to_string(), list: copies(folder)?, second })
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
        clean(folder)?;
        Ok(name)
    }

    /// Every copy also goes to this folder. Empty: no longer. The first copy goes there at once, to see that it works.
    pub fn backup_second(&mut self, folder: &str) -> Result<()> {
        self.require_owner()?;
        if folder.is_empty() {
            self.db.execute("DELETE FROM setting WHERE key IN ('second_folder', 'second_at', 'second_name')", [])?;
            return audit(&self.db, self.now(), "second_folder", "");
        }
        let (chosen, own) = (PathBuf::from(folder), self.backup_folder()?.to_path_buf());
        fs::create_dir_all(&own).map_err(failed)?;
        let real = |p: &Path| p.canonicalize().map_err(|e| Error::about("second_failed", e));
        let (a, b) = (real(&chosen)?, real(&own)?);
        if a.starts_with(&b) {
            return Err(Error::new("second_same"));
        }
        let name = self.backup_now()?;
        CopyOut { from: own.join(&name), chosen, shop: self.outside_name()? }.run()?;
        settings::put(&self.db, "second_folder", folder)?;
        self.copied_out(&name)?;
        audit(&self.db, self.now(), "second_folder", folder)
    }

    /// "PharmaSpot, Sunrise Pharmacy", without signs that a file system refuses.
    fn outside_name(&self) -> Result<String> {
        let shop: String = settings::shop(&self.db)?.name.chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).take(60).collect();
        Ok(format!("PharmaSpot, {}", shop.trim()).trim_end_matches([',', ' ']).to_string())
    }

    pub(crate) fn copy_outside_at(&self) -> Result<Option<i64>> {
        Ok(settings::get(&self.db, "second_at")?.and_then(|t| t.parse().ok()))
    }

    /// The newest copy, when it is not in the second folder yet. Run it without holding the shop, then call `copied_out`.
    pub fn copy_out_due(&self) -> Result<Option<CopyOut>> {
        let Some(chosen) = settings::get(&self.db, "second_folder")? else { return Ok(None) };
        let folder = self.backup_folder()?;
        let newest = copies(folder)?.into_iter().map(|b| b.name).find(|n| n.starts_with("PharmaSpot "));
        let there = settings::get(&self.db, "second_name")?;
        Ok(match newest {
            Some(name) if Some(&name) != there.as_ref() => Some(CopyOut { from: folder.join(name), chosen: chosen.into(), shop: self.outside_name()? }),
            _ => None,
        })
    }

    pub fn copied_out(&self, name: &str) -> Result<()> {
        settings::put(&self.db, "second_name", name)?;
        settings::put(&self.db, "second_at", &self.now().to_string())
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
