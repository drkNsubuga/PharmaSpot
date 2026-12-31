//! Recalls: stop a batch at once, then find what is left and who bought it.
use crate::{App, Error, Result, audit, catalog, sale, stock};
use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

/// A batch that fits what somebody typed.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RecallMatch {
    pub product_id: String,
    pub name: String,
    pub code: String,
    /// "2028-05", or empty.
    pub expires: String,
    pub recalled: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RecallSale {
    pub number: String,
    pub at: i64,
    /// Base units of this batch, without what came back.
    pub qty: i64,
    pub method: String,
    /// The transaction ID of mobile money. Often the only way to reach the customer.
    pub reference: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct RecallSource {
    pub supplier: String,
    pub invoice: String,
    pub at: i64,
    pub qty: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Recall {
    pub product: catalog::Product,
    pub code: String,
    /// When the sale was stopped. None: it can still be sold.
    pub at: Option<i64>,
    /// Base units still in the shop.
    pub left: i64,
    /// Base units whose batch nobody knows. Some of them may be of this batch.
    pub unknown: i64,
    pub sales: Vec<RecallSale>,
    pub sources: Vec<RecallSource>,
}

/// Only letters and digits: "P-63", "p 63" and "P63" are one batch.
pub fn plain(code: &str) -> String {
    code.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_uppercase).collect()
}

/// The recalled batches of a product.
pub fn open(db: &Connection, product: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT code FROM recall WHERE product_id = ?1 AND lifted_at IS NULL")?
        .query_map([product], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Goods of a recalled batch may not come in.
pub fn refuse(db: &Connection, product: &str, name: &str, code: &str) -> Result<()> {
    if open(db, product)?.contains(&plain(code)) {
        return Err(Error::about("batch_recalled", format!("{name}, {}", code.trim())));
    }
    Ok(())
}

impl App {
    /// Batches whose number begins with what was typed, the same number first. Without a text: everything recalled now.
    pub fn recall_find(&self, code: &str) -> Result<Vec<RecallMatch>> {
        let typed = plain(code);
        let mut found: Vec<RecallMatch> = vec![];
        let mut seen = std::collections::HashSet::new();
        let sql = "SELECT b.product_id, trim(p.name || ' ' || p.strength), b.code, b.expires FROM batch b JOIN product p ON p.id = b.product_id WHERE b.code <> '' ORDER BY b.id DESC";
        let all: Vec<(String, String, String, String)> =
            self.db.prepare(sql)?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        let stopped: std::collections::HashSet<(String, String)> = self
            .db
            .prepare("SELECT product_id, code FROM recall WHERE lifted_at IS NULL")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (product_id, name, code, expires) in all {
            let key = (product_id, plain(&code));
            let recalled = stopped.contains(&key);
            let fits = if typed.is_empty() { recalled } else { key.1.starts_with(&typed) };
            if fits && seen.insert(key.clone()) {
                found.push(RecallMatch { product_id: key.0, name, code, expires, recalled });
            }
        }
        found.sort_by_key(|m| plain(&m.code) != typed);
        found.truncate(30);
        Ok(found)
    }

    /// Stops the sale at once. Anybody may do it: the call may reach a cashier, and every hour counts.
    pub fn recall_start(&mut self, product: &str, code: &str) -> Result<()> {
        let (now, plain) = (self.now(), plain(code));
        if plain.is_empty() {
            return Err(Error::new("bad_request"));
        }
        let name = self.product(product)?.name;
        let tx = self.db.transaction()?;
        let new = tx.execute("INSERT OR IGNORE INTO recall (product_id, code, at) VALUES (?1, ?2, ?3)", (product, &plain, now))?;
        if new > 0 {
            audit(&tx, now, "recall_started", &format!("{name} {plain}"))?;
        }
        Ok(tx.commit()?)
    }

    /// It was a mistake, or the authority allows the batch again.
    pub fn recall_lift(&mut self, product: &str, code: &str) -> Result<()> {
        self.require_owner()?;
        let (now, plain) = (self.now(), plain(code));
        let tx = self.db.transaction()?;
        tx.execute("UPDATE recall SET lifted_at = ?3 WHERE product_id = ?1 AND code = ?2 AND lifted_at IS NULL", (product, &plain, now))?;
        audit(&tx, now, "recall_lifted", &format!("{product} {plain}"))?;
        Ok(tx.commit()?)
    }

    /// Where the batch is now, who bought it, and where it came from.
    pub fn recall(&self, product: &str, code: &str) -> Result<Recall> {
        let today = self.today()?;
        let wanted = plain(code);
        let ids: Vec<(String, String, i64)> = self
            .db
            .prepare_cached("SELECT id, code, qty FROM batch WHERE product_id = ?1")?
            .query_map([product], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mine: Vec<&(String, String, i64)> = ids.iter().filter(|(_, c, _)| plain(c) == wanted && !wanted.is_empty()).collect();
        // The same receipt can have the batch on two lines, and part of it may have come back.
        let mut sales: std::collections::BTreeMap<i64, RecallSale> = std::collections::BTreeMap::new();
        let mut sources: std::collections::BTreeMap<i64, RecallSource> = std::collections::BTreeMap::new();
        for (id, _, _) in &mine {
            let mut sold = self.db.prepare_cached(
                "SELECT s.number, s.at, -m.qty, p.method, p.reference FROM stock_movement m JOIN sale_line l ON l.id = m.ref JOIN sale s ON s.id = l.sale_id
                 JOIN payment p ON p.sale_id = s.id WHERE m.batch_id = ?1 AND m.kind IN ('sale', 'refund')",
            )?;
            for row in sold.query_map([id], |r| {
                Ok((r.get::<_, i64>(0)?, RecallSale { number: String::new(), at: r.get(1)?, qty: r.get(2)?, method: r.get(3)?, reference: r.get(4)? }))
            })? {
                let (number, one) = row?;
                sales.entry(number).and_modify(|s| s.qty += one.qty).or_insert(RecallSale { number: sale::number_text(number), ..one });
            }
            let mut came = self.db.prepare_cached(
                "SELECT d.rowid, d.supplier, d.invoice, m.at, m.qty FROM stock_movement m JOIN delivery d ON d.id = m.ref WHERE m.batch_id = ?1 AND m.kind = 'delivery'",
            )?;
            for row in
                came.query_map([id], |r| Ok((r.get::<_, i64>(0)?, RecallSource { supplier: r.get(1)?, invoice: r.get(2)?, at: r.get(3)?, qty: r.get(4)? })))?
            {
                let (delivery, one) = row?;
                sources.entry(delivery).and_modify(|s| s.qty += one.qty).or_insert(one);
            }
        }
        let at = self
            .db
            .prepare_cached("SELECT max(at) FROM recall WHERE product_id = ?1 AND code = ?2 AND lifted_at IS NULL")?
            .query_row([product, &wanted], |r| r.get(0))?;
        Ok(Recall {
            product: catalog::find(&self.db, product, today)?,
            code: mine.first().map_or_else(|| code.trim().to_uppercase(), |b| b.1.clone()),
            at,
            left: mine.iter().map(|b| b.2.max(0)).sum(),
            unknown: stock::batches(&self.db, product, today)?.iter().filter(|b| b.code.is_empty() && b.qty > 0).map(|b| b.qty).sum(),
            sales: sales.into_values().rev().filter(|s| s.qty > 0).collect(),
            sources: sources.into_values().rev().collect(),
        })
    }
}
