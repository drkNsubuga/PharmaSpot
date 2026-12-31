use crate::{App, Error, Result, audit, clock::ClockDoubt, owner, picture, time, vat};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How the receipt looks. Shops from before this existed get the defaults.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct ReceiptStyle {
    /// "58", "80" or "a4": the width of the paper in millimetres.
    pub paper: String,
    pub large_text: bool,
    /// Print by itself after every sale.
    pub automatic: bool,
    pub copies: u8,
    /// Batch and expiry date under each medicine. They help in a recall.
    pub batches: bool,
    /// A barcode that finds the sale again.
    pub barcode: bool,
}

impl Default for ReceiptStyle {
    fn default() -> Self {
        Self { paper: "80".into(), large_text: false, automatic: false, copies: 1, batches: false, barcode: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Shop {
    pub name: String,
    pub country: String,
    pub phone: String,
    /// The official code of three letters (ISO 4217), such as UGX. Shown before amounts.
    pub currency: String,
    /// Digits after the decimal point: 0 for UGX, 2 for KES.
    pub decimals: u8,
    pub language: String,
    pub time_zone: String,
    pub footer: String,
    /// Largest discount in percent that does not need the owner.
    pub discount_limit: u8,
    /// Cash left in the drawer overnight.
    pub float_amount: i64,
    /// Up to a few lines, as printed.
    #[serde(default)]
    pub address: String,
    /// VAT or TIN, with its own name in front, such as "TIN 1000123456".
    #[serde(default)]
    pub tax_number: String,
    /// The standard VAT rate in hundredths of a percent: 1650 is 16.5%. 0: the shop is not registered for VAT.
    #[serde(default)]
    pub vat_rate: i64,
    #[serde(default)]
    pub receipt: ReceiptStyle,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct Setup {
    pub name: String,
    pub country: String,
    pub currency: String,
    pub decimals: u8,
    pub language: String,
    pub time_zone: String,
    pub pin: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Status {
    /// Of this app, such as 2.0.0.
    pub version: String,
    /// None until the first-time setup is finished.
    pub shop: Option<Shop>,
    pub owner_unlocked: bool,
    pub deliveries_waiting: i64,
    pub held_sales: i64,
    /// Drawers that were counted while the owner was away.
    pub cash_waiting: i64,
    /// Set while the computer's clock looks wrong.
    pub clock: Option<ClockDoubt>,
}

pub fn get(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

pub fn put(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute("INSERT INTO setting VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value", (key, value))?;
    Ok(())
}

pub fn shop(db: &Connection) -> Result<Shop> {
    let text = get(db, "shop")?.ok_or_else(|| Error::new("not_set_up"))?;
    Ok(serde_json::from_str(&text)?)
}

fn check(shop: &Shop) -> Result<()> {
    if shop.name.trim().is_empty() {
        return Err(Error::new("name_needed"));
    }
    let paper_ok = ["58", "80", "a4"].contains(&shop.receipt.paper.as_str()) && (1..=3).contains(&shop.receipt.copies);
    let texts = [&shop.address, &shop.footer, &shop.phone, &shop.tax_number];
    if !paper_ok || texts.iter().any(|t| t.chars().count() > 300) {
        return Err(Error::new("bad_request"));
    }
    let code = shop.currency.len() == 3 && shop.currency.bytes().all(|b| b.is_ascii_uppercase());
    if !code || shop.decimals > 3 || shop.discount_limit > 100 || shop.float_amount < 0 {
        return Err(Error::new("bad_request"));
    }
    if !(0..=vat::HIGHEST).contains(&shop.vat_rate) {
        return Err(Error::new("vat_rate_wrong"));
    }
    time::day_of(0, &shop.time_zone).map(|_| ())
}

impl App {
    pub fn status(&self) -> Result<Status> {
        self.remember_time()?;
        let shop = match shop(&self.db) {
            Ok(shop) => Some(shop),
            Err(e) if e.code == "not_set_up" => None,
            Err(e) => return Err(e),
        };
        Ok(Status {
            version: env!("CARGO_PKG_VERSION").into(),
            shop,
            owner_unlocked: self.owner_unlocked(),
            deliveries_waiting: self.count("SELECT count(*) FROM delivery WHERE status = 'waiting'")?,
            held_sales: self.count("SELECT count(*) FROM held_sale")?,
            cash_waiting: self.count("SELECT count(*) FROM cash_count WHERE approved_at IS NULL")?,
            clock: self.clock_doubt(),
        })
    }

    /// Returns the recovery code. It is shown once and never stored in readable form.
    pub fn setup(&mut self, s: Setup) -> Result<String> {
        if get(&self.db, "shop")?.is_some() {
            return Err(Error::new("already_set_up"));
        }
        let shop = Shop {
            name: s.name.trim().into(),
            country: s.country,
            phone: String::new(),
            currency: s.currency,
            decimals: s.decimals,
            language: s.language,
            time_zone: s.time_zone,
            footer: String::new(),
            discount_limit: 10,
            float_amount: 0,
            address: String::new(),
            tax_number: String::new(),
            vat_rate: 0,
            receipt: ReceiptStyle::default(),
        };
        check(&shop)?;
        let now = self.now();
        let tx = self.db.transaction()?;
        let code = owner::set_first_pin(&tx, &s.pin)?;
        put(&tx, "shop", &serde_json::to_string(&shop)?)?;
        put(&tx, "opened_at", &now.to_string())?;
        audit(&tx, now, "setup", &shop.name)?;
        tx.commit()?;
        Ok(code)
    }

    /// Amounts are stored in the smallest coin, so 1,000 shillings would become 10.00 in a currency with cents.
    /// Prices are converted. Once there are sales or stock, the number of decimals stays.
    pub fn save_shop(&mut self, mut new: Shop) -> Result<Shop> {
        self.require_owner()?;
        check(&new)?;
        let now = self.now();
        let tx = self.db.transaction()?;
        let Shop { decimals: old, vat_rate, .. } = shop(&tx)?;
        if new.decimals != old {
            let used: i64 =
                tx.query_row("SELECT (SELECT count(*) FROM sale) + (SELECT count(*) FROM stock_movement) + (SELECT count(*) FROM cash_move)", [], |r| {
                    r.get(0)
                })?;
            let step = 10_i64.pow(u32::from(new.decimals.abs_diff(old)));
            let (up, down) = if new.decimals > old { (step, 1) } else { (1, step) };
            let uneven: i64 = tx.query_row("SELECT count(*) FROM product_unit WHERE price % ?1 <> 0", [down], |r| r.get(0))?;
            if used + uneven > 0 {
                return Err(Error::new("decimals_fixed"));
            }
            tx.execute("UPDATE product_unit SET price = price * ?1 / ?2", [up, down])?;
            new.float_amount = new.float_amount * up / down;
        }
        put(&tx, "shop", &serde_json::to_string(&new)?)?;
        audit(&tx, now, "settings", &new.currency)?;
        if new.vat_rate != vat_rate {
            audit(&tx, now, "vat_rate", &format!("{}.{:02}%", new.vat_rate / 100, new.vat_rate % 100))?;
        }
        tx.commit()?;
        Ok(new)
    }

    /// The logo on the receipt, ready for an `<img>`. Empty when there is none.
    pub fn logo(&self) -> Result<String> {
        Ok(get(&self.db, "logo")?.unwrap_or_default())
    }

    /// `content` is a small picture in base64. Empty removes the logo.
    pub fn save_logo(&mut self, content: &str) -> Result<String> {
        self.require_owner()?;
        let logo = if content.is_empty() { String::new() } else { picture::data_address(content)? };
        put(&self.db, "logo", &logo)?;
        Ok(logo)
    }

    pub(crate) fn today(&self) -> Result<Date> {
        time::day_of(self.now(), &shop(&self.db)?.time_zone)
    }
}
