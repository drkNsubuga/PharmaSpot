//! Selling. The core works out every price, so a mistake on the screen cannot change a total.
use crate::{
    App, Error, Result, audit, catalog, new_id, settings,
    stock::{self, Move},
    vat,
};
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CartLine {
    /// The screen's own number for this line. It comes back in the quote.
    #[serde(default)]
    pub key: u32,
    pub product_id: String,
    pub unit: usize,
    pub qty: i64,
    /// How many base units the chosen pack holds. It finds the pack again when somebody changed the product.
    #[serde(default)]
    pub size: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Cart {
    pub lines: Vec<CartLine>,
    /// Percent off, or 0.
    pub percent: i64,
    /// Money off, or 0. Used when percent is 0.
    pub amount: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct QuoteLine {
    pub key: u32,
    pub product: catalog::Product,
    pub unit: usize,
    pub qty: i64,
    pub sum: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Quote {
    pub lines: Vec<QuoteLine>,
    pub gross: i64,
    pub discount: i64,
    pub total: i64,
    /// The discount is larger than the shop allows without the owner.
    pub owner_needed: bool,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct Pay {
    /// "cash", "mobile" or "card".
    pub method: String,
    /// Cash handed over. Ignored for other methods.
    pub given: i64,
    /// Transaction ID, needed for mobile money.
    pub reference: String,
    /// When the customer pays in two ways: what `method` does not pay.
    #[serde(default)]
    #[ts(optional)]
    pub part: Option<PayPart>,
}

/// The second way of paying. Never cash: cash is always `method`, because only cash can have change.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct PayPart {
    /// "mobile" or "card".
    pub method: String,
    /// Above 0 and below the total. `method` pays the rest.
    pub amount: i64,
    pub reference: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ReceiptLine {
    pub id: String,
    pub name: String,
    pub unit: String,
    pub qty: i64,
    pub price: i64,
    pub net: i64,
    pub returned: i64,
    /// Hundredths of a percent at the time of the sale, and the VAT inside `net`. 0: without VAT.
    pub vat_rate: i64,
    pub vat: i64,
    /// "P63 05/2028", or several with commas. Empty when the batch is not known.
    pub batches: String,
}

/// One way in which a sale was paid.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ReceiptPart {
    pub method: String,
    /// All parts together are the total.
    pub amount: i64,
    /// More than `amount` only when there was change.
    pub given: i64,
    /// The transaction ID of mobile money.
    pub reference: String,
    /// What went back this way until now.
    pub returned: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Receipt {
    pub id: String,
    pub number: String,
    pub at: i64,
    pub lines: Vec<ReceiptLine>,
    pub gross: i64,
    pub discount: i64,
    pub total: i64,
    /// One, or two with different methods. Cash comes first.
    pub paid: Vec<ReceiptPart>,
    pub change: i64,
    pub refunded: i64,
    /// The VAT inside `total`, and inside `refunded`.
    pub vat: i64,
    pub refunded_vat: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Held {
    pub id: String,
    pub at: i64,
    /// The first product, how many lines there are, and the total. So people find the right one.
    pub first: String,
    pub lines: usize,
    pub total: i64,
    pub cart: Cart,
}

fn quote(db: &Connection, cart: &Cart, today: Date) -> Result<Quote> {
    let mut lines = vec![];
    for l in &cart.lines {
        let product = catalog::find(db, &l.product_id, today)?;
        if db.query_row("SELECT archived FROM product WHERE id = ?1", [&l.product_id], |r| r.get(0))? {
            return Err(Error::about("retired", format!("{} {}", product.name, product.strength).trim()));
        }
        if l.size == 0 && l.unit >= product.units.len() {
            return Err(Error::new("bad_request"));
        }
        // A pack that is gone becomes the same number of single tablets.
        let (at, qty) = match catalog::unit_now(&product.units, l.unit, l.size) {
            Some(at) => (at, l.qty),
            None => (0, l.qty.saturating_mul(l.size)),
        };
        let unit = &product.units[at];
        if !(1..=99_999).contains(&qty) {
            return Err(Error::new("bad_quantity"));
        }
        if unit.price <= 0 {
            return Err(Error::about("no_price", &product.name));
        }
        let sum = unit.price.checked_mul(qty).ok_or_else(|| Error::new("bad_quantity"))?;
        lines.push(QuoteLine { key: l.key, unit: at, qty, sum, product });
    }
    let gross: i64 = lines.iter().map(|l| l.sum).sum();
    if !(0..=100).contains(&cart.percent) || cart.amount < 0 {
        return Err(Error::new("bad_request"));
    }
    // Half a unit rounds up, in the customer's favour.
    let off = if cart.percent > 0 { (gross * cart.percent + 50) / 100 } else { cart.amount };
    let discount = off.min(gross);
    let limit = i64::from(settings::shop(db)?.discount_limit);
    let owner_needed = if cart.percent > 0 { cart.percent > limit } else { discount * 100 > gross * limit };
    Ok(Quote { lines, gross, discount, total: gross - discount, owner_needed })
}

/// Shares the discount over the lines so that the parts add up to exactly the total.
pub fn share(sums: &[i64], total: i64) -> Vec<i64> {
    let gross: i64 = sums.iter().sum();
    let (mut seen, mut given) = (0_i128, 0_i64);
    sums.iter()
        .map(|s| {
            seen += i128::from(*s);
            let upto = if gross == 0 { 0 } else { (seen * i128::from(total) / i128::from(gross)) as i64 };
            let part = upto - given;
            given = upto;
            part
        })
        .collect()
}

pub fn number_text(number: i64) -> String {
    format!("T1-{number:06}")
}

/// Takes stock from the batches that expire first. Returns what it cost.
fn take_stock(db: &Connection, line: &QuoteLine, line_id: &str, at: i64, today: Date) -> Result<i64> {
    let p = &line.product;
    let mut need = p.units[line.unit].size * line.qty;
    let name = format!("{} {}", p.name, p.strength);
    let state = stock::state(db, &p.id, today)?;
    // What the cashier holds is then probably from the recalled batch.
    if state.recalled > 0 && need > state.sellable {
        return Err(Error::about("recalled", name));
    }
    if state.only_expired {
        return Err(Error::about("expired", name));
    }
    if need > state.sellable && p.zero_rule == "block" {
        return Err(Error::about("none_left", name));
    }
    let mut cost = 0;
    let mut take = |batch: &str, qty: i64, price: (i64, i64)| {
        cost += (qty * price.0 + price.1 / 2) / price.1;
        stock::record(db, at, Move { product: &p.id, batch, qty: -qty, kind: "sale", reference: line_id, note: "" })
    };
    for b in stock::batches(db, &p.id, today)?.iter().filter(|b| b.good() && b.qty > 0) {
        let qty = need.min(b.qty);
        if qty > 0 {
            take(&b.id, qty, b.cost)?;
            need -= qty;
        }
    }
    if need > 0 {
        // The item is in the cashier's hand, so the count is wrong. Sell it and ask for a recount.
        let price = stock::last_cost(db, &p.id)?;
        take(&stock::batch_id(db, &p.id, "", "", price)?, need, price)?;
        db.execute("UPDATE product SET recount = 1 WHERE id = ?1", [&p.id])?;
    }
    Ok(cost)
}

pub fn receipt(db: &Connection, id: &str) -> Result<Receipt> {
    let mut r = db
        .query_row(
            "SELECT s.id, s.number, s.at, s.gross, s.discount, s.total,
                    (SELECT coalesce(sum(total), 0) FROM refund WHERE sale_id = s.id), s.old_number,
                    (SELECT coalesce(sum(vat), 0) FROM sale_line WHERE sale_id = s.id),
                    (SELECT coalesce(sum(l.vat), 0) FROM refund r JOIN refund_line l ON l.refund_id = r.id WHERE r.sale_id = s.id)
             FROM sale s WHERE s.id = ?1",
            [id],
            |r| {
                Ok(Receipt {
                    id: r.get(0)?,
                    number: match r.get::<_, String>(7)? {
                        old if old.is_empty() => number_text(r.get(1)?),
                        old => old, // as printed on the receipt from 1.x
                    },
                    at: r.get(2)?,
                    lines: vec![],
                    gross: r.get(3)?,
                    discount: r.get(4)?,
                    total: r.get(5)?,
                    paid: vec![],
                    change: 0,
                    refunded: r.get(6)?,
                    vat: r.get(8)?,
                    refunded_vat: r.get(9)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| Error::new("no_receipt"))?;
    r.paid = db
        .prepare_cached(
            "SELECT method, amount, given, reference, (SELECT coalesce(sum(total), 0) FROM refund WHERE sale_id = p.sale_id AND method = p.method)
             FROM payment p WHERE sale_id = ?1 ORDER BY rowid",
        )?
        .query_map([id], |r| Ok(ReceiptPart { method: r.get(0)?, amount: r.get(1)?, given: r.get(2)?, reference: r.get(3)?, returned: r.get(4)? }))?
        .collect::<rusqlite::Result<_>>()?;
    r.change = r.paid.iter().map(|p| p.given - p.amount).sum();
    r.lines = db
        .prepare_cached(
            "SELECT l.id, l.name, l.unit, l.qty, l.price, l.net,
                    (SELECT coalesce(sum(qty), 0) FROM refund_line WHERE sale_line_id = l.id),
                    (SELECT coalesce(group_concat(DISTINCT b.code || CASE WHEN b.expires = '' THEN '' ELSE ' ' || substr(b.expires, 6) || '/' || substr(b.expires, 1, 4) END), '')
                     FROM stock_movement m JOIN batch b ON b.id = m.batch_id WHERE m.ref = l.id AND m.kind = 'sale' AND b.code <> ''),
                    l.vat_rate, l.vat
             FROM sale_line l WHERE sale_id = ?1 ORDER BY pos",
        )?
        .query_map([id], |r| {
            Ok(ReceiptLine {
                id: r.get(0)?,
                name: r.get(1)?,
                unit: r.get(2)?,
                qty: r.get(3)?,
                price: r.get(4)?,
                net: r.get(5)?,
                returned: r.get(6)?,
                batches: r.get(7)?,
                vat_rate: r.get(8)?,
                vat: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(r)
}

/// What one method pays, and what was handed over for it.
fn handed(method: &str, amount: i64, given: i64, reference: &str) -> Result<i64> {
    match method {
        "cash" if given < amount => Err(Error::about("not_enough", amount - given)),
        "cash" => Ok(given),
        "mobile" if reference.trim().len() < 6 => Err(Error::new("reference_needed")),
        "mobile" | "card" => Ok(amount),
        _ => Err(Error::new("bad_request")),
    }
}

/// The rows for `payment`: method, amount, given and reference. Together they are exactly the total.
fn payments(pay: &Pay, total: i64) -> Result<Vec<(&str, i64, i64, &str)>> {
    let part = pay.part.as_ref();
    if part.is_some_and(|p| p.method == "cash" || p.method == pay.method || !(1..total).contains(&p.amount)) {
        return Err(Error::new("bad_request"));
    }
    let first = total - part.map_or(0, |p| p.amount);
    let mut rows = vec![(pay.method.as_str(), first, handed(&pay.method, first, pay.given, &pay.reference)?, pay.reference.trim())];
    if let Some(p) = part {
        rows.push((&p.method, p.amount, handed(&p.method, p.amount, 0, &p.reference)?, p.reference.trim()));
    }
    Ok(rows)
}

impl App {
    pub fn sale_quote(&self, cart: Cart) -> Result<Quote> {
        quote(&self.db, &cart, self.today()?)
    }

    /// Everything happens or nothing does. Sending the same `id` again returns the first receipt,
    /// so a double click or a retry never charges twice.
    pub fn sale_complete(&mut self, id: &str, cart: Cart, pay: Pay) -> Result<Receipt> {
        if self.db.query_row("SELECT 1 FROM sale WHERE id = ?1", [id], |_| Ok(())).optional()?.is_some() {
            return receipt(&self.db, id);
        }
        if uuid::Uuid::parse_str(id).is_err() || cart.lines.is_empty() {
            return Err(Error::new("bad_request"));
        }
        let (now, today) = (self.now(), self.today()?);
        let q = quote(&self.db, &cart, today)?;
        if q.owner_needed {
            self.require_owner()?;
        }
        let paid = payments(&pay, q.total)?;
        let tx = self.db.transaction()?;
        let number: i64 = tx.query_row("SELECT max(coalesce(max(number), 0), 0) + 1 FROM sale", [], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO sale (id, number, at, gross, discount, total) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (id, number, now, q.gross, q.discount, q.total),
        )?;
        let shop_rate = settings::shop(&tx)?.vat_rate;
        let nets = share(&q.lines.iter().map(|l| l.sum).collect::<Vec<_>>(), q.total);
        for (pos, (line, net)) in q.lines.iter().zip(nets).enumerate() {
            let line_id = new_id();
            let cost = take_stock(&tx, line, &line_id, now, today)?;
            let (p, u) = (&line.product, &line.product.units[line.unit]);
            let rate = if p.vat { shop_rate } else { 0 };
            tx.execute(
                "INSERT INTO sale_line (id, sale_id, pos, product_id, name, unit, unit_size, qty, price, net, cost, vat_rate, vat)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                (
                    &line_id,
                    id,
                    pos as i64,
                    &p.id,
                    format!("{} {}", p.name, p.strength).trim(),
                    &u.name,
                    u.size,
                    line.qty,
                    u.price,
                    net,
                    cost,
                    rate,
                    vat::inside(net, rate),
                ),
            )?;
        }
        for (method, amount, given, reference) in paid {
            tx.execute("INSERT INTO payment VALUES (?1, ?2, ?3, ?4, ?5, ?6)", (new_id(), id, method, amount, given, reference))?;
        }
        if q.owner_needed {
            audit(&tx, now, "large_discount", &format!("{} {}", number_text(number), q.discount))?;
        }
        let done = receipt(&tx, id)?;
        tx.commit()?;
        Ok(done)
    }

    pub fn hold(&mut self, cart: Cart) -> Result<()> {
        if cart.lines.is_empty() {
            return Err(Error::new("bad_request"));
        }
        self.db.execute("INSERT INTO held_sale VALUES (?1, ?2, ?3)", (new_id(), self.now(), serde_json::to_string(&cart)?))?;
        Ok(())
    }

    pub fn held(&self) -> Result<Vec<Held>> {
        let rows: Vec<(String, i64, String)> = self
            .db
            .prepare_cached("SELECT id, at, body FROM held_sale ORDER BY at DESC, id DESC")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let today = self.today()?;
        rows.into_iter()
            .map(|(id, at, body)| {
                let cart: Cart = serde_json::from_str(&body)?;
                let quote = quote(&self.db, &cart, today).ok();
                let first = quote.as_ref().and_then(|q| q.lines.first()).map(|l| format!("{} {}", l.product.name, l.product.strength).trim().to_string());
                Ok(Held { id, at, first: first.unwrap_or_default(), lines: cart.lines.len(), total: quote.map_or(0, |q| q.total), cart })
            })
            .collect()
    }

    /// The customer did not come back.
    pub fn held_drop(&mut self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM held_sale WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Brings a held sale back and removes it from the list.
    pub fn resume(&mut self, id: &str) -> Result<Cart> {
        let tx = self.db.transaction()?;
        let body: Option<String> = tx.query_row("DELETE FROM held_sale WHERE id = ?1 RETURNING body", [id], |r| r.get(0)).optional()?;
        tx.commit()?;
        Ok(serde_json::from_str(&body.ok_or_else(|| Error::new("no_receipt"))?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discount_shares_add_up() {
        assert_eq!(share(&[100, 100, 100], 200), [66, 67, 67]);
        assert_eq!(share(&[3000, 6300, 12000], 18105).iter().sum::<i64>(), 18105);
        assert_eq!(share(&[0, 0], 0), [0, 0]);
    }
}
