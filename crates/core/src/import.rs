//! Brings products and opening stock in from a spreadsheet. First everything is read and shown, then it is saved.
//! Products that are already there stay as they are, so the same file twice changes nothing.
use crate::{
    App, Error, Result, audit,
    catalog::{ProductInput, Unit, long_number},
    settings,
    sheet::{self, Cell, Row},
    stock::{self, Move},
    time,
    v1::{Notes, V1Note},
};
use base64::Engine;
use jiff::civil::Date;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use ts_rs::TS;

/// What a column can hold. The screen has a text for each.
const FIELDS: [&str; 20] = [
    "name",
    "strength",
    "form",
    "brand",
    "shelf",
    "low",
    "barcode",
    "zero",
    "vat",
    "pack",
    "price",
    "strip_size",
    "strip_price",
    "box_size",
    "box_price",
    "stock",
    "stock_pack",
    "batch",
    "expires",
    "cost",
];
/// Common names of columns, without spaces and signs. The headings of our own template come from the screen, in every language.
const HEADINGS: [(&str, &str); 15] = [
    ("name", "name product productname medicine drug drugname item itemname description genericname"),
    ("strength", "strength dose dosage"),
    ("form", "form dosageform"),
    ("brand", "brand brandname tradename"),
    ("shelf", "shelf location rack bin"),
    ("low", "low lowstock lowstocklevel minstock minimumstock reorderlevel reorderpoint"),
    ("barcode", "barcode barcodes barcodenumber ean ean13 gtin upc"),
    ("pack", "unit baseunit uom unitofmeasure"),
    ("price", "price sellingprice saleprice unitprice retailprice"),
    ("stock", "stock quantity qty openingstock instock qtyinstock quantityinstock stockonhand"),
    ("batch", "batch batchno batchnumber lot lotno lotnumber"),
    ("expires", "expiry expirydate expirationdate expires exp expdate"),
    ("cost", "cost costprice unitcost buyingprice purchaseprice"),
    ("strip_price", "stripprice"),
    ("vat", "vat vatable taxable"),
];
/// Each form with the pack people count it in.
const FORMS: [(&str, &str, &str); 8] = [
    ("tablet", "Tablet", "tablets tab tabs caplet caplets"),
    ("capsule", "Capsule", "capsules cap caps"),
    ("syrup", "Bottle", "syrups suspension solution elixir linctus"),
    ("cream", "Tube", "creams ointment gel"),
    ("injection", "Vial", "injections injectable ampoule vial inj"),
    ("inhaler", "Inhaler", "inhalers"),
    ("sachet", "Sachet", "sachets"),
    ("other", "Piece", "others"),
];
const PACKS: [(&str, &str); 10] = [
    ("Tablet", "tablets tab tabs"),
    ("Capsule", "capsules cap caps"),
    ("Bottle", "bottles"),
    ("Tube", "tubes"),
    ("Vial", "vials ampoule ampoules"),
    ("Inhaler", "inhalers"),
    ("Sachet", "sachets"),
    ("Piece", "pieces pcs pc each"),
    ("Strip", "strips blister blisters"),
    ("Box", "boxes"),
];

/// What can stand in a column. The screen adds the words of every language.
const RULES: [(&str, &str); 2] = [("warn", ""), ("block", "")];
const VAT: [(&str, &str); 2] = [("vat_yes", "yes y true 1 withvat vatable taxable"), ("vat_no", "no n false 0 exempt")];

/// So large that nothing real is refused, and so small that no sum gets too large.
const MOST_MONEY: i64 = 100_000_000_000;
const MOST_UNITS: i64 = 9_999_999;
const MOST_IN_PACK: i64 = 100_000;
/// Enough to see that everything was understood, and few enough for a page.
const SHOWN: usize = 20;
const PROBLEMS_SHOWN: usize = 500;

