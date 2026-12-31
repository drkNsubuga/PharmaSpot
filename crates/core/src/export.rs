//! Takes products, stock and sales out to a spreadsheet. The data belongs to the shop, so this is always allowed.
use crate::{
    App, Error, Result, audit,
    catalog::{self, Unit},
    sale, settings,
    sheet::{Book, Kind, Out, Page},
    stock, time,
};
use base64::Engine;
use jiff::{ToSpan, civil::Date};
use rusqlite::Connection;
use serde::{Deserialize, Serialize, Serializer};
use std::collections::HashMap;
use ts_rs::TS;

/// About four busy months. More would keep the shop waiting.
const MOST_LINES: i64 = 100_000;

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct ExportInput {
    /// "template", "products", "stock" or "sales".
    pub what: String,
    /// For sales: "month", "last_month" or "days".
    pub period: String,
    /// "2026-12-01", the first and the last day of "days".
    pub from: String,
    pub to: String,
    /// The words of the person's language, by key: headings, packs, forms and ways to pay.
    pub words: HashMap<String, String>,
    /// The language begins on the right.
    pub mirrored: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SheetFile {
    pub name: String,
    pub rows: usize,
    #[ts(type = "string")]
    pub content: Content,
}

/// The file itself. The screens get it in base64.
#[derive(Debug)]
pub struct Content(pub Vec<u8>);

impl Serialize for Content {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&base64::prelude::BASE64_STANDARD.encode(&self.0))
    }
}

impl ExportInput {
    /// Packs and forms that people typed have no other word.
    fn word(&self, key: &str) -> String {
        self.words.get(key).cloned().unwrap_or_else(|| key.into())
    }

    fn page(&self, title: &str, columns: &[(&str, Kind)]) -> Page {
        Page { title: self.word(title), columns: columns.iter().map(|(c, kind)| (self.word(c), *kind)).collect() }
    }

    /// A form of "other" says nothing.
    fn form(&self, form: &str) -> Out {
        if form == "other" { Out::Empty } else { self.word(form).into() }
    }

    fn days(&self, today: Date) -> Result<(Date, Date)> {
        let wrong = || Error::new("sheet_dates");
        let day = |text: &str| text.parse::<Date>().map_err(|_| wrong());
        let (from, to) = match self.period.as_str() {
            "month" => (today.first_of_month(), today),
            "last_month" => {
                let last = today.first_of_month() - 1.day();
                (last.first_of_month(), last)
            }
            _ => (day(&self.from)?, day(&self.to)?),
        };
        if from > to || !(2000..2100).contains(&from.year()) || !(2000..2100).contains(&to.year()) { Err(wrong()) } else { Ok((from, to)) }
    }
}

fn month_end(expires: &str) -> Out {
    format!("{expires}-01").parse::<Date>().map_or(Out::Empty, |d| Out::Month(d.last_of_month()))
}

/// The columns of a product. The import recognises every one of them.
const PRODUCT: [(&str, Kind); 15] = [
    ("name", Kind::Text),
    ("strength", Kind::Text),
    ("form", Kind::Text),
    ("brand", Kind::Text),
    ("shelf", Kind::Text),
    ("low", Kind::Count),
    ("barcode", Kind::Text),
    ("pack", Kind::Text),
    ("price", Kind::Money),
    ("strip_size", Kind::Count),
    ("strip_price", Kind::Money),
    ("box_size", Kind::Count),
    ("box_price", Kind::Money),
    ("zero", Kind::Text),
    ("vat", Kind::Text),
];

