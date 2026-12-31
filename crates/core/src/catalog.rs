//! Products: saving, scanning and searching.
use crate::{App, Error, Result, audit, new_id, picture, settings, stock, time, vat};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Unit {
    /// "Tablet", "Strip" or "Box".
    pub name: String,
    /// How many base units it holds. The first unit is the base unit, so its size is 1.
    pub size: i64,
    pub price: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProductInput {
    /// None for a new product.
    pub id: Option<String>,
    pub name: String,
    pub strength: String,
    pub form: String,
    pub brand: String,
    pub shelf: String,
    /// Warn when fewer base units than this are left.
    pub low: i64,
    /// "warn" or "block": what happens when the count says zero.
    pub zero_rule: String,
    pub units: Vec<Unit>,
    pub barcodes: Vec<String>,
    /// Barcodes that sell another pack than the usual one, with the size of that pack. None keeps what is there.
    #[serde(default)]
    pub scans: Option<BTreeMap<String, i64>>,
    /// A new picture in base64, "" to remove it, or None to keep what is there.
    #[serde(default)]
    pub picture: Option<String>,
    /// With VAT or exempt. None keeps what is there. A new product is exempt until the owner says otherwise.
    #[serde(default)]
    pub vat: Option<bool>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Product {
    pub id: String,
    pub name: String,
    pub strength: String,
    pub form: String,
    pub brand: String,
    pub shelf: String,
    pub low: i64,
    pub zero_rule: String,
    pub units: Vec<Unit>,
    pub barcodes: Vec<String>,
    /// Barcodes that sell another pack than the usual one, with the size of that pack.
    pub scans: BTreeMap<String, i64>,
    /// Base units that may be sold. Can be below zero.
    pub stock: i64,
    /// Base units that are out of date and still on the shelf.
    pub expired_stock: i64,
    /// Base units of recalled batches that are still in the shop, and the numbers of those batches.
    pub recalled_stock: i64,
    pub recalled_batches: String,
    /// The batch to take first, and when it expires.
    pub batch: String,
    pub expires: String,
    /// "", "soon", "low", "zero", "recount", "expired" or "recalled".
    pub alert: String,
    pub months_left: Option<i32>,
    /// Changes when the picture changes. 0: no picture.
    pub picture: i64,
    /// Staff added it, and the owner has not looked at the price yet.
    pub unchecked: bool,
    /// False: exempt. It counts only while the shop has a VAT rate.
    pub vat: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Scanned {
    pub product: Product,
    pub unit: usize,
}

/// Where a pack is in the list now. Somebody may have added or removed a pack since the line was made,
/// so the size decides. 0: a line from before sizes were kept.
pub fn unit_now(units: &[Unit], unit: usize, size: i64) -> Option<usize> {
    match units.get(unit) {
        Some(u) if size == 0 || u.size == size => Some(unit),
        _ => units.iter().position(|u| u.size == size),
    }
}

/// The pack that a scan sells when nobody chose one: the strip, or one piece. Never a whole box by surprise.
fn usual(units: &[Unit]) -> usize {
    usize::from(units.get(1).is_some_and(|u| u.name != "Box"))
}

/// Barcodes that sell another pack than the usual one.
fn scans(db: &Connection, id: &str, units: &[Unit]) -> Result<BTreeMap<String, usize>> {
    let all: Vec<(String, i64)> = db
        .prepare_cached("SELECT code, unit_pos FROM product_barcode WHERE product_id = ?1")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(all.into_iter().map(|(code, pos)| (code, pos as usize)).filter(|(_, pos)| *pos != usual(units) && *pos < units.len()).collect())
}

/// A long number without its zeros in front. Old PharmaSpot versions saved 0012345678905 as 12345678905, and scanners
/// differ in the zeros they send.
pub fn long_number(code: &str) -> Option<&str> {
    let short = code.trim_start_matches('0');
    (short.len() >= 7 && short.bytes().all(|b| b.is_ascii_digit())).then_some(short)
}

/// The other product that a barcode belongs to, also when it was written with more or fewer zeros in front.
fn barcode_owner(db: &Connection, code: &str, id: &str) -> Result<Option<String>> {
    let zeros = long_number(code).map(|short| (0..=14_usize.saturating_sub(short.len())).map(|n| "0".repeat(n) + short).collect());
    let mut find = db.prepare_cached(
        "SELECT trim(p.name || ' ' || p.strength) FROM product_barcode b JOIN product p ON p.id = b.product_id WHERE code = ?1 AND p.id <> ?2",
    )?;
    for same in [vec![code.to_string()], zeros.unwrap_or_default()].concat() {
        if let Some(owner) = find.query_row([&same, id], |r| r.get(0)).optional()? {
            return Ok(Some(owner));
        }
    }
    Ok(None)
}

/// What search needs to know about a product, kept in memory.
pub struct Entry {
    id: String,
    name: String,
    amount: f64,
    words: Vec<String>,
}

pub fn text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn units(db: &Connection, id: &str) -> Result<Vec<Unit>> {
    Ok(db
        .prepare_cached("SELECT name, size, price FROM product_unit WHERE product_id = ?1 ORDER BY pos")?
        .query_map([id], |r| Ok(Unit { name: r.get(0)?, size: r.get(1)?, price: r.get(2)? }))?
        .collect::<rusqlite::Result<_>>()?)
}

fn barcodes(db: &Connection, id: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT code FROM product_barcode WHERE product_id = ?1 ORDER BY code")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn find(db: &Connection, id: &str, today: Date) -> Result<Product> {
    let mut p = db
        .query_row(
            "SELECT id, name, strength, form, brand, shelf, low, zero_rule, recount,
                    coalesce((SELECT at FROM product_picture WHERE product_id = product.id), 0), unchecked, vat
             FROM product WHERE id = ?1",
            [id],
            |r| {
                let recount: bool = r.get(8)?;
                Ok(Product {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    strength: r.get(2)?,
                    form: r.get(3)?,
                    brand: r.get(4)?,
                    shelf: r.get(5)?,
                    low: r.get(6)?,
                    zero_rule: r.get(7)?,
                    units: vec![],
                    barcodes: vec![],
                    scans: BTreeMap::new(),
                    stock: 0,
                    expired_stock: 0,
                    recalled_stock: 0,
                    recalled_batches: String::new(),
                    batch: String::new(),
                    expires: String::new(),
                    alert: if recount { "recount".into() } else { String::new() },
                    months_left: None,
                    picture: r.get(9)?,
                    unchecked: r.get(10)?,
                    vat: r.get(11)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| Error::new("no_product"))?;
    p.units = units(db, id)?;
    p.barcodes = barcodes(db, id)?;
    p.scans = scans(db, id, &p.units)?.into_iter().map(|(code, pos)| (code, p.units[pos].size)).collect();
    let state = stock::state(db, id, today)?;
    p.stock = state.sellable;
    p.expired_stock = state.expired;
    p.recalled_stock = state.recalled;
    p.recalled_batches = state.recalled_codes;
    p.months_left = time::months_left(&state.next_expires, today);
    if state.recalled > 0 {
        p.alert = "recalled".into(); // before anything else
    }
    if p.alert.is_empty() {
        p.alert = match () {
            () if state.only_expired => "expired",
            () if state.sellable <= 0 => "zero",
            () if p.months_left.is_some_and(|m| m <= 2) => "soon",
            () if state.sellable < p.low => "low",
            () => "",
        }
        .into();
    }
    p.batch = state.next_batch;
    p.expires = state.next_expires;
    Ok(p)
}

/// Each barcode of a product, and the pack it sells. None: the usual one.
type Before = BTreeMap<String, Option<Unit>>;

fn packs_scanned(db: &Connection, id: &str) -> Result<Before> {
    let units = units(db, id)?;
    let special = scans(db, id, &units)?;
    Ok(barcodes(db, id)?.into_iter().map(|code| (code.clone(), special.get(&code).map(|pos| units[*pos].clone()))).collect())
}

/// Writes the barcodes of a product whose packs are already saved. `before`: from `packs_scanned`, before anything changed.
fn save_barcodes(db: &Connection, id: &str, p: &ProductInput, before: &Before) -> Result<()> {
    let mut done: Vec<&str> = vec![];
    for code in p.barcodes.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
        if done.iter().any(|d| *d == code || long_number(d).is_some_and(|n| long_number(code) == Some(n))) {
            continue; // twice in the list
        }
        // What came over from 1.x may already be the same except for the zeros. That must not stop a new price.
        if !before.contains_key(code)
            && let Some(owner) = barcode_owner(db, code, id)?
        {
            return Err(Error::about("barcode_used", owner));
        }
        let pack = match &p.scans {
            Some(chosen) => match chosen.get(code) {
                Some(size) => p.units.iter().position(|u| u.size == *size).ok_or_else(|| Error::new("bad_request"))?,
                None => usual(&p.units),
            },
            None => {
                let old = before.get(code).cloned().flatten();
                old.and_then(|o| p.units.iter().position(|u| u.size == o.size).or_else(|| p.units.iter().position(|u| u.name == o.name)))
                    .unwrap_or(usual(&p.units))
            }
        };
        db.execute("INSERT INTO product_barcode VALUES (?1, ?2, ?3)", (code, id, pack as i64))?;
        done.push(code);
    }
    Ok(())
}

/// Lower case, without accents that people leave out when typing.
fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// "Amox500" and "amox 500mg" both become ["amox", "500", …].
fn words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut last = ' ';
    for c in fold(s).chars() {
        let kind = |c: char| if c.is_numeric() || c == '.' || c == '%' { 1 } else { i32::from(c.is_alphanumeric()) * 2 };
        if kind(c) != 0 {
            if kind(c) != kind(last) || out.is_empty() {
                out.push(String::new());
            }
            if let Some(w) = out.last_mut() {
                w.push(c);
            }
        }
        last = c;
    }
    out
}

/// One wrong, missing, extra or swapped letter, for words long enough to be sure.
fn nearly(typed: &str, word: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (typed.chars().collect(), word.chars().collect());
    if a.len() < 5 || !a[0].is_alphabetic() || b.len() + 1 < a.len() {
        return false;
    }
    let i = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let starts = |rest: &[char], from: usize| b.get(from..).is_some_and(|b| b.starts_with(rest));
    let from = |n: usize| a.get(n..).unwrap_or(&[]);
    starts(from(i + 1), i + 1)
        || starts(from(i), i + 1)
        || starts(from(i + 1), i)
        || (a.get(i) == b.get(i + 1) && a.get(i + 1) == b.get(i) && starts(from(i + 2), i + 2))
}

/// Another product on sale that is the same medicine.
pub fn twin(db: &Connection, id: &str, name: &str, strength: &str, form: &str, brand: &str) -> Result<Option<String>> {
    let found: Option<String> = db
        .query_row(
            "SELECT name || ' ' || strength FROM product WHERE lower(name) = lower(?1)
             AND lower(replace(strength, ' ', '')) = lower(replace(?2, ' ', ''))
             AND lower(form) = lower(?3) AND lower(brand) = lower(?4) AND id <> ?5 AND archived = 0",
            (name, strength, form, brand, id),
            |r| r.get(0),
        )
        .optional()?;
    Ok(found.map(|t| t.trim().to_string()))
}

impl App {
    pub fn product(&self, id: &str) -> Result<Product> {
        find(&self.db, id, self.today()?)
    }

    /// The owner looked at the prices of products that staff added. Without ids: all of them.
    pub fn products_checked(&mut self, ids: Vec<String>) -> Result<()> {
        self.require_owner()?;
        let now = self.now();
        let tx = self.db.transaction()?;
        let done = if ids.is_empty() {
            tx.execute("UPDATE product SET unchecked = 0 WHERE unchecked = 1", [])?
        } else {
            ids.iter().map(|id| tx.execute("UPDATE product SET unchecked = 0 WHERE id = ?1 AND unchecked = 1", [id])).sum::<rusqlite::Result<usize>>()?
        };
        audit(&tx, now, "products_checked", &done.to_string())?;
        Ok(tx.commit()?)
    }

    /// Takes a product off Sell and Stock, or brings it back. Old receipts and reports keep it.
    pub fn product_retire(&mut self, id: &str, retired: bool) -> Result<()> {
        self.require_owner()?;
        let (now, today) = (self.now(), self.today()?);
        let tx = self.db.transaction()?;
        let p = find(&tx, id, today)?;
        let name = format!("{} {}", p.name, p.strength).trim().to_string();
        if retired {
            if stock::batches(&tx, id, today)?.iter().any(|b| b.qty > 0) {
                return Err(Error::about("still_in_stock", name));
            }
            let used: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM held_sale WHERE instr(body, ?1)) OR EXISTS (SELECT 1 FROM delivery WHERE status <> 'approved' AND instr(lines, ?1))",
                [id],
                |r| r.get(0),
            )?;
            if used {
                return Err(Error::about("still_in_use", name));
            }
            // Another product may use the barcode from now on.
            tx.execute("DELETE FROM product_barcode WHERE product_id = ?1", [id])?;
        } else if let Some(twin) = twin(&tx, id, &p.name, &p.strength, &p.form, &p.brand)? {
            return Err(Error::about("already_have", twin));
        }
        tx.execute("UPDATE product SET archived = ?2, recount = 0 WHERE id = ?1", (id, retired))?;
        audit(&tx, now, if retired { "product_retired" } else { "product_back" }, &name)?;
        tx.commit()?;
        self.search_index.take();
        Ok(())
    }

    /// Products that are no longer sold.
    pub fn retired(&self) -> Result<Vec<Product>> {
        let today = self.today()?;
        let ids: Vec<String> = self
            .db
            .prepare("SELECT id FROM product WHERE archived = 1 ORDER BY lower(name), strength LIMIT 1000")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids.iter().map(|id| find(&self.db, id, today)).collect()
    }

    /// Every word must match the start of the name, strength, form or brand, in any order.
    /// Words with a typing mistake count only when nothing matches exactly: "aspir" must not show spironolactone.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Product>> {
        let today = self.today()?;
        self.search_ids(query, limit)?.iter().map(|id| find(&self.db, id, today)).collect()
    }

    pub(crate) fn search_ids(&self, query: &str, limit: usize) -> Result<Vec<&str>> {
        let typed = words(query);
        let index = match self.search_index.get() {
            Some(index) => index,
            None => {
                let index = self.build_index()?;
                self.search_index.get_or_init(|| index)
            }
        };
        let hits = |same: fn(&str, &str) -> bool| -> Vec<&Entry> {
            index.iter().filter(|e| typed.iter().all(|t| e.words.iter().any(|w| same(t, w)))).take(limit).collect()
        };
        let mut found = hits(|t, w| w.starts_with(t));
        if found.is_empty() {
            found = hits(|t, w| w.starts_with(t) || nearly(t, w));
        }
        Ok(found.iter().map(|e| e.id.as_str()).collect())
    }

    /// What this shop sells most often, from the 30 days before today.
    /// Today's sales do not count yet, so products keep their place all day and the hand learns it.
    pub fn popular(&self) -> Result<Vec<Product>> {
        let today = self.today()?;
        let (until, _) = time::day_bounds(today, &settings::shop(&self.db)?.time_zone)?;
        let ids: Vec<String> = self
            .db
            .prepare_cached(
                "SELECT l.product_id FROM sale s CROSS JOIN sale_line l ON l.sale_id = s.id JOIN product p ON p.id = l.product_id WHERE p.archived = 0 AND s.at >= ?1 AND s.at < ?2
                 GROUP BY l.product_id ORDER BY count(*) DESC, l.product_id LIMIT 24",
            )?
            .query_map((until - 30 * 86_400_000, until), |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let all = ids.iter().map(|id| find(&self.db, id, today)).collect::<Result<Vec<_>>>()?;
        Ok(all.into_iter().filter(|p| p.alert != "expired").take(12).collect())
    }

    /// Sorted by name, then lowest strength first, by number and not by letters.
    fn build_index(&self) -> Result<Vec<Entry>> {
        let mut index = self
            .db
            .prepare("SELECT id, name, strength, form, brand FROM product WHERE archived = 0")?
            .query_map([], |r| {
                let (name, strength): (String, String) = (r.get(1)?, r.get(2)?);
                Ok(Entry {
                    id: r.get(0)?,
                    amount: words(&strength).first().and_then(|w| w.parse().ok()).unwrap_or(0.0),
                    words: words(&format!("{name} {strength} {} {}", r.get::<_, String>(3)?, r.get::<_, String>(4)?)),
                    name: fold(&name),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        index.sort_by(|a, b| a.name.cmp(&b.name).then(a.amount.total_cmp(&b.amount)).then(a.id.cmp(&b.id)));
        Ok(index)
    }

    pub fn scan(&self, code: &str) -> Result<Scanned> {
        let hit: Option<(String, usize)> = self
            .db
            .query_row("SELECT product_id, unit_pos FROM product_barcode WHERE code = ?1", [code.trim()], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))
            .optional()?;
        let (id, unit) = match hit {
            Some(hit) => hit,
            None => self.without_zeros(code.trim())?.ok_or_else(|| Error::about("unknown_barcode", code.trim()))?,
        };
        Ok(Scanned { product: self.product(&id)?, unit })
    }

    /// Long numbers are the same with and without zeros in front, if exactly one product fits.
    fn without_zeros(&self, code: &str) -> Result<Option<(String, usize)>> {
        let Some(short) = long_number(code) else { return Ok(None) };
        let found: Vec<(String, usize)> = self
            .db
            .prepare_cached("SELECT DISTINCT product_id, unit_pos FROM product_barcode WHERE ltrim(code, '0') = ?1 LIMIT 2")?
            .query_map([short], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(if found.len() == 1 { found.into_iter().next() } else { None })
    }

    /// Anyone may add a product. Changing one, and so its prices, needs the owner. So does VAT.
    pub fn save_product(&mut self, p: ProductInput) -> Result<Product> {
        if p.id.is_some() || p.vat == Some(true) {
            self.require_owner()?;
        }
        let by_staff = p.id.is_none() && !self.owner_unlocked();
        let (now, today) = (self.now(), self.today()?);
        let tx = self.db.transaction()?;
        let id = Self::write_product(&tx, &p, now, by_staff)?;
        let saved = find(&tx, &id, today)?;
        audit(&tx, now, if p.id.is_some() { "product_changed" } else { "product_added" }, &format!("{} {}", saved.name, saved.strength))?;
        tx.commit()?;
        self.search_index.take();
        Ok(saved)
    }

    /// Checks and writes one product, also for the import of a spreadsheet. Returns its id.
    pub(crate) fn write_product(tx: &Connection, p: &ProductInput, now: i64, by_staff: bool) -> Result<String> {
        let (name, strength) = (text(&p.name), text(&p.strength));
        if name.is_empty() {
            return Err(Error::new("name_needed"));
        }
        if !["warn", "block"].contains(&p.zero_rule.as_str()) || p.low < 0 {
            return Err(Error::new("bad_request"));
        }
        let sizes_ok = p.units.first().is_some_and(|u| u.size == 1) && p.units.windows(2).all(|w| w[1].size > w[0].size);
        if !sizes_ok || p.units.iter().any(|u| u.price <= 0 || u.name.trim().is_empty()) {
            return Err(Error::new("units_wrong"));
        }
        let id = p.id.clone().unwrap_or_else(new_id);
        if let Some(twin) = twin(tx, &id, &name, &strength, p.form.trim(), &text(&p.brand))? {
            return Err(Error::about("already_have", twin));
        }
        tx.execute(
            "INSERT INTO product (id, name, strength, form, brand, shelf, low, zero_rule, created_at, unchecked)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (id) DO UPDATE SET unchecked = 0, name = ?2, strength = ?3, form = ?4, brand = ?5, shelf = ?6, low = ?7, zero_rule = ?8",
            (&id, &name, &strength, p.form.trim(), &text(&p.brand), p.shelf.trim(), p.low, &p.zero_rule, now, by_staff),
        )?;
        let before = packs_scanned(tx, &id)?;
        tx.execute("DELETE FROM product_unit WHERE product_id = ?1", [&id])?;
        tx.execute("DELETE FROM product_barcode WHERE product_id = ?1", [&id])?;
        for (pos, u) in p.units.iter().enumerate() {
            tx.execute("INSERT INTO product_unit VALUES (?1, ?2, ?3, ?4, ?5)", (&id, pos as i64, u.name.trim(), u.size, u.price))?;
        }
        save_barcodes(tx, &id, p, &before)?;
        if let Some(new) = &p.picture {
            picture::save(tx, &id, new, now)?;
        }
        if let Some(with) = p.vat {
            vat::mark(tx, now, &id, with)?;
        }
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_mistakes() {
        for (typed, word) in [("paracetmol", "paracetamol"), ("amoxycillin", "amoxicillin"), ("parcaetamol", "paracetamol"), ("ibuprofenn", "ibuprofen")] {
            assert!(nearly(typed, word), "{typed} should find {word}");
        }
        assert!(!nearly("met", "metformin"), "short words must match exactly");
        assert!(!nearly("metronidazole", "metformin"));
    }

    #[test]
    fn words_split_letters_from_numbers() {
        assert_eq!(words("Amox500mg 2.5%"), ["amox", "500", "mg", "2.5%"]);
    }
}