/// A text as people read it, and what it means: ["Prix d’une unité", "price"].
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct SheetWord {
    pub text: String,
    /// A column, a form such as "tablet", a pack such as "Tablet", or "warn", "block", "vat_yes" and "vat_no".
    pub key: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SheetColumn {
    pub heading: String,
    /// The first few values, to recognise it.
    pub examples: Vec<String>,
    /// One of `FIELDS`, or "" when it is not recognised or not needed.
    pub field: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SheetRead {
    /// The row with the headings, as the spreadsheet program counts.
    pub heading_row: usize,
    pub rows: usize,
    pub columns: Vec<SheetColumn>,
}

/// Why a row cannot come in.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SheetProblem {
    pub row: usize,
    pub name: String,
    /// The screen turns it into a sentence.
    pub code: String,
    pub about: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SheetBatch {
    pub code: String,
    /// "2028-05", or empty.
    pub expires: String,
    /// Base units.
    pub qty: i64,
    /// Cost of `cost_size` base units, or 0.
    pub cost: i64,
    pub cost_size: i64,
}

/// A product as it will come in.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SheetProduct {
    pub row: usize,
    pub name: String,
    pub units: Vec<Unit>,
    pub barcodes: Vec<String>,
    pub vat: bool,
    pub batches: Vec<SheetBatch>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SheetCheck {
    /// New products, and the batches that come with them.
    pub products: usize,
    pub batches: usize,
    /// Products that are in the shop already. They stay as they are.
    pub there: usize,
    /// Rows that stay out.
    pub problem_rows: usize,
    /// The first of them.
    pub problems: Vec<SheetProblem>,
    pub notes: Vec<V1Note>,
    /// The first new products.
    pub first: Vec<SheetProduct>,
}

/// A file that was read.
pub struct Sheet {
    rows: Vec<Row>,
    /// Where the headings are in `rows`.
    head: usize,
    words: HashMap<String, Vec<String>>,
    columns: HashMap<String, usize>,
    /// What the person saw and agreed to.
    seen: Option<[usize; 4]>,
}

/// "Prix d’une unité" and "PRIX D'UNE UNITE" are one text.
fn plain(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ó' => 'o',
            'ù' | 'û' | 'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn is_one_of(list: &str, word: &str) -> bool {
    !word.is_empty() && list.split(' ').any(|w| w == word)
}

/// The key itself, or one of its other names.
fn is_named(text: &str, key: &str, names: &str) -> bool {
    let text = plain(text);
    text == key.to_lowercase() || is_one_of(names, &text)
}

/// The same medicine: "Paracetamol 500mg" and "Paracetamol" with "500 mg".
fn key(name: &str, strength: &str, form: &str, brand: &str) -> String {
    let squeeze = |s: String| s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    format!("{}\n{}\n{}", squeeze(format!("{name}{strength}")), squeeze(form.into()), squeeze(brand.into()))
}

/// Long numbers are one barcode, with or without zeros in front.
fn same_code(code: &str) -> String {
    long_number(code).unwrap_or(code).to_string()
}

/// Digits in minor units. More decimals than the currency has are refused, never rounded.
fn minor(whole: &str, part: &str, decimals: u8) -> std::result::Result<i64, &'static str> {
    let (part, digits) = (part.trim_end_matches('0'), usize::from(decimals));
    if part.len() > digits {
        return Err("decimals");
    }
    let whole = whole.trim_start_matches('0');
    if whole.len() > 12 {
        return Err("too_much");
    }
    format!("0{whole}{part:0<digits$}").parse().map_err(|_| "no_number")
}

/// "5/10" that Excel turned into "05-Oct" or "Oct-05". In a .csv that is all that is left of it.
fn was_date(text: &str) -> bool {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let day = |a: &str, b: &str| a.len() <= 2 && a.parse::<u8>().is_ok() && MONTHS.contains(&b.to_lowercase().as_str());
    text.split_once('-').is_some_and(|(a, b)| day(a, b) || day(b, a))
}

/// "1,250.50", "1 250,50" or "UGX 1250". A text that can mean two amounts, such as "1.500", is refused.
fn amount(text: &str, decimals: u8) -> std::result::Result<i64, &'static str> {
    let mut clean = String::new();
    for c in text.chars().filter(|c| !c.is_whitespace() && !['\'', '’'].contains(c)) {
        let zero = [0x660, 0x6f0].into_iter().find(|z| (*z..z + 10).contains(&(c as u32))); // digits of Arabic keyboards
        clean.push(match (c, zero) {
            (_, Some(z)) => char::from(b'0' + (c as u32 - z) as u8),
            ('٫', _) => '.',
            ('٬', _) => ',',
            _ => c,
        });
    }
    let whole_first = |s: &str| s.bytes().next().is_some_and(|b| b.is_ascii_digit());
    if !whole_first(&clean) || !clean.bytes().all(|b| b.is_ascii_digit() || b == b',' || b == b'.') {
        return Err("no_number");
    }
    let count = |c: char| clean.matches(c).count();
    let thousands = |s: &str, sign: char| {
        let groups: Vec<&str> = s.split(sign).collect();
        let last = groups.len() - 1;
        // 1,250,000 and also 12,50,000, as people write in South Asia.
        let right = groups.iter().enumerate().all(|(i, g)| if i == last { g.len() == 3 } else { (1..=3).contains(&g.len()) && (i == 0 || g.len() >= 2) });
        if right { Ok(groups.concat()) } else { Err("no_number") }
    };
    let (comma, point) = (clean.rfind(','), clean.rfind('.'));
    let (first, sign) = match (comma, point) {
        (None, None) => return minor(&clean, "", decimals),
        (Some(c), Some(p)) => {
            let (last, sign, other) = if c > p { (c, ',', '.') } else { (p, '.', ',') };
            if count(sign) > 1 {
                return Err("no_number");
            }
            return minor(&thousands(&clean[..last], other)?, &clean[last + 1..], decimals);
        }
        (Some(c), None) => (c, ','),
        (None, Some(p)) => (p, '.'),
    };
    if count(sign) > 1 {
        return minor(&thousands(&clean, sign)?, "", decimals);
    }
    let (whole, part) = (&clean[..first], &clean[first + 1..]);
    if part.len() == 3 && whole.len() <= 3 && whole != "0" {
        return match sign {
            ',' if decimals < 3 => minor(&format!("{whole}{part}"), "", decimals),
            '.' if decimals == 3 => minor(whole, part, decimals),
            _ => Err("unclear"),
        };
    }
    minor(whole, part, decimals)
}