fn template(e: &ExportInput, decimals: u8, with_vat: bool) -> Result<(Book, usize)> {
    // A date as text, because Excel makes 28 May of this year out of 05/28.
    let stock = [("stock", Kind::Count), ("stock_pack", Kind::Text), ("batch", Kind::Text), ("expires", Kind::Text), ("cost", Kind::Money)];
    // Most shops are not registered for VAT, so only the others see that column.
    let vat = with_vat.then_some(("vat", Kind::Text));
    let columns: Vec<(&str, Kind)> = PRODUCT[..13].iter().copied().chain(stock).chain(vat).collect();
    // On a page of its own, so nobody brings the examples into the shop.
    let pages = [e.page("file_products", &columns), e.page("example", &columns)];
    let mut book = Book::new(&pages, decimals)?;
    book.page(1, &pages[0], e.mirrored)?;
    book.end_page()?;
    book.page(2, &pages[1], e.mirrored)?;
    let one = 10_i64.pow(decimals.into());
    let text = |t: &str| Out::Text(t.into());
    let word = |t: &str| Out::Text(e.word(t));
    #[rustfmt::skip]
    let rows = [
        [text("Paracetamol"), text("500 mg"), word("tablet"), text("Panadol"), text("A2"), Out::Count(100), text("0012345678905"),
         word("Tablet"), Out::Money(100 * one), Out::Count(10), Out::Money(900 * one), Out::Count(100), Out::Money(8000 * one),
         Out::Count(34), word("Strip"), text("P63"), text("05/2028"), Out::Money(650 * one)],
        // The second batch of the same medicine.
        [text("Paracetamol"), text("500 mg"), word("tablet"), text("Panadol"), Out::Empty, Out::Empty, Out::Empty,
         Out::Empty, Out::Empty, Out::Empty, Out::Empty, Out::Empty, Out::Empty,
         Out::Count(12), word("Strip"), text("P71"), text("09/2028"), Out::Money(700 * one)],
        [text("Hydrocortisone"), text("1%"), word("cream"), Out::Empty, text("D4"), Out::Count(3), text("0012345678912"),
         word("Tube"), Out::Money(6000 * one), Out::Empty, Out::Empty, Out::Empty, Out::Empty,
         Out::Count(11), Out::Empty, text("H31"), text("11/2027"), Out::Money(4200 * one)],
    ];
    for row in &rows {
        book.row(row)?;
    }
    book.end_page()?;
    Ok((book, 0))
}

fn products(e: &ExportInput, db: &Connection, decimals: u8, today: Date) -> Result<(Book, usize)> {
    let page = [e.page("file_products", &PRODUCT)];
    let mut book = Book::new(&page, decimals)?;
    book.page(1, &page[0], e.mirrored)?;
    let ids = sold(db)?;
    for id in &ids {
        let p = catalog::find(db, id, today)?;
        let pack = |name: &str| p.units.iter().skip(1).find(|u| u.name == name);
        let size = |u: Option<&Unit>| u.map_or(Out::Empty, |u| Out::Count(u.size));
        let price = |u: Option<&Unit>| u.map_or(Out::Empty, |u| Out::Money(u.price));
        // A barcode that sells another pack than the usual one says so, or a box would be sold as a strip in the next shop.
        let scanned = |code: &String| p.scans.get(code).and_then(|size| p.units.iter().find(|u| u.size == *size));
        let barcodes: Vec<String> = p.barcodes.iter().map(|c| scanned(c).map_or(c.clone(), |u| format!("{c} ({})", e.word(&u.name)))).collect();
        book.row(&[
            p.name.clone().into(),
            p.strength.clone().into(),
            e.form(&p.form),
            p.brand.clone().into(),
            p.shelf.clone().into(),
            Out::Count(p.low),
            barcodes.join("; ").into(),
            e.word(&p.units[0].name).into(),
            Out::Money(p.units[0].price),
            size(pack("Strip")),
            price(pack("Strip")),
            size(pack("Box")),
            price(pack("Box")),
            e.word(&p.zero_rule).into(),
            e.word(if p.vat { "vat_yes" } else { "vat_no" }).into(),
        ])?;
    }
    book.end_page()?;
    Ok((book, ids.len()))
}

