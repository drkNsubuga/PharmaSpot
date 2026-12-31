//! Spreadsheet files: reads .xlsx and .csv into cells, and writes .xlsx. What the cells mean is not known here.
use crate::{Error, Result};
use calamine::{DataRef, Reader, SheetType, Xlsx};
use jiff::civil::{Date, date};
use std::{
    io::{Cursor, Read, Write, copy, sink},
    panic::{AssertUnwindSafe, catch_unwind},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// A bad file must not stop the till. 10,000 products with every column filled in are about 1 MB.
pub const LARGEST_FILE: usize = 10 << 20;
const LARGEST_INSIDE: u64 = 100 << 20;
pub const MOST_ROWS: usize = 10_000;
const MOST_COLUMNS: usize = 60;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Cell {
    #[default]
    Empty,
    Text(String),
    /// Plain digits, such as "1250.5" or "-3".
    Number(String),
    Date(Date),
    /// "#REF!" and the like.
    Broken(String),
}

impl Cell {
    pub fn show(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Text(t) | Self::Number(t) | Self::Broken(t) => t.clone(),
            Self::Date(d) => d.to_string(),
        }
    }
}

/// A row that has something in it, with its number as the spreadsheet program shows it.
pub struct Row {
    pub number: usize,
    pub cells: Vec<Cell>,
}

/// One line, without signs that nobody can see: control characters, and marks for the writing direction.
fn clean(text: &str) -> Cell {
    let seen: String = text
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let text = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.as_str() {
        "" => Cell::Empty,
        "#N/A" | "#DIV/0!" | "#REF!" | "#VALUE!" | "#NAME?" | "#NUM!" | "#NULL!" => Cell::Broken(text), // from Excel, in a .csv
        _ => Cell::Text(text),
    }
}

/// Excel keeps 1250.1 as 1250.0999999999999. Fifteen digits are what it shows, and what somebody typed.
fn number(n: f64) -> String {
    let text = format!("{n:.14e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let sign = if digits.starts_with('-') { "-" } else { "" };
    let digits: String = digits.chars().filter(char::is_ascii_digit).collect();
    let point = power.parse::<i32>().unwrap_or(0) + 1;
    let (whole, part) = match usize::try_from(point) {
        Ok(at) if at >= digits.len() => (format!("{digits:0<at$}"), String::new()),
        Ok(at) if at > 0 => (digits[..at].to_string(), digits[at..].to_string()),
        _ => ("0".into(), format!("{}{digits}", "0".repeat(point.unsigned_abs() as usize))),
    };
    let part = part.trim_end_matches('0');
    match (whole.trim_start_matches('0'), part) {
        ("", "") => "0".into(),
        (whole, part) => format!("{sign}{}{}{part}", if whole.is_empty() { "0" } else { whole }, if part.is_empty() { "" } else { "." }),
    }
}

/// A number as people see it: 1% is kept as 0.01, and 00123 as 123 with a rule for the zeros.
fn seen(n: f64, format: &str) -> Cell {
    if format.contains('%') {
        return Cell::Text(format!("{}%", number(n * 100.0)));
    }
    let plain = number(n);
    let zeros = format.len();
    if zeros > 1 && format.bytes().all(|b| b == b'0') && plain.bytes().all(|b| b.is_ascii_digit()) {
        return Cell::Text(format!("{plain:0>zeros$}"));
    }
    Cell::Number(plain)
}

fn broken() -> Error {
    Error::new("sheet_broken")
}

/// A small file can unpack to more than the memory of the computer. The sizes written in the file may be a lie.
fn unpacks(bytes: &[u8]) -> Result<()> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| broken())?;
    let mut left = LARGEST_INSIDE;
    for i in 0..zip.len() {
        let mut part = zip.by_index(i).map_err(|_| broken())?.take(left + 1);
        let size = copy(&mut part, &mut sink()).map_err(|_| broken())?;
        left = left.checked_sub(size).ok_or_else(|| Error::new("sheet_too_large"))?;
    }
    Ok(())
}