/// The month in "05/2028", "31-05-28", "2028-05-31" or "May 2028". The day comes before the month, as on most boxes.
fn expiry(text: &str) -> Option<String> {
    const MONTHS: [(&str, u8); 23] = [
        ("jan", 1),
        ("feb", 2),
        ("fev", 2),
        ("mar", 3),
        ("mac", 3),
        ("apr", 4),
        ("avr", 4),
        ("may", 5),
        ("mai", 5),
        ("mei", 5),
        ("jun", 6),
        ("juin", 6),
        ("jul", 7),
        ("juil", 7),
        ("aug", 8),
        ("aou", 8),
        ("ago", 8),
        ("sep", 9),
        ("oct", 10),
        ("okt", 10),
        ("nov", 11),
        ("dec", 12),
        ("des", 12),
    ];
    if let Some(day) = text.get(..10).and_then(|d| d.parse::<Date>().ok()) {
        return time::parse_month(&day.strftime("%Y-%m").to_string()).ok();
    }
    let month = |s: &str| {
        let name = plain(s);
        s.parse::<u8>().ok().or_else(|| MONTHS.iter().find(|(m, _)| name.starts_with(m)).map(|m| m.1))
    };
    let year = |s: &str| match s.len() {
        2 => Some(format!("20{s}")),
        4 => Some(s.to_string()),
        _ => None,
    };
    let parts: Vec<&str> = text.split(['/', '-', '.', ' ']).filter(|p| !p.is_empty()).collect();
    let (y, m) = match parts[..] {
        [y, m] | [y, m, _] if y.len() == 4 && y.parse::<u16>().is_ok() => (y.to_string(), month(m)?),
        [m, y] => (year(y)?, month(m)?),
        [d, m, y] if d.parse::<u8>().is_ok_and(|d| (1..=31).contains(&d)) => (year(y)?, month(m)?),
        _ => return None,
    };
    time::parse_month(&format!("{y}-{m:02}")).ok()
}

struct Opening {
    qty: i64,
    /// The pack it was counted in. Empty: the base unit.
    pack: String,
    code: String,
    expires: String,
    cost: i64,
}

/// One row, understood as far as possible.
struct Line {
    row: usize,
    problems: Vec<(&'static str, String)>,
    input: ProductInput,
    /// "warn", "block", or empty when the file does not say it.
    zero: String,
    low: Option<i64>,
    sizes: Vec<(String, i64)>,
    stock: Option<Opening>,
    /// A batch or a cost without a quantity.
    left_out: bool,
    /// The price of one is there, but cannot be read. That was said already.
    price_said: bool,
    odd_form: String,
}

impl Line {
    fn name(&self) -> String {
        format!("{} {}", self.input.name, self.input.strength).trim().to_string()
    }
}

/// Reads the cells of one row, and collects everything that is wrong with it.
struct Taker<'a> {
    sheet: &'a Sheet,
    row: &'a Row,
    decimals: u8,
    currency: &'a str,
    problems: Vec<(&'static str, String)>,
}

impl Taker<'_> {
    fn cell(&self, field: &str) -> &Cell {
        self.sheet.columns.get(field).and_then(|c| self.row.cells.get(*c)).unwrap_or(&Cell::Empty)
    }

    fn wrong<T>(&mut self, code: &'static str, about: impl Into<String>) -> Option<T> {
        self.problems.push((code, about.into()));
        None
    }