fn sold(db: &Connection) -> Result<Vec<String>> {
    Ok(db
        .prepare("SELECT id FROM product WHERE archived = 0 ORDER BY lower(name), strength, id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn stock_now(e: &ExportInput, db: &Connection, decimals: u8, today: Date) -> Result<(Book, usize)> {
    let page = [e.page(
        "file_stock",
        &[
            ("name", Kind::Text),
            ("strength", Kind::Text),
            ("form", Kind::Text),
            ("brand", Kind::Text),
            ("shelf", Kind::Text),
            ("batch", Kind::Text),
            ("expires", Kind::Month),
            ("stock", Kind::Count),
            ("stock_pack", Kind::Text),
            ("batch_cost", Kind::Money),
            ("batch_cost_size", Kind::Count),
            ("state", Kind::Text),
        ],
    )];
    let mut book = Book::new(&page, decimals)?;
    book.page(1, &page[0], e.mirrored)?;
    let mut rows = 0;
    for id in sold(db)? {
        let batches = stock::batches(db, &id, today)?;
        if batches.is_empty() {
            continue;
        }
        let p = catalog::find(db, &id, today)?;
        for b in batches {
            let state = if b.recalled {
                "recalled"
            } else if b.expired {
                "expired"
            } else {
                "good"
            };
            let known = b.cost.0 > 0;
            book.row(&[
                p.name.clone().into(),
                p.strength.clone().into(),
                e.form(&p.form),
                p.brand.clone().into(),
                p.shelf.clone().into(),
                b.code.into(),
                month_end(&b.expires),
                Out::Count(b.qty),
                e.word(&p.units[0].name).into(),
                if known { Out::Money(b.cost.0) } else { Out::Empty },
                if known { Out::Count(b.cost.1) } else { Out::Empty },
                e.word(state).into(),
            ])?;
            rows += 1;
        }
    }
    book.end_page()?;
    Ok((book, rows))
}

/// One row for each line of a receipt, and one with amounts below zero for each line that came back.
fn sales(e: &ExportInput, db: &Connection, shop: &settings::Shop, (from, to): (Date, Date)) -> Result<(Book, usize)> {
    let span = (time::day_bounds(from, &shop.time_zone)?.0, time::day_bounds(to, &shop.time_zone)?.1);
    let lines: i64 = db.query_row(
        "SELECT (SELECT count(*) FROM sale s CROSS JOIN sale_line l ON l.sale_id = s.id WHERE s.at >= ?1 AND s.at < ?2)
              + (SELECT count(*) FROM refund r CROSS JOIN refund_line l ON l.refund_id = r.id WHERE r.at >= ?1 AND r.at < ?2)",
        span,
        |r| r.get(0),
    )?;
    if lines > MOST_LINES {
        return Err(Error::new("sheet_period"));
    }
    let page = [e.page(
        "file_sales",
        &[
            ("day", Kind::Day),
            ("time", Kind::Text),
            ("receipt", Kind::Text),
            ("what", Kind::Text),
            ("product", Kind::Text),
            ("sold_pack", Kind::Text),
            ("pack_size", Kind::Count),
            ("qty", Kind::Count),
            ("pack_price", Kind::Money),
            ("paid", Kind::Money),
            ("vat_rate", Kind::Percent),
            ("line_vat", Kind::Money),
            ("line_cost", Kind::Money),
            ("method", Kind::Text),
            ("reference", Kind::Text),
            ("reason", Kind::Text),
        ],
    )];
    let mut book = Book::new(&page, shop.decimals)?;
    book.page(1, &page[0], e.mirrored)?;
    let mut found = db.prepare(
        "SELECT s.at AS at, s.number AS number, s.old_number, 0 AS back, l.pos AS pos, l.name, l.unit, l.unit_size, l.qty, l.price, l.net, l.cost,
                (SELECT group_concat(method, '+') FROM (SELECT method FROM payment WHERE sale_id = s.id ORDER BY rowid)),
                (SELECT coalesce(max(reference), '') FROM payment WHERE sale_id = s.id), '', l.vat_rate, l.vat
         FROM sale s CROSS JOIN sale_line l ON l.sale_id = s.id WHERE s.at >= ?1 AND s.at < ?2
         UNION ALL
         SELECT r.at, s.number, s.old_number, 1, l.pos, l.name, l.unit, l.unit_size, -b.qty, l.price, -b.amount, -b.cost,
                r.method || coalesce('+' || (SELECT method FROM refund WHERE id = r.id || '+'), ''), '', r.reason, l.vat_rate, -b.vat
         FROM refund r CROSS JOIN refund_line b ON b.refund_id = r.id JOIN sale_line l ON l.id = b.sale_line_id JOIN sale s ON s.id = l.sale_id WHERE r.at >= ?1 AND r.at < ?2
         ORDER BY at, number, back, pos",
    )?;
    let mut rows = found.query(span)?;
    while let Some(r) = rows.next()? {
        let (at, number, old, back): (i64, i64, String, bool) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        let (cost, reason, rate): (i64, String, i64) = (r.get(11)?, r.get(14)?, r.get(15)?);
        let clock = time::stamp(at, &shop.time_zone)?; // "2026-12-30 0905 07"
        book.row(&[
            Out::Day(time::day_of(at, &shop.time_zone)?),
            format!("{}:{}", &clock[11..13], &clock[13..15]).into(),
            if old.is_empty() { sale::number_text(number) } else { old }.into(),
            e.word(if back { "refund" } else { "sale" }).into(),
            r.get::<_, String>(5)?.into(),
            e.word(&r.get::<_, String>(6)?).into(),
            Out::Count(r.get(7)?),
            Out::Count(r.get(8)?),
            Out::Money(r.get(9)?),
            Out::Money(r.get(10)?),
            if rate == 0 { Out::Empty } else { Out::Percent(rate) },
            Out::Money(r.get(16)?),
            if cost == 0 && !back { Out::Empty } else { Out::Money(cost) },
            // One, or two when the money came or went back in two ways. See `refund::SECOND`.
            r.get::<_, String>(12)?.split('+').map(|m| e.word(m)).collect::<Vec<_>>().join(" + ").into(),
            r.get::<_, String>(13)?.into(),
            if reason.is_empty() { Out::Empty } else { e.word(&format!("reason_{reason}")).into() },
        ])?;
    }
    book.end_page()?;
    Ok((book, usize::try_from(lines).unwrap_or(0)))
}

impl App {
    /// Makes a file. Whoever calls this saves it where the person wants it.
    pub fn sheet_export(&mut self, e: ExportInput) -> Result<SheetFile> {
        self.require_owner()?;
        let (shop, today) = (settings::shop(&self.db)?, self.today()?);
        let mut when = today.to_string();
        let ((book, rows), title) = match e.what.as_str() {
            "template" => {
                when = String::new();
                (template(&e, shop.decimals, shop.vat_rate > 0)?, "file_template")
            }
            "products" => (products(&e, &self.db, shop.decimals, today)?, "file_products"),
            "stock" => (stock_now(&e, &self.db, shop.decimals, today)?, "file_stock"),
            "sales" => {
                let days = e.days(today)?;
                when = format!("{} {}", days.0, days.1);
                (sales(&e, &self.db, &shop, days)?, "file_sales")
            }
            _ => return Err(Error::about("bad_request", &e.what)),
        };
        if e.what != "template" {
            audit(&self.db, self.now(), "exported", &format!("{} {when}", e.what))?;
        }
        // Only signs that every system allows in the name of a file.
        let name: String = format!("PharmaSpot {} {when}", e.word(title)).chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).take(100).collect();
        Ok(SheetFile { name: format!("{}.xlsx", name.split_whitespace().collect::<Vec<_>>().join(" ")), rows, content: Content(book.finish()?) })
    }
}