/// The first page that has something in it.
fn xlsx(bytes: &[u8]) -> Result<Vec<Row>> {
    unpacks(bytes)?;
    let mut book: Xlsx<_> = Xlsx::new(Cursor::new(bytes)).map_err(|_| broken())?;
    let pages: Vec<String> = book.sheets_metadata().iter().filter(|s| s.typ == SheetType::WorkSheet).map(|s| s.name.clone()).collect();
    for page in pages {
        let mut cells = book.worksheet_cells_reader(&page).map_err(|_| broken())?;
        let formats: Vec<String> = cells.styles().iter().map(|s| s.number_format.as_ref().map(|f| f.format_code.clone()).unwrap_or_default()).collect();
        let mut rows: Vec<Row> = vec![];
        while let Some((cell, style)) = cells.next_cell_with_style_id().map_err(|_| broken())? {
            let (at, column) = cell.get_position();
            let format = formats.get(style).map_or("", String::as_str);
            let value = match cell.get_value() {
                DataRef::Empty => continue,
                DataRef::Int(n) => seen(*n as f64, format),
                DataRef::Float(n) => seen(*n, format),
                DataRef::String(t) => clean(t),
                DataRef::SharedString(t) => clean(t),
                DataRef::Bool(b) => Cell::Text(b.to_string()),
                DataRef::DateTime(d) => {
                    let (y, m, d, ..) = d.to_ymd_hms_milli();
                    Date::new(y as i16, m as i8, d as i8).map_or(Cell::Broken(format!("{y}-{m}-{d}")), Cell::Date)
                }
                DataRef::DateTimeIso(t) => t.get(..10).and_then(|d| d.parse().ok()).map_or_else(|| clean(t), Cell::Date),
                DataRef::DurationIso(t) => clean(t),
                DataRef::Error(e) => Cell::Broken(e.to_string()),
            };
            let (number, column) = (at as usize + 1, column as usize);
            if value == Cell::Empty || column >= MOST_COLUMNS {
                continue;
            }
            if rows.last().is_none_or(|r| r.number != number) {
                if rows.len() > MOST_ROWS {
                    return Err(Error::about("sheet_too_many", MOST_ROWS));
                }
                rows.push(Row { number, cells: vec![] });
            }
            if let Some(row) = rows.last_mut() {
                if row.cells.len() <= column {
                    row.cells.resize(column + 1, Cell::Empty);
                }
                row.cells[column] = value;
            }
        }
        if !rows.is_empty() {
            return Ok(rows);
        }
    }
    Ok(vec![])
}

fn csv(bytes: &[u8]) -> Result<Vec<Row>> {
    // An older code page would turn letters into other letters, so it is refused.
    let text = std::str::from_utf8(bytes).map_err(|_| Error::new("sheet_letters"))?.trim_start_matches('\u{feff}');
    if text.contains('\0') {
        return Err(broken());
    }
    // Excel understands a first line such as "sep=;" and does not count it.
    let first = text.lines().next().unwrap_or("");
    let said = first.to_ascii_lowercase().strip_prefix("sep=").and_then(|s| s.chars().next());
    let text = if said.is_some() { text.split_once('\n').map_or("", |(_, rest)| rest) } else { text };
    let mut quoted = false;
    let outside: String = first
        .chars()
        .filter(|c| {
            quoted ^= *c == '"';
            !quoted
        })
        .collect();
    let often = |c: char| outside.matches(c).count();
    let between = said.unwrap_or_else(|| [',', ';', '\t'].into_iter().rev().max_by_key(|c| often(*c)).unwrap_or(','));

    let (mut rows, mut cells, mut cell) = (vec![], vec![], String::new());
    let (mut number, mut opened) = (1, 0); // `opened`: the row where a quotation mark was opened, or 0
    let mut end_row = |cells: &mut Vec<Cell>| {
        cells.truncate(MOST_COLUMNS);
        let row = Row { number, cells: std::mem::take(cells) };
        number += 1;
        if row.cells.iter().any(|c| *c != Cell::Empty) {
            if rows.len() > MOST_ROWS {
                return Err(Error::about("sheet_too_many", MOST_ROWS));
            }
            rows.push(row);
        }
        Ok(number)
    };
    let (mut now, mut after) = (1, false); // `after`: the quoted text has ended
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '"' if opened > 0 && letters.peek() == Some(&'"') => {
                letters.next();
                cell.push('"');
            }
            '"' if opened > 0 => (opened, after) = (0, true),
            c if opened > 0 => cell.push(c),
            '"' if cell.trim().is_empty() && !after => opened = now,
            '\n' => {
                cells.push(clean(&std::mem::take(&mut cell)));
                now = end_row(&mut cells)?;
                after = false;
            }
            c if c == between => {
                cells.push(clean(&std::mem::take(&mut cell)));
                after = false;
            }
            c => cell.push(c),
        }
    }
    if opened > 0 {
        return Err(Error::about("sheet_quote", opened));
    }
    cells.push(clean(&cell));
    end_row(&mut cells)?;
    Ok(rows)
}