    fn text(&mut self, field: &str, most: usize) -> String {
        let text = self.cell(field).show();
        match self.cell(field) {
            Cell::Broken(_) => self.wrong("broken_cell", text).unwrap_or_default(),
            Cell::Date(_) => self.wrong("became_date", text).unwrap_or_default(),
            _ if field == "strength" && was_date(&text) => self.wrong("became_date", text).unwrap_or_default(),
            _ if text.chars().count() > most => self.wrong("too_long", text.chars().take(40).collect::<String>()).unwrap_or_default(),
            _ => text,
        }
    }

    fn amount(&mut self, field: &str, decimals: u8) -> Option<i64> {
        let text = self.cell(field).show();
        let found = match self.cell(field) {
            Cell::Empty => return None,
            Cell::Broken(_) => return self.wrong("broken_cell", text),
            Cell::Date(_) => return self.wrong("became_date", text),
            Cell::Number(n) if n.starts_with('-') => Err("no_number"),
            Cell::Number(n) => {
                let (whole, part) = n.split_once('.').unwrap_or((n, ""));
                minor(whole, part, decimals)
            }
            Cell::Text(t) => {
                let (upper, code) = (t.to_uppercase(), self.currency);
                amount(upper.strip_prefix(code).or_else(|| upper.strip_suffix(code)).unwrap_or(&upper), decimals)
            }
        };
        match found {
            Ok(n) if n <= MOST_MONEY => Some(n),
            Ok(_) => self.wrong("too_much", text),
            Err(code) => self.wrong(code, text),
        }
    }

    fn money(&mut self, field: &str) -> Option<i64> {
        self.amount(field, self.decimals)
    }

    fn count(&mut self, field: &str, most: i64) -> Option<i64> {
        let before = self.problems.len();
        let n = self.amount(field, 0);
        if let Some(p) = self.problems.get_mut(before)
            && ["decimals", "no_number"].contains(&p.0)
        {
            p.0 = "not_whole";
        }
        n.filter(|n| *n <= most).or_else(|| n.and_then(|n| self.wrong("too_much", n.to_string())))
    }

    /// With the pack that a barcode sells, when it stands behind it: "8901234 (Box)".
    fn barcodes(&mut self, base: &str) -> Vec<(String, Option<String>)> {
        let text = self.text("barcode", 300);
        // Excel shows long numbers as 8.90123E+12, and forgets everything after 15 digits.
        let lost = match self.cell("barcode") {
            Cell::Number(n) => n.len() > 15 || n.contains(['.', '-']),
            _ => text.to_uppercase().contains("E+") && text.starts_with(|c: char| c.is_ascii_digit()),
        };
        if lost {
            return self.wrong("barcode_lost", text).unwrap_or_default();
        }
        let mut codes: Vec<(String, Option<String>)> = vec![];
        for part in text.split([';', ',']) {
            let behind = part.trim().strip_suffix(')').and_then(|p| p.rsplit_once('('));
            let known = behind.and_then(|(code, pack)| {
                Some((code, self.pack_named(pack).or_else(|| (pack.trim().to_lowercase() == base.to_lowercase()).then(|| base.into()))?))
            });
            let (code, pack) = known.map_or((part, None), |(code, pack)| (code, Some(pack)));
            let digits = code.chars().all(|c| c.is_ascii_digit() || c == ' ');
            let code = if digits { code.replace(' ', "") } else { code.trim().to_string() };
            if !["", "0", "-", "NONE", "N/A", "NAN", "NULL"].contains(&code.to_uppercase().as_str()) && codes.iter().all(|c| c.0 != code) {
                codes.push((code, pack));
            }
        }
        codes
    }

    fn pack(&mut self, field: &str) -> String {
        let text = self.text(field, 40);
        self.pack_named(&text).unwrap_or(text)
    }

    fn pack_named(&self, text: &str) -> Option<String> {
        let known = self.sheet.means(text, |k| PACKS.iter().any(|p| p.0 == k));
        known.or_else(|| PACKS.iter().find(|p| is_named(text, p.0, p.1)).map(|p| p.0.into()))
    }

    /// One of a few words. None when the cell is empty.
    fn choice(&mut self, field: &str, words: &[(&str, &str)], wrong: &'static str) -> Option<String> {
        let typed = self.text(field, 60);
        let known = self.sheet.means(&typed, |k| words.iter().any(|w| w.0 == k));
        let known = known.or_else(|| words.iter().find(|w| is_named(&typed, w.0, w.1)).map(|w| w.0.to_string()));
        if known.is_none() && !typed.is_empty() { self.wrong(wrong, typed) } else { known }
    }

