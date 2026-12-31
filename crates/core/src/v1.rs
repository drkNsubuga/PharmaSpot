//! Brings products and sales over from PharmaSpot 1.x. It only ever reads the old files.
//!
//! 1.x kept each table in a text file with one JSON object per line. A later line with the same `_id` replaces an
//! earlier one. A backup is a zip that holds `backup.zip` and its SHA-256.
use crate::{
    App, Error, Result, audit, new_id, picture,
    sale::share,
    settings,
    stock::{self, Move},
    time,
};
use base64::Engine;
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};
use ts_rs::TS;

/// Something the owner should know before or after the move.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct V1Note {
    pub kind: String,
    pub count: usize,
    /// The first few, by name.
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct V1Summary {
    pub shop: String,
    pub products: usize,
    pub sales: usize,
    pub sales_total: i64,
    pub pictures: usize,
    pub first_at: Option<i64>,
    pub last_at: Option<i64>,
    /// "18" when 1.x added 18% VAT on top of its prices, "" when it did not. Here, a price is all that the customer pays.
    pub vat: String,
    pub notes: Vec<V1Note>,
}

struct Product {
    old_id: String,
    name: String,
    barcodes: Vec<String>,
    price: i64,
    qty: i64,
    low: i64,
    expires: String,
    archived: bool,
    picture: String,
}

struct Line {
    product: usize,
    name: String,
    qty: i64,
    price: i64,
    net: i64,
}

struct Sale {
    old_number: String,
    at: i64,
    discount: i64,
    total: i64,
    given: i64,
    method: &'static str,
    lines: Vec<Line>,
}

/// Where the old pictures are. They are read one by one, because together they can be very large.
pub enum Pictures {
    Zip(Vec<u8>),
    Folder(PathBuf),
}

/// Pictures still to be brought over: product and file name.
pub struct Waiting {
    from: Pictures,
    list: Vec<(String, String)>,
    all: usize,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct V1Picture {
    pub content: String,
    pub left: usize,
    pub all: usize,
}

pub struct V1 {
    from: Pictures,
    summary: V1Summary,
    products: Vec<Product>,
    sales: Vec<Sale>,
    phone: String,
    footer: String,
}

const LARGEST: u64 = 1 << 30;
const LARGEST_PICTURE: u64 = 20 << 20;

fn unzip(bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>> {
    let broken = |_| Error::new("v1_broken");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    let mut files = HashMap::new();
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(broken)?;
        let name = entry.name().map_err(broken)?.replace('\\', "/");
        // Pictures are not needed. Names are only looked up, never used as a path.
        if entry.is_file() && (name.ends_with(".db") || name == "backup.zip" || name == "sha256.txt") {
            let mut content = vec![];
            entry.take(LARGEST).read_to_end(&mut content).map_err(|_| Error::new("v1_broken"))?;
            files.insert(name, content);
        }
    }
    Ok(files)
}

/// The tables in a backup file, by name.
fn from_backup(bytes: &[u8]) -> Result<(HashMap<String, String>, Pictures)> {
    let mut outer = unzip(bytes)?;
    let (zip, inner) = match (outer.remove("backup.zip"), outer.get("sha256.txt")) {
        (Some(zip), Some(sum)) => {
            let real: String = Sha256::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();
            if String::from_utf8_lossy(sum).trim() != real {
                return Err(Error::new("v1_broken"));
            }
            let inner = unzip(&zip)?;
            (zip, inner)
        }
        _ => return Err(Error::new("v1_broken")),
    };
    let table = |(name, content): (String, Vec<u8>)| {
        Some((name.strip_prefix("databases/")?.strip_suffix(".db")?.to_string(), String::from_utf8_lossy(&content).into_owned()))
    };
    Ok((inner.into_iter().filter_map(table).collect(), Pictures::Zip(zip)))
}

impl Pictures {
    /// None when the file is missing or far too large. The name is a plain file name: `V1::read` checked it.
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        let mut content = vec![];
        match self {
            Self::Folder(folder) => fs::File::open(folder.join(name)).ok()?.take(LARGEST_PICTURE + 1).read_to_end(&mut content).ok()?,
            Self::Zip(zip) => {
                let mut zip = zip::ZipArchive::new(Cursor::new(zip)).ok()?;
                zip.by_name(&format!("uploads/{name}")).ok()?.take(LARGEST_PICTURE + 1).read_to_end(&mut content).ok()?
            }
        };
        Some(content).filter(|c| !c.is_empty() && c.len() as u64 <= LARGEST_PICTURE)
    }
}