/// The rows that have something in them.
pub fn read(bytes: &[u8]) -> Result<Vec<Row>> {
    if bytes.len() > LARGEST_FILE {
        return Err(Error::new("sheet_too_large"));
    }
    if bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
        return Err(Error::new("sheet_old")); // Excel before 2007, or a password
    }
    let rows = catch_unwind(AssertUnwindSafe(|| if bytes.starts_with(b"PK") { xlsx(bytes) } else { csv(bytes) })).unwrap_or_else(|_| Err(broken()))?;
    if rows.is_empty() { Err(Error::new("sheet_empty")) } else { Ok(rows) }
}

/// What a column holds. The numbers are the styles in `STYLES`.
#[derive(Clone, Copy)]
pub enum Kind {
    Text = 2,
    Money = 3,
    Count = 4,
    Month = 5,
    Day = 6,
    Percent = 7,
}

/// Something to write. A text never becomes a number, a date or a formula.
pub enum Out {
    Empty,
    Text(String),
    /// Minor units.
    Money(i64),
    Count(i64),
    /// The month of this day, as a date that can be sorted.
    Month(Date),
    Day(Date),
    /// Hundredths of a percent: 1650 is 16.5%.
    Percent(i64),
}

impl From<String> for Out {
    fn from(text: String) -> Self {
        if text.is_empty() { Self::Empty } else { Self::Text(text) }
    }
}

pub struct Page {
    pub title: String,
    pub columns: Vec<(String, Kind)>,
}

/// An .xlsx file that is being written, page by page and row by row.
pub struct Book {
    zip: ZipWriter<Cursor<Vec<u8>>>,
    decimals: u8,
    row: usize,
}

const START: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";

fn escape(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control() && !matches!(c, '\u{fffe}' | '\u{ffff}')).collect();
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// 0 → "A", 27 → "AB"
fn letters(mut column: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, char::from(b'A' + (column % 26) as u8));
        match (column / 26).checked_sub(1) {
            Some(next) => column = next,
            None => return name,
        }
    }
}

fn failed(e: impl std::fmt::Display) -> Error {
    Error::about("sheet_not_saved", e)
}