    fn line(mut self) -> Line {
        let name = self.text("name", 200);
        if name.is_empty() && self.problems.is_empty() {
            self.wrong::<()>("name_needed", "");
        }
        let (strength, brand, shelf) = (self.text("strength", 100), self.text("brand", 100), self.text("shelf", 40));
        let typed = self.text("form", 60);
        let known =
            self.sheet.means(&typed, |k| FORMS.iter().any(|f| f.0 == k)).or_else(|| FORMS.iter().find(|f| is_named(&typed, f.0, f.2)).map(|f| f.0.to_string()));
        let form = known.clone().unwrap_or_else(|| "other".into());
        let odd_form = if known.is_none() { typed } else { String::new() };

        let zero = self.choice("zero", &RULES, "zero_unknown").unwrap_or_default();
        // Without an answer, a new product is exempt.
        let vat = self.choice("vat", &VAT, "vat_unknown").map(|v| v == "vat_yes");

        let mut base = self.pack("pack");
        if base.is_empty() {
            base = FORMS.iter().find(|f| f.0 == form).map_or("Piece", |f| f.1).into();
        }
        let mut sizes = vec![(base.clone(), 1)];
        let mut units = vec![];
        let before = self.problems.len();
        if let Some(price) = self.money("price").filter(|p| *p > 0) {
            units.push(Unit { name: base, size: 1, price });
        }
        let price_said = self.problems.len() > before;
        for (pack, size, price) in [("Strip", "strip_size", "strip_price"), ("Box", "box_size", "box_price")] {
            // Without a price, the shop does not sell it that way.
            let (size, price) = (self.count(size, MOST_IN_PACK), self.money(price).filter(|p| *p > 0));
            if let Some(size) = size {
                if size <= sizes.last().map_or(1, |s| s.1) {
                    self.wrong::<()>("size_wrong", pack);
                }
                sizes.push((pack.into(), size));
            }
            match (size, price) {
                (Some(size), Some(price)) => units.push(Unit { name: pack.into(), size, price }),
                (None, Some(_)) => self.wrong("size_needed", pack).unwrap_or_default(),
                _ => {}
            }
            if pack == "Strip" && price.is_some() && !["tablet", "capsule"].contains(&form.as_str()) {
                self.wrong::<()>("strip_form", "");
            }
        }
        if units.first().is_some_and(|u| u.size > 1) {
            units.clear(); // The price of one is missing. `price_needed` says so.
        }

        let low = self.count("low", MOST_UNITS);
        let codes = self.barcodes(&sizes[0].0);
        let mut scans = BTreeMap::new();
        for (code, pack) in codes.iter().filter_map(|(code, pack)| Some((code, pack.as_ref()?))).filter(|_| !units.is_empty()) {
            match units.iter().find(|u| u.name == *pack) {
                Some(u) => drop(scans.insert(code.clone(), u.size)),
                None => self.wrong(if sizes.iter().any(|s| s.0 == *pack) { "price_needed" } else { "size_needed" }, pack.clone()).unwrap_or_default(),
            }
        }
        let barcodes = codes.into_iter().map(|c| c.0).collect();
        let (code, cost) = (self.text("batch", 60).to_uppercase(), self.money("cost"));
        let expires = match self.cell("expires").clone() {
            Cell::Empty => String::new(),
            Cell::Date(d) => time::parse_month(&d.strftime("%Y-%m").to_string()).ok().or_else(|| self.wrong("bad_expiry", d.to_string())).unwrap_or_default(),
            other => expiry(&other.show()).or_else(|| self.wrong("bad_expiry", other.show())).unwrap_or_default(),
        };
        let (qty, pack) = (self.count("stock", MOST_UNITS), self.pack("stock_pack"));
        let left_out = qty.is_none() && !(code.is_empty() && expires.is_empty());
        Line {
            row: self.row.number,
            problems: self.problems,
            input: ProductInput {
                name,
                strength,
                form,
                brand,
                shelf,
                low: low.unwrap_or(0),
                zero_rule: if zero.is_empty() { "warn".into() } else { zero.clone() },
                units,
                barcodes,
                scans: Some(scans),
                vat,
                ..ProductInput::default()
            },
            zero,
            low,
            sizes,
            stock: qty.filter(|q| *q > 0).map(|qty| Opening { qty, pack, code, expires, cost: cost.unwrap_or(0) }),
            left_out,
            price_said,
            odd_form,
        }
    }
}

struct New {
    input: ProductInput,
    batches: Vec<SheetBatch>,
}

impl Sheet {
    fn new(rows: Vec<Row>, words: Vec<SheetWord>) -> Self {
        let mut known: HashMap<String, Vec<String>> = HashMap::new();
        for w in words {
            known.entry(plain(&w.text)).or_default().push(w.key);
        }
        let mut sheet = Self { rows, head: 0, words: known, columns: HashMap::new(), seen: None };
        // Some files begin with the name of the shop, or a title.
        let known_in = |r: &Row| r.cells.iter().filter(|c| sheet.field(&c.show()).is_some()).count();
        sheet.head = sheet.rows.iter().take(20).position(|r| known_in(r) >= 2).unwrap_or(0);
        sheet
    }