/// Only a file directly in the folder: no path, no "..".
fn file_name(v: &Value) -> String {
    let name = plain(v);
    if name.starts_with('.') || name.contains(['/', '\\', ':']) { String::new() } else { name }
}

fn from_folder(folder: &Path) -> Result<HashMap<String, String>> {
    let read = |name: &str| fs::read(folder.join(format!("{name}.db"))).ok().map(|c| (name.to_string(), String::from_utf8_lossy(&c).into_owned()));
    Ok(["inventory", "transactions", "customers", "settings"].into_iter().filter_map(read).collect())
}

/// The rows as they are now, in the order they were first written, and how many lines were unreadable.
fn rows(text: &str) -> (Vec<Value>, usize) {
    let (mut rows, mut at, mut damaged): (Vec<Option<Value>>, HashMap<String, usize>, usize) = (vec![], HashMap::new(), 0);
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            damaged += 1;
            continue;
        };
        if row.get("_id").is_none() {
            continue; // a note about an index
        }
        let slot = *at.entry(plain(&row["_id"])).or_insert_with(|| {
            rows.push(None);
            rows.len() - 1
        });
        rows[slot] = if row["$$deleted"] == true { None } else { Some(row) };
    }
    (rows.into_iter().flatten().collect(), damaged)
}