impl Book {
    pub fn new(pages: &[Page], decimals: u8) -> Result<Self> {
        let mut book = Self { zip: ZipWriter::new(Cursor::new(vec![])), decimals, row: 0 };
        let each = |one: &dyn Fn(usize, &Page) -> String| pages.iter().enumerate().map(|(i, p)| one(i + 1, p)).collect::<String>();
        let content = "application/vnd.openxmlformats-officedocument.spreadsheetml";
        book.file(
            "[Content_Types].xml",
            &format!(
                r#"<Types xmlns="{PACKAGE}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{content}.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="{content}.styles+xml"/>{}</Types>"#,
                each(&|n, _| format!(r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="{content}.worksheet+xml"/>"#))
            ),
        )?;
        book.file(
            "_rels/.rels",
            &format!(r#"<Relationships xmlns="{PACKAGE}/relationships"><Relationship Id="rId1" Type="{OFFICE}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#),
        )?;
        book.file(
            "xl/workbook.xml",
            &format!(
                r#"<workbook xmlns="{MAIN}" xmlns:r="{OFFICE}"><sheets>{}</sheets></workbook>"#,
                each(&|n, p| {
                    let title: String = p.title.chars().filter(|c| !r":\/?*[]'".contains(*c)).take(31).collect();
                    format!(r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#, escape(&title))
                })
            ),
        )?;
        book.file(
            "xl/_rels/workbook.xml.rels",
            &format!(
                r#"<Relationships xmlns="{PACKAGE}/relationships">{}<Relationship Id="rId{}" Type="{OFFICE}/styles" Target="styles.xml"/></Relationships>"#,
                each(&|n, _| format!(r#"<Relationship Id="rId{n}" Type="{OFFICE}/worksheet" Target="worksheets/sheet{n}.xml"/>"#)),
                pages.len() + 1
            ),
        )?;
        // Styles: 0 nothing, 1 heading, and one for each `Kind`. 49 is "text": typed zeros and signs stay as they are.
        let cents = if decimals == 0 { String::new() } else { format!(".{}", "0".repeat(decimals.into())) };
        let style =
            |format: u8, font: u8| format!(r#"<xf numFmtId="{format}" fontId="{font}" fillId="0" borderId="0" xfId="0" applyNumberFormat="1" applyFont="1"/>"#);
        book.file(
            "xl/styles.xml",
            &format!(
                r##"<styleSheet xmlns="{MAIN}"><numFmts count="3"><numFmt numFmtId="164" formatCode="#,##0{cents}"/><numFmt numFmtId="165" formatCode="mm/yyyy"/><numFmt numFmtId="166" formatCode="yyyy\-mm\-dd"/></numFmts><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="8">{}{}{}{}{}{}{}{}</cellXfs></styleSheet>"##,
                style(0, 0),
                style(49, 1),
                style(49, 0),
                style(164, 0),
                style(3, 0),
                style(165, 0),
                style(166, 0),
                style(10, 0)
            ),
        )?;
        Ok(book)
    }

    fn file(&mut self, name: &str, content: &str) -> Result<()> {
        self.zip.start_file(name, SimpleFileOptions::default()).map_err(failed)?;
        self.put(START)?;
        self.put(content)
    }

    fn put(&mut self, text: &str) -> Result<()> {
        self.zip.write_all(text.as_bytes()).map_err(failed)
    }

    /// Begins page `n` with its headings, which stay in sight. `mirrored` is for languages that begin on the right.
    pub fn page(&mut self, n: usize, page: &Page, mirrored: bool) -> Result<()> {
        let side = if mirrored { r#" rightToLeft="1""# } else { "" };
        self.file(
            &format!("xl/worksheets/sheet{n}.xml"),
            &format!(
                r#"<worksheet xmlns="{MAIN}"><sheetViews><sheetView workbookViewId="0"{side}><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols>"#
            ),
        )?;
        for (i, (heading, kind)) in page.columns.iter().enumerate() {
            let width = (heading.chars().count() + 3).clamp(if i == 0 { 32 } else { 12 }, 40);
            self.put(&format!(r#"<col min="{0}" max="{0}" width="{width}" style="{1}" customWidth="1"/>"#, i + 1, *kind as u8))?;
        }
        self.put("</cols><sheetData>")?;
        self.row = 0;
        let headings: Vec<Out> = page.columns.iter().map(|(h, _)| Out::Text(h.clone())).collect();
        self.row(&headings)
    }

    pub fn row(&mut self, cells: &[Out]) -> Result<()> {
        self.row += 1;
        let row = self.row;
        let mut text = format!(r#"<row r="{row}">"#);
        for (i, cell) in cells.iter().enumerate() {
            // Days since 30 December 1899, as every spreadsheet program counts them.
            let days = |d: &Date| (*d - date(1899, 12, 30)).get_days();
            let (kind, value) = match cell {
                Out::Empty => continue,
                Out::Text(t) => {
                    let style = if row == 1 { 1 } else { Kind::Text as u8 };
                    text.push_str(&format!(r#"<c r="{}{row}" s="{style}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#, letters(i), escape(t)));
                    continue;
                }
                Out::Money(m) => {
                    let (one, digits) = (10_u64.pow(self.decimals.into()), usize::from(self.decimals));
                    let (sign, m) = (if *m < 0 { "-" } else { "" }, m.unsigned_abs());
                    let cents = if digits == 0 { String::new() } else { format!(".{:0>digits$}", m % one) };
                    (Kind::Money, format!("{sign}{}{cents}", m / one))
                }
                Out::Count(n) => (Kind::Count, n.to_string()),
                Out::Month(d) => (Kind::Month, days(d).to_string()),
                Out::Day(d) => (Kind::Day, days(d).to_string()),
                Out::Percent(p) => (Kind::Percent, format!("{}.{:04}", p / 10_000, p % 10_000)),
            };
            text.push_str(&format!(r#"<c r="{}{row}" s="{}"><v>{value}</v></c>"#, letters(i), kind as u8));
        }
        text.push_str("</row>");
        self.put(&text)
    }

    pub fn end_page(&mut self) -> Result<()> {
        self.put("</sheetData></worksheet>")
    }

    pub fn finish(self) -> Result<Vec<u8>> {
        Ok(self.zip.finish().map_err(failed)?.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_what_somebody_typed() {
        for (n, text) in [
            (1250.1_f64.next_down(), "1250.1"),
            (0.1 + 0.2, "0.3"),
            (8901234567890.0, "8901234567890"),
            (1e16, "10000000000000000"),
            (0.0, "0"),
            (-3.0, "-3"),
            (0.05, "0.05"),
            (1500.0, "1500"),
            (133.33333333333334, "133.333333333333"),
        ] {
            assert_eq!(number(n), text);
        }
        assert_eq!(seen(0.01, "0%"), Cell::Text("1%".into()), "hydrocortisone 1% must not become 0.01");
        assert_eq!(seen(0.025, "0.0%"), Cell::Text("2.5%".into()));
        assert_eq!(seen(12345678905.0, "0000000000000"), Cell::Text("0012345678905".into()));
        assert_eq!(seen(7.0, "0"), Cell::Number("7".into()));
    }

    #[test]
    fn columns_have_letters() {
        assert_eq!([0, 25, 26, 51, 52, 701, 702].map(letters), ["A", "Z", "AA", "AZ", "BA", "ZZ", "AAA"]);
    }

    fn shown(text: &str) -> Vec<(usize, Vec<String>)> {
        read(text.as_bytes()).unwrap().iter().map(|r| (r.number, r.cells.iter().map(Cell::show).collect())).collect()
    }

    #[test]
    fn csv_from_any_program() {
        let want = |n: usize, cells: &[&str]| (n, cells.iter().map(|c| c.to_string()).collect::<Vec<_>>());
        assert_eq!(shown("\u{feff}a,b\r\n\"x, \"\"y\"\"\",2\r\n"), [want(1, &["a", "b"]), want(2, &["x, \"y\"", "2"])]);
        assert_eq!(shown("a;b,c\n1;2,5"), [want(1, &["a;b", "c"]), want(2, &["1;2", "5"])], "as many of both: a comma");
        assert_eq!(shown("a;b;c\n1;2,5;\n"), [want(1, &["a", "b", "c"]), want(2, &["1", "2,5", ""])]);
        assert_eq!(shown("sep=;\na;b\n\n1;2"), [want(1, &["a", "b"]), want(3, &["1", "2"])], "an empty row counts");
        assert_eq!(shown("a\tb\n5\" tube\t\"two\nlines\"\nx\ty"), [want(1, &["a", "b"]), want(2, &["5\" tube", "two lines"]), want(3, &["x", "y"])]);
        assert_eq!(shown("\u{2066}Panadol\u{2069} \u{a0} Extra"), [want(1, &["Panadol Extra"])]);
        for (bytes, code) in [
            (&b"caf\xe9,1"[..], "sheet_letters"),
            (b"\xff\xfea\0,\0", "sheet_letters"),
            (b"a\0b", "sheet_broken"),
            (b"", "sheet_empty"),
            (b" , \n,", "sheet_empty"),
            (b"a,b\n\"1,2\n3,4", "sheet_quote"),
            (b"PK\x03\x04 not a zip", "sheet_broken"),
            (b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1", "sheet_old"),
        ] {
            assert_eq!(read(bytes).err().map(|e| e.code).as_deref(), Some(code));
        }
    }

    #[test]
    fn what_is_written_is_read_again() {
        let columns = || vec![("Name".to_string(), Kind::Text), ("Price".into(), Kind::Money), ("Left".into(), Kind::Count), ("Until".into(), Kind::Month)];
        let pages = [Page { title: "A/B: <1>".into(), columns: columns() }];
        for (decimals, price) in [(0, "-1250"), (2, "-12.5"), (3, "-1.25")] {
            let mut book = Book::new(&pages, decimals).unwrap();
            book.page(1, &pages[0], true).unwrap();
            for name in ["=1+1", "0012", "+a", "-b", "@c", "<&\"'\u{1}>", "عربي"] {
                book.row(&[Out::Text(name.into()), Out::Money(-1250), Out::Count(7), Out::Month(date(2028, 5, 31))]).unwrap();
            }
            book.end_page().unwrap();
            let rows = read(&book.finish().unwrap()).unwrap();
            let names: Vec<Cell> = rows[1..].iter().map(|r| r.cells[0].clone()).collect();
            assert_eq!(names, ["=1+1", "0012", "+a", "-b", "@c", "<&\"'>", "عربي"].map(|t| Cell::Text(t.into())));
            assert_eq!(rows[3].cells[1..], [Cell::Number(price.into()), Cell::Number("7".into()), Cell::Date(date(2028, 5, 31))]);
        }
    }
}