    /// What a text means, among the words that `fits` allows.
    fn means(&self, text: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
        self.words.get(&plain(text))?.iter().find(|k| fits(k)).cloned()
    }

    fn field(&self, heading: &str) -> Option<String> {
        self.means(heading, |k| FIELDS.contains(&k)).or_else(|| HEADINGS.iter().find(|h| is_one_of(h.1, &plain(heading))).map(|h| h.0.into()))
    }

    fn read(&self) -> SheetRead {
        let below = &self.rows[self.head + 1..];
        let wide = self.rows[self.head..].iter().map(|r| r.cells.len()).max().unwrap_or(0);
        let mut columns: Vec<SheetColumn> = vec![];
        for i in 0..wide {
            let heading = self.rows[self.head].cells.get(i).map(Cell::show).unwrap_or_default();
            let examples = below.iter().filter_map(|r| r.cells.get(i).map(Cell::show)).filter(|t| !t.is_empty()).take(3).collect();
            let field = self.field(&heading).filter(|f| columns.iter().all(|c| c.field != *f)).unwrap_or_default();
            columns.push(SheetColumn { heading, examples, field });
        }
        SheetRead { heading_row: self.rows[self.head].number, rows: below.len(), columns }
    }

    /// Decides about every row. Changes nothing.
    fn plan(&self, db: &Connection, today: Date) -> Result<(Vec<New>, SheetCheck)> {
        let shop = settings::shop(db)?;
        let mut there: HashMap<String, bool> = HashMap::new(); // is it still sold?
        let mut found = db.prepare("SELECT name, strength, form, brand, archived FROM product")?;
        for row in found.query_map([], |r| {
            Ok((key(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?, &r.get::<_, String>(2)?, &r.get::<_, String>(3)?), !r.get::<_, bool>(4)?))
        })? {
            let (key, sold) = row?;
            *there.entry(key).or_default() |= sold;
        }
        // Barcodes in the shop, and later those of the file.
        let mut codes: HashMap<String, String> = db
            .prepare("SELECT code, trim(p.name || ' ' || p.strength) FROM product_barcode b JOIN product p ON p.id = b.product_id")?
            .query_map([], |r| Ok((same_code(&r.get::<_, String>(0)?), r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;

        // Several rows can be one product: one row for each batch.
        let (mut groups, mut at): (Vec<Vec<Line>>, HashMap<String, usize>) = (vec![], HashMap::new());
        for row in &self.rows[self.head + 1..] {
            let line = Taker { sheet: self, row, decimals: shop.decimals, currency: &shop.currency, problems: vec![] }.line();
            let p = &line.input;
            let key = if p.name.is_empty() { format!("row {}", line.row) } else { key(&p.name, &p.strength, &p.form, &p.brand) };
            let slot = *at.entry(key).or_insert_with(|| {
                groups.push(vec![]);
                groups.len() - 1
            });
            groups[slot].push(line);
        }

        let mut check = SheetCheck { products: 0, batches: 0, there: 0, problem_rows: 0, problems: vec![], notes: vec![], first: vec![] };
        let (mut new, mut notes) = (vec![], Notes::default());
        for mut group in groups {
            let p = &group[0].input;
            match there.get(&key(&p.name, &p.strength, &p.form, &p.brand)) {
                Some(true) => {
                    check.there += 1;
                    continue;
                }
                Some(false) => group.iter_mut().for_each(|l| l.problems = vec![("retired", String::new())]),
                None => {}
            }
            let batches = merge(&mut group, &mut codes);
            if let Some(bad) = group.iter().find(|l| !l.problems.is_empty()).map(|l| l.row) {
                // All rows of a product come in together. Otherwise a batch would be missing for good.
                for l in &mut group {
                    if l.problems.is_empty() {
                        l.problems.push(("with_row", bad.to_string()));
                    }
                    check.problem_rows += 1;
                    let name = l.name();
                    let more = l.problems.drain(..).map(|(code, about)| SheetProblem { row: l.row, name: name.clone(), code: code.into(), about });
                    check.problems.extend(more);
                }
                continue;
            }
            let first = &group[0];
            let name = first.name();
            if !first.odd_form.is_empty() {
                notes.add("other_form", &format!("{name}: {}", first.odd_form));
            }
            for b in &batches {
                for (is, kind) in [(time::expired(&b.expires, today), "expired"), (b.expires.is_empty(), "no_expiry"), (b.cost == 0, "no_cost")] {
                    if is {
                        notes.add(kind, &name);
                    }
                }
            }
            for _ in group.iter().filter(|l| l.left_out) {
                notes.add("left_out", &name);
            }
            (check.products, check.batches) = (check.products + 1, check.batches + batches.len());
            let Line { row, input, .. } = group.swap_remove(0);
            if check.first.len() < SHOWN {
                check.first.push(SheetProduct {
                    row,
                    name,
                    units: input.units.clone(),
                    barcodes: input.barcodes.clone(),
                    vat: input.vat == Some(true),
                    batches: batches.clone(),
                });
            }
            new.push(New { input, batches });
        }
        check.problems.sort_by_key(|p| p.row);
        check.problems.truncate(PROBLEMS_SHOWN);
        check.notes = notes.0;
        Ok((new, check))
    }
}

/// Checks the rows of one product against each other, and collects its batches.
fn merge(group: &mut [Line], codes: &mut HashMap<String, String>) -> Vec<SheetBatch> {
    let (first, others) = group.split_first_mut().expect("a group has a row");
    if first.input.units.is_empty() && !first.price_said && !first.input.name.is_empty() {
        first.problems.push(("price_needed", first.sizes[0].0.clone()));
    }
    let name = first.name();
    for code in &first.input.barcodes {
        if let Some(other) = codes.get(&same_code(code)) {
            first.problems.push(("barcode_used", other.clone()));
        }
    }
    for code in &first.input.barcodes {
        codes.entry(same_code(code)).or_insert_with(|| name.clone());
    }
    for l in others.iter_mut() {
        let (a, b) = (&first.input, &l.input);
        let same = (b.shelf.is_empty() || b.shelf == a.shelf)
            && l.low.is_none_or(|low| Some(low) == first.low)
            && (l.zero.is_empty() || l.zero == first.zero)
            && (b.vat.is_none() || b.vat == a.vat)
            && (b.barcodes.is_empty() || (b.barcodes == a.barcodes && (b.units.is_empty() || b.scans == a.scans)))
            && (b.units.is_empty() || b.units.iter().map(|u| (u.size, u.price)).eq(a.units.iter().map(|u| (u.size, u.price))));
        if !same {
            l.problems.push(("differs", first.row.to_string()));
        } else if l.stock.is_none() {
            l.problems.push(("repeated", first.row.to_string()));
        }
    }
    let sizes = first.sizes.clone();
    let mut batches: Vec<(usize, SheetBatch)> = vec![];
    for l in std::iter::once(first).chain(others) {
        let Some(s) = &l.stock else { continue };
        let size = if s.pack.is_empty() { Some(1) } else { l.sizes.iter().chain(&sizes).find(|(n, _)| n.to_lowercase() == s.pack.to_lowercase()).map(|n| n.1) };
        let Some(size) = size else {
            l.problems.push(("stock_pack", s.pack.clone()));
            continue;
        };
        let qty = s.qty * size;
        if qty > MOST_UNITS {
            l.problems.push(("too_much", s.qty.to_string()));
        }
        if let Some((row, _)) = batches.iter().find(|(_, b)| b.code == s.code && b.expires == s.expires) {
            l.problems.push(("same_batch", row.to_string()));
        }
        let cost_size = if s.cost > 0 { size } else { 1 };
        batches.push((l.row, SheetBatch { code: s.code.clone(), expires: s.expires.clone(), qty, cost: s.cost, cost_size }));
    }
    batches.into_iter().map(|b| b.1).collect()
}

impl SheetCheck {
    fn numbers(&self) -> [usize; 4] {
        [self.products, self.batches, self.there, self.problem_rows]
    }
}

impl App {
    /// Reads a file in base64 and says which column is what. Changes nothing in the shop.
    pub fn sheet_read(&mut self, file: &str, words: Vec<SheetWord>) -> Result<SheetRead> {
        self.require_owner()?;
        self.sheet = None;
        if file.len() / 4 * 3 > sheet::LARGEST_FILE + 3 {
            return Err(Error::new("sheet_too_large"));
        }
        let bytes = base64::prelude::BASE64_STANDARD.decode(file).map_err(|_| Error::new("sheet_broken"))?;
        let sheet = Sheet::new(sheet::read(&bytes)?, words);
        let read = sheet.read();
        if read.rows == 0 {
            return Err(Error::new("sheet_empty"));
        }
        self.sheet = Some(sheet);
        Ok(read)
    }

    /// `columns`: what each column holds, in the order of `sheet_read`, or "". Shows what would come in, and changes nothing.
    pub fn sheet_check(&mut self, columns: Vec<String>) -> Result<SheetCheck> {
        self.require_owner()?;
        let today = self.today()?;
        let sheet = self.sheet.as_mut().ok_or_else(|| Error::new("sheet_gone"))?;
        let mut chosen = HashMap::new();
        for (i, field) in columns.into_iter().enumerate().filter(|(_, f)| !f.is_empty()) {
            if !FIELDS.contains(&field.as_str()) || chosen.insert(field, i).is_some() {
                return Err(Error::new("sheet_twice"));
            }
        }
        if ["name", "price"].iter().any(|f| !chosen.contains_key(*f)) {
            return Err(Error::new("sheet_columns"));
        }
        sheet.columns = chosen;
        let (_, check) = sheet.plan(&self.db, today)?;
        sheet.seen = Some(check.numbers());
        Ok(check)
    }

    /// Saves what `sheet_check` showed. Everything comes in, or nothing does.
    pub fn sheet_import(&mut self) -> Result<SheetCheck> {
        self.require_owner()?;
        let (now, today) = (self.now(), self.today()?);
        let sheet = self.sheet.as_ref().ok_or_else(|| Error::new("sheet_gone"))?;
        let (new, check) = sheet.plan(&self.db, today)?;
        // Somebody may have added a product since then.
        if sheet.seen != Some(check.numbers()) || new.is_empty() {
            return Err(Error::new("sheet_changed"));
        }
        // A wrong file can bring in thousands of products. Restoring this copy takes them out again.
        if self.backup_folder.is_some() {
            self.backup_now()?;
        }
        let tx = self.db.transaction()?;
        for p in &new {
            let id = Self::write_product(&tx, &p.input, now, false)?;
            for b in &p.batches {
                let batch = stock::batch_id(&tx, &id, &b.code, &b.expires, (b.cost, b.cost_size))?;
                stock::record(&tx, now, Move { product: &id, batch: &batch, qty: b.qty, kind: "count", reference: "import", note: "Opening stock" })?;
            }
        }
        audit(&tx, now, "products_imported", &format!("{} products, {} batches", check.products, check.batches))?;
        tx.commit()?;
        self.search_index.take();
        self.sheet = None;
        Ok(check)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_as_people_write_them() {
        for (text, decimals, want) in [
            ("1500", 0, Ok(1500)),
            ("1,500", 0, Ok(1500)),
            ("1 500", 0, Ok(1500)),
            ("1,250,000", 0, Ok(1_250_000)),
            ("12,50,000", 0, Ok(1_250_000)),
            ("1.250.000", 0, Ok(1_250_000)),
            ("1500.00", 0, Ok(1500)),
            ("1500.50", 0, Err("decimals")),
            ("12.5", 2, Ok(1250)),
            ("12,5", 2, Ok(1250)),
            ("0.125", 2, Err("decimals")),
            ("1,250.50", 2, Ok(125_050)),
            ("1.250,50", 2, Ok(125_050)),
            ("1 250,5", 2, Ok(125_050)),
            ("1.500", 0, Err("unclear")),
            ("1.500", 2, Err("unclear")),
            ("1.500", 3, Ok(1500)),
            ("1,500", 3, Err("unclear")),
            ("0.500", 3, Ok(500)),
            ("0,500", 3, Ok(500)),
            ("1,500", 2, Ok(150_000)),
            ("١٬٥٠٠", 0, Ok(1500)),
            ("٢٫٥", 2, Ok(250)),
            ("1,25,0", 0, Err("no_number")),
            ("1.2.3", 0, Err("no_number")),
            ("-5", 0, Err("no_number")),
            ("+5", 0, Err("no_number")),
            ("1e3", 0, Err("no_number")),
            ("=5", 0, Err("no_number")),
            ("abc", 0, Err("no_number")),
            (".5", 2, Err("no_number")),
            ("9999999999999", 0, Err("too_much")),
        ] {
            assert_eq!(amount(text, decimals), want, "{text} with {decimals} decimals");
        }
    }

    #[test]
    fn expiry_dates_as_people_write_them() {
        for text in [
            "05/2028",
            "5/2028",
            "05/28",
            "2028-05",
            "2028-05-31",
            "2028-05-31 00:00:00",
            "31/05/2028",
            "31.5.28",
            "May 2028",
            "31-May-28",
            "mai 2028",
            "Mei-28",
        ] {
            assert_eq!(expiry(text).as_deref(), Some("2028-05"), "{text}");
        }
        assert_eq!(expiry("juin 2028").as_deref(), Some("2028-06"));
        assert_eq!(expiry("Décembre 2028").as_deref(), Some("2028-12"));
        for text in ["", "soon", "13/2028", "05/31/2028", "2028", "46905", "00/2028", "05/1999", "05/2128", "1/2/3/2028", "ébé 2028", "日本語日本語日本語"]
        {
            assert_eq!(expiry(text), None, "{text}");
        }
    }
}