/// A text or number as text. 1.x stored `&` as `&amp;`, sometimes more than once.
fn plain(v: &Value) -> String {
    let mut text = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    for _ in 0..5 {
        let before = text.clone();
        for (code, letter) in
            [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#x27;", "'"), ("&#x2F;", "/"), ("&#x5C;", "\\"), ("&#96;", "`"), ("&amp;", "&")]
        {
            text = text.replace(code, letter);
        }
        if text == before {
            break;
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "1,250.50" in whole minor units, rounded half up. None when it is not an amount.
fn money(v: &Value, decimals: u8) -> Option<i64> {
    let text = plain(v).replace([',', ' '], "");
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    if whole.len() > 12 || (whole.is_empty() && part.is_empty()) || !whole.chars().chain(part.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let digits = usize::from(decimals);
    let kept: String = part.chars().chain(std::iter::repeat('0')).take(digits).collect();
    let up = part.as_bytes().get(digits).is_some_and(|d| *d >= b'5');
    Some(format!("0{whole}{kept}").parse::<i64>().ok()? + i64::from(up))
}

/// '30-Jun-2028' → '2028-06'. Empty when there is no date.
fn month(v: &Value) -> String {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let text = plain(v).to_lowercase();
    let parts: Vec<&str> = text.split(['-', '/', ' ']).collect();
    let [day, name, year] = parts[..] else { return String::new() };
    let named = MONTHS.iter().position(|m| name.starts_with(m)).map(|m| m + 1);
    // Also '2028-06-30', from versions that used the browser's own date box.
    let (year, month) = if day.len() == 4 { (day, name.parse().ok()) } else { (year, named.or_else(|| name.parse().ok())) };
    month.and_then(|m| time::parse_month(&format!("{year}-{m:02}")).ok()).unwrap_or_default()
}

fn moment(v: &Value, zone: &str) -> Option<i64> {
    if let Some(ms) = v["$$date"].as_i64() {
        return Some(ms);
    }
    let text = plain(v);
    if let Ok(at) = text.parse::<Timestamp>() {
        return Some(at.as_millisecond());
    }
    let local: DateTime = text.replace(' ', "T").parse().ok()?;
    Some(local.to_zoned_datetime(TimeZone::get(zone).ok()?).ok()?.timestamp().as_millisecond())
}

#[derive(Default)]
pub struct Notes(pub Vec<V1Note>);

impl Notes {
    pub fn add(&mut self, kind: &str, name: &str) {
        let at = self.0.iter().position(|n| n.kind == kind).unwrap_or_else(|| {
            self.0.push(V1Note { kind: kind.into(), count: 0, names: vec![] });
            self.0.len() - 1
        });
        self.0[at].count += 1;
        if self.0[at].names.len() < 12 && !name.is_empty() {
            self.0[at].names.push(name.into());
        }
    }
}

fn product(row: &Value, decimals: u8, notes: &mut Notes) -> Product {
    let old_id = plain(&row["_id"]);
    let name = Some(plain(&row["name"])).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Product {old_id}"));
    let price = money(&row["price"], decimals).unwrap_or(0);
    if price == 0 {
        notes.add("no_price", &name);
    }
    let tracked = plain(&row["stock"]) != "0";
    let amount = plain(&row["quantity"]).parse::<f64>().unwrap_or(0.0);
    if !tracked {
        notes.add("not_counted", &name);
    } else if amount < 0.0 {
        notes.add("below_zero", &name);
    }
    let code = plain(&row["barcode"]);
    Product {
        barcodes: if ["", "0", "NaN", "null"].contains(&code.as_str()) { vec![] } else { vec![code] },
        price,
        qty: if tracked { amount.clamp(0.0, 1e9) as i64 } else { 0 },
        low: plain(&row["minStock"]).parse().unwrap_or(0).max(0),
        expires: month(&row["expirationDate"]),
        archived: false,
        picture: file_name(&row["img"]),
        old_id,
        name,
    }
}

impl V1 {
    fn read(tables: &HashMap<String, String>, from: Pictures, shop: &settings::Shop, today: jiff::civil::Date) -> Result<Self> {
        let table = |name: &str| rows(tables.get(name).map_or("", String::as_str));
        if !tables.contains_key("inventory") {
            return Err(Error::new("v1_broken"));
        }
        let mut notes = Notes::default();
        let ((inventory, bad1), (orders, bad2)) = (table("inventory"), table("transactions"));
        for _ in 0..bad1 + bad2 {
            notes.add("damaged", "");
        }
        let mut products: Vec<Product> = inventory.iter().map(|r| product(r, shop.decimals, &mut notes)).collect();
        let (mut names, mut codes) = (HashMap::new(), HashMap::new());
        for p in &mut products {
            if time::expired(&p.expires, today) && p.qty > 0 {
                notes.add("expired", &p.name);
            }
            if names.insert(p.name.to_lowercase(), ()).is_some() {
                notes.add("same_name", &p.name);
            }
            if p.barcodes.first().is_some_and(|c| codes.insert(c.clone(), ()).is_some()) {
                p.barcodes.clear();
                notes.add("same_barcode", &p.name);
            }
        }
        let mut find: HashMap<String, usize> = products.iter().enumerate().map(|(i, p)| (p.old_id.clone(), i)).collect();
        let mut sales = vec![];
        for row in &orders {
            if plain(&row["status"]) != "1" {
                notes.add("unfinished", "");
                continue;
            }
            let (Some(at), Some(total)) = (moment(&row["date"], &shop.time_zone), money(&row["total"], shop.decimals)) else {
                notes.add("unreadable_sale", &plain(&row["_id"]));
                continue;
            };
            let mut lines = vec![];
            for item in row["items"].as_array().into_iter().flatten() {
                let (id, name) = (plain(&item["id"]), plain(&item["product_name"]));
                let product = *find.entry(id.clone()).or_insert_with(|| {
                    // Deleted in 1.x. Old receipts still need it, but nobody can sell it.
                    notes.add("deleted", &name);
                    products.push(Product {
                        old_id: id,
                        name: name.clone(),
                        barcodes: vec![],
                        price: 0,
                        qty: 0,
                        low: 0,
                        expires: String::new(),
                        archived: true,
                        picture: String::new(),
                    });
                    products.len() - 1
                });
                let (price, amount) = (money(&item["price"], shop.decimals).unwrap_or(0), plain(&item["quantity"]).parse::<f64>().unwrap_or(1.0));
                let name = if name.is_empty() { products[product].name.clone() } else { name };
                lines.push(if amount >= 1.0 && amount.fract() == 0.0 && amount < 1e9 {
                    Line { product, name, qty: amount as i64, price, net: 0 }
                } else {
                    Line { product, name: format!("{name} × {amount}"), qty: 1, price: (price as f64 * amount).max(0.0).round() as i64, net: 0 }
                });
            }
            if lines.is_empty() {
                notes.add("unreadable_sale", &plain(&row["_id"]));
                continue;
            }
            // The customer paid `total`: after the discount, with tax. Each line gets its share, so refunds are exact.
            let mut sums: Vec<i64> = lines.iter().map(|l| l.price * l.qty).collect();
            if sums.iter().all(|s| *s == 0) {
                sums[0] = 1;
            }
            for (line, net) in lines.iter_mut().zip(share(&sums, total)) {
                line.net = net;
            }
            let method = if plain(&row["payment_type"]).to_lowercase().contains("card") || plain(&row["payment_type"]) == "3" { "card" } else { "cash" };
            sales.push(Sale {
                old_number: plain(&row["_id"]),
                at,
                discount: money(&row["discount"], shop.decimals).unwrap_or(0),
                total,
                given: money(&row["paid"], shop.decimals).unwrap_or(total).max(total),
                method,
                lines,
            });
        }
        sales.sort_by_key(|s| s.at);
        for _ in table("customers").0 {
            notes.add("customers", "");
        }
        let old = table("settings").0.pop().unwrap_or(Value::Null);
        let old = &old["settings"];
        let charged = old["charge_tax"] == true || ["on", "true"].contains(&plain(&old["charge_tax"]).as_str());
        let rate = Some(plain(&old["percentage"])).filter(|p| charged && p.parse::<f64>().is_ok_and(|p| p > 0.0));
        let summary = V1Summary {
            shop: plain(&old["store"]),
            products: products.iter().filter(|p| !p.archived).count(),
            sales: sales.len(),
            pictures: products.iter().filter(|p| !p.picture.is_empty()).count(),
            sales_total: sales.iter().map(|s| s.total).sum(),
            first_at: sales.first().map(|s| s.at),
            last_at: sales.last().map(|s| s.at),
            vat: rate.unwrap_or_default(),
            notes: notes.0,
        };
        Ok(Self { from, summary, products, sales, phone: plain(&old["contact"]), footer: plain(&old["footer"]) })
    }
}

impl App {
    /// Where 1.x keeps its files on this computer.
    pub fn look_for_v1_in(&mut self, folder: PathBuf) {
        self.v1_folder = Some(folder);
    }

    /// Reads 1.x and shows what would come over. Changes nothing. `file` is a backup in base64; without it, this
    /// looks for 1.x on this computer and answers None when it is not there.
    pub fn v1_read(&mut self, file: Option<String>) -> Result<Option<V1Summary>> {
        let (tables, pictures) = match (file, &self.v1_folder) {
            (Some(file), _) => from_backup(&base64::prelude::BASE64_STANDARD.decode(file).map_err(|_| Error::new("v1_broken"))?)?,
            (None, Some(folder)) if folder.join("inventory.db").is_file() => {
                // server/databases and uploads are both in the folder of 1.x.
                let uploads = folder.ancestors().nth(2).unwrap_or(folder).join("uploads");
                (from_folder(folder)?, Pictures::Folder(uploads))
            }
            _ => return Ok(None),
        };
        let v1 = V1::read(&tables, pictures, &settings::shop(&self.db)?, self.today()?)?;
        let summary = v1.summary.clone();
        self.v1 = Some(v1);
        Ok(Some(summary))
    }

    /// Writes what `v1_read` showed. Everything comes over, or nothing does.
    pub fn v1_import(&mut self) -> Result<V1Summary> {
        self.require_owner()?;
        if self.count("SELECT count(*) FROM product")? + self.count("SELECT count(*) FROM sale")? > 0 {
            return Err(Error::new("v1_not_empty"));
        }
        let v1 = self.v1.take().ok_or_else(|| Error::new("v1_broken"))?;
        let now = self.now();
        let tx = self.db.transaction()?;
        let ids: Vec<String> = v1.products.iter().map(|_| new_id()).collect();
        for (id, p) in ids.iter().zip(&v1.products) {
            tx.prepare_cached(
                "INSERT INTO product (id, name, strength, form, brand, shelf, low, zero_rule, created_at, archived)
                 VALUES (?1, ?2, '', 'other', '', '', ?3, 'warn', ?4, ?5)",
            )?
            .execute((id, &p.name, p.low, now, p.archived))?;
            // 1.x did not say whether it counted tablets, strips or boxes.
            tx.prepare_cached("INSERT INTO product_unit VALUES (?1, 0, 'Piece', 1, ?2)")?.execute((id, p.price))?;
            for code in &p.barcodes {
                tx.prepare_cached("INSERT INTO product_barcode VALUES (?1, ?2, 0)")?.execute((code, id))?;
            }
            if p.qty > 0 {
                let batch = stock::batch_id(&tx, id, "", &p.expires, (0, 1))?;
                stock::record(&tx, now, Move { product: id, batch: &batch, qty: p.qty, kind: "count", reference: "v1", note: "PharmaSpot 1.x" })?;
            }
        }
        // Old sales count down from -1, so new receipts still start at 1 and stay in order.
        for (number, s) in (-(v1.sales.len() as i64)..).zip(&v1.sales) {
            let id = new_id();
            tx.prepare_cached("INSERT INTO sale (id, number, at, gross, discount, total, old_number) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?.execute((
                &id,
                number,
                s.at,
                s.total + s.discount,
                s.discount,
                s.total,
                &s.old_number,
            ))?;
            for (pos, l) in s.lines.iter().enumerate() {
                tx.prepare_cached(
                    "INSERT INTO sale_line (id, sale_id, pos, product_id, name, unit, unit_size, qty, price, net, cost)
                     VALUES (?1, ?2, ?3, ?4, ?5, 'Piece', 1, ?6, ?7, ?8, 0)",
                )?
                .execute((new_id(), &id, pos as i64, &ids[l.product], &l.name, l.qty, l.price, l.net))?;
            }
            tx.prepare_cached("INSERT INTO payment VALUES (?1, ?2, ?3, ?4, ?5, '')")?.execute((new_id(), &id, s.method, s.total, s.given))?;
        }
        let mut shop = settings::shop(&tx)?;
        for (field, old) in [(&mut shop.phone, v1.phone), (&mut shop.footer, v1.footer)] {
            if field.is_empty() {
                *field = old;
            }
        }
        settings::put(&tx, "shop", &serde_json::to_string(&shop)?)?;
        audit(&tx, now, "moved_from_v1", &format!("{} products, {} sales", v1.summary.products, v1.summary.sales))?;
        tx.commit()?;
        self.search_index.take();
        let list: Vec<_> = ids.into_iter().zip(v1.products).filter(|(_, p)| !p.picture.is_empty()).map(|(id, p)| (id, p.picture)).collect();
        self.v1_pictures = Some(Waiting { from: v1.from, all: list.len(), list });
        Ok(v1.summary)
    }

    /// The next old picture as it was, for the screen to make small. None when there are no more.
    /// The owner agreed to the whole move, and only products from that move get one. So this goes on after the owner
    /// went back to selling, which locks the owner's pages.
    pub fn v1_next_picture(&mut self) -> Result<Option<V1Picture>> {
        let Some(waiting) = &mut self.v1_pictures else { return Ok(None) };
        while let Some((_, name)) = waiting.list.last() {
            if let Some(content) = waiting.from.read(name) {
                let content = base64::prelude::BASE64_STANDARD.encode(content);
                return Ok(Some(V1Picture { content, left: waiting.list.len(), all: waiting.all }));
            }
            waiting.list.pop();
        }
        self.v1_pictures = None;
        Ok(None)
    }

    /// Saves the small version of the picture that `v1_next_picture` gave. Empty: it was not a picture, skip it.
    pub fn v1_save_picture(&mut self, content: &str) -> Result<()> {
        let next = self.v1_pictures.as_mut().and_then(|w| w.list.pop());
        match next {
            Some((product, _)) if !content.is_empty() => picture::save(&self.db, &product, content, self.now()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn old_texts_amounts_and_dates() {
        assert_eq!(plain(&json!("A &amp;amp; B&#x2F;C  &lt;5")), "A & B/C <5");
        for (text, shillings, cents) in [("1,250.50", 1251, 125050), ("95", 95, 9500), ("0.005", 0, 1), (".5", 1, 50)] {
            assert_eq!((money(&json!(text), 0), money(&json!(text), 2)), (Some(shillings), Some(cents)), "{text}");
        }
        assert_eq!(money(&json!(2500), 0), Some(2500));
        for bad in [json!("-5"), json!("abc"), json!(""), json!(null), json!("1.2.3")] {
            assert_eq!(money(&bad, 0), None, "{bad}");
        }
        for (text, want) in
            [("30-Jun-2028", "2028-06"), ("01-December-2026", "2026-12"), ("2028-06-30", "2028-06"), ("", ""), ("soon", ""), ("31/02/2027", "2027-02")]
        {
            assert_eq!(month(&json!(text)), want, "{text}");
        }
        let nine = 1_798_610_400_000;
        for date in [json!("2026-12-30T06:00:00.000Z"), json!("2026-12-30 09:00:00"), json!({"$$date": nine})] {
            assert_eq!(moment(&date, "Africa/Kampala"), Some(nine), "{date}");
        }
    }

    #[test]
    fn later_lines_replace_earlier_ones() {
        let text = "{\"_id\":1,\"n\":\"a\"}\n{\"$$indexCreated\":{\"fieldName\":\"_id\"}}\nbroken{\n{\"_id\":2,\"n\":\"b\"}\n{\"_id\":1,\"n\":\"c\"}\n{\"$$deleted\":true,\"_id\":2}\n";
        let (rows, damaged) = rows(text);
        assert_eq!(rows, [json!({"_id": 1, "n": "c"})]);
        assert_eq!(damaged, 1);
    }
}
