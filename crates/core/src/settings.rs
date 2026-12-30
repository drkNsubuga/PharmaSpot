use crate::{App, Error, Result, audit, owner, time};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Shop {
    pub name: String,
    pub country: String,
    pub phone: String,
    /// Shown before amounts, for example USh.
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
    /// None until the first-time setup is finished.
    pub shop: Option<Shop>,
    pub owner_unlocked: bool,
    pub deliveries_waiting: i64,
    pub held_sales: i64,
}

pub fn get(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db.query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

pub fn put(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT INTO setting VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        (key, value),
    )?;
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
    if shop.decimals > 3 || shop.discount_limit > 100 || shop.float_amount < 0 {
        return Err(Error::new("bad_request"));
    }
    time::day_of(0, &shop.time_zone).map(|_| ())
}

impl App {
    pub fn status(&self) -> Result<Status> {
        let shop = match shop(&self.db) {
            Ok(shop) => Some(shop),
            Err(e) if e.code == "not_set_up" => None,
            Err(e) => return Err(e),
        };
        Ok(Status {
            shop,
            owner_unlocked: self.owner_unlocked(),
            deliveries_waiting: self.count("SELECT count(*) FROM delivery WHERE status = 'waiting'")?,
            held_sales: self.count("SELECT count(*) FROM held_sale")?,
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

    pub fn save_shop(&mut self, new: Shop) -> Result<Shop> {
        self.require_owner()?;
        check(&new)?;
        put(&self.db, "shop", &serde_json::to_string(&new)?)?;
        audit(&self.db, self.now(), "settings", "")?;
        Ok(new)
    }

    pub(crate) fn today(&self) -> Result<Date> {
        time::day_of(self.now(), &shop(&self.db)?.time_zone)
    }
}
