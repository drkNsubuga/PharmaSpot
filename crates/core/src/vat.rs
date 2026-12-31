//! VAT is already inside every price. It is taken out of what the customer paid and never added on top.
use crate::{App, Error, Result, audit};
use rusqlite::{Connection, OptionalExtension};

/// 50%, in hundredths of a percent. Above that, somebody forgot the decimal point.
pub const HIGHEST: i64 = 5000;

/// The one rounding rule: amount × rate ÷ (100% + rate), half a unit rounds up, for each sale line by itself.
pub fn inside(amount: i64, rate: i64) -> i64 {
    let (amount, rate) = (i128::from(amount), i128::from(rate));
    ((2 * amount * rate + 10_000 + rate) / (2 * (10_000 + rate))) as i64
}

/// Writes it down only when it really changes.
pub fn mark(db: &Connection, at: i64, product: &str, vat: bool) -> Result<bool> {
    let (name, old): (String, bool) = db
        .query_row("SELECT trim(name || ' ' || strength), vat FROM product WHERE id = ?1", [product], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| Error::new("no_product"))?;
    if old != vat {
        db.execute("UPDATE product SET vat = ?2 WHERE id = ?1", (product, vat))?;
        audit(db, at, if vat { "product_vat" } else { "product_exempt" }, &name)?;
    }
    Ok(old != vat)
}

impl App {
    /// Marks many products at once, or none when one of them is wrong. Returns how many changed.
    pub fn products_vat(&mut self, ids: Vec<String>, vat: bool) -> Result<usize> {
        self.require_owner()?;
        let now = self.now();
        let tx = self.db.transaction()?;
        let mut changed = 0;
        for id in &ids {
            changed += usize::from(mark(&tx, now, id, vat)?);
        }
        tx.commit()?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn vat_is_taken_out_of_the_price() {
        assert_eq!(inside(11_800, 1800), 1800);
        assert_eq!(inside(10_000, 1800), 1525, "1525.42");
        assert_eq!(inside(1165, 1650), 165, "16.5%");
        assert_eq!(inside(1, 10_000), 1, "exactly half rounds up");
        assert_eq!((inside(10_000, 0), inside(0, 1800)), (0, 0));
        assert_eq!(inside(i64::MAX, 1800), 1_406_955_056_469_372_581, "no overflow");
    }
}
