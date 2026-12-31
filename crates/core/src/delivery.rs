//! Receiving: anyone counts, the owner approves, and nothing is in stock until then
//! (WHO TRS 1025, Annex 7, clause 12.17).
use crate::{
    App, Error, Result, audit, catalog, new_id, recall, settings,
    stock::{self, Move},
    time, vat,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DeliveryLine {
    pub product_id: String,
    pub unit: usize,
    pub batch: String,
    /// "06/2028"
    pub expires: String,
    pub qty: i64,
    /// The pack as it was when somebody counted. The core fills both in.
    #[serde(default)]
    pub size: i64,
    #[serde(default)]
    pub pack: String,
    /// Cost of one of these units. Filled in by the owner.
    #[serde(default)]
    pub cost: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DeliveryInput {
    /// Set when a delivery is counted again.
    pub id: Option<String>,
    pub supplier: String,
    pub invoice: String,
    pub lines: Vec<DeliveryLine>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ShownLine {
    pub line: DeliveryLine,
    pub product: catalog::Product,
    /// Cost of this unit last time, or 0. Only the owner sees it.
    pub last_cost: i64,
    pub months_left: Option<i32>,
    /// Price of the counted pack now.
    pub sells_for: i64,
    /// The VAT inside that price. It is not part of the margin.
    pub vat: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Delivery {
    pub id: String,
    pub supplier: String,
    pub invoice: String,
    pub status: String,
    pub counted_at: i64,
    pub lines: Vec<ShownLine>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct Approval {
    pub id: String,
    pub stated: Option<i64>,
    /// One cost for each line, in the same order.
    pub costs: Vec<i64>,
}

impl App {
    /// No PIN: staff can always accept a delivery. Costs they send are ignored.
    pub fn delivery_count(&mut self, d: DeliveryInput) -> Result<String> {
        let (now, today) = (self.now(), self.today()?);
        if d.supplier.trim().is_empty() {
            return Err(Error::new("supplier_needed"));
        }
        if d.lines.is_empty() {
            return Err(Error::new("nothing_counted"));
        }
        let mut lines = vec![];
        for l in &d.lines {
            let p = catalog::find(&self.db, &l.product_id, today)?;
            let name = format!("{} {}", p.name, p.strength);
            if l.batch.trim().is_empty() || p.units.get(l.unit).is_none() || !(1..=999_999).contains(&l.qty) {
                return Err(Error::about("line_incomplete", name));
            }
            recall::refuse(&self.db, &p.id, &name, &l.batch)?;
            let expires = time::parse_month(&l.expires)?;
            if time::expired(&expires, today) {
                return Err(Error::about("arrived_expired", name));
            }
            lines.push(DeliveryLine {
                batch: l.batch.trim().to_uppercase(),
                expires,
                cost: 0,
                size: p.units[l.unit].size,
                pack: p.units[l.unit].name.clone(),
                ..l.clone()
            });
        }
        let id = d.id.unwrap_or_else(new_id);
        let changed = self.db.execute(
            "INSERT INTO delivery (id, supplier, invoice, status, counted_at, lines) VALUES (?1, ?2, ?3, 'waiting', ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET supplier = ?2, invoice = ?3, status = 'waiting', counted_at = ?4, lines = ?5
             WHERE status = 'recount'",
            (&id, d.supplier.trim(), d.invoice.trim(), now, serde_json::to_string(&lines)?),
        )?;
        if changed == 0 {
            return Err(Error::new("already_done"));
        }
        Ok(id)
    }

    /// Deliveries that are not in stock yet. Costs are shown only while the owner is unlocked.
    pub fn deliveries(&self) -> Result<Vec<Delivery>> {
        let (today, owner) = (self.today()?, self.owner_unlocked());
        let rate = settings::shop(&self.db)?.vat_rate;
        let rows: Vec<(String, String, String, String, i64, String)> = self
            .db
            .prepare_cached("SELECT id, supplier, invoice, status, counted_at, lines FROM delivery WHERE status <> 'approved' ORDER BY counted_at DESC")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter()
            .map(|(id, supplier, invoice, status, counted_at, lines)| {
                let lines: Vec<DeliveryLine> = serde_json::from_str(&lines)?;
                let lines = lines
                    .into_iter()
                    .map(|mut line| {
                        let product = catalog::find(&self.db, &line.product_id, today)?;
                        let (cost, size) = if owner { stock::last_cost(&self.db, &product.id)? } else { (0, 1) };
                        let now = catalog::unit_now(&product.units, line.unit, line.size);
                        if line.size == 0 {
                            line.size = product.units[now.unwrap_or(0)].size;
                            line.pack = product.units[now.unwrap_or(0)].name.clone();
                        }
                        let sells_for = now.map_or(product.units[0].price * line.size, |u| product.units[u].price);
                        line.unit = now.unwrap_or(0);
                        let last_cost = (cost * line.size + size / 2) / size;
                        let vat = if product.vat { vat::inside(sells_for, rate) } else { 0 };
                        Ok(ShownLine { sells_for, vat, months_left: time::months_left(&line.expires, today), last_cost, line, product })
                    })
                    .collect::<Result<_>>()?;
                Ok(Delivery { id, supplier, invoice, status, counted_at, lines })
            })
            .collect()
    }

    pub fn delivery_recount(&mut self, id: &str) -> Result<()> {
        self.require_owner()?;
        match self.db.execute("UPDATE delivery SET status = 'recount' WHERE id = ?1 AND status = 'waiting'", [id])? {
            0 => Err(Error::new("already_done")),
            _ => Ok(()),
        }
    }

    pub fn delivery_approve(&mut self, a: Approval) -> Result<()> {
        self.require_owner()?;
        let (now, today) = (self.now(), self.today()?);
        let tx = self.db.transaction()?;
        let (supplier, text): (String, String) = tx
            .query_row("SELECT supplier, lines FROM delivery WHERE id = ?1 AND status = 'waiting'", [&a.id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|_| Error::new("already_done"))?;
        let mut lines: Vec<DeliveryLine> = serde_json::from_str(&text)?;
        if lines.len() != a.costs.len() || a.costs.iter().any(|c| *c < 0) {
            return Err(Error::new("bad_request"));
        }
        for (l, cost) in lines.iter_mut().zip(&a.costs) {
            let p = catalog::find(&tx, &l.product_id, today)?;
            if time::expired(&l.expires, today) {
                return Err(Error::about("arrived_expired", format!("{} {}", p.name, p.strength)));
            }
            recall::refuse(&tx, &p.id, &format!("{} {}", p.name, p.strength), &l.batch)?;
            l.cost = *cost;
            // The pack that was counted, even when the product has other packs by now.
            if l.size == 0 {
                l.size = p.units.get(l.unit).ok_or_else(|| Error::new("bad_request"))?.size;
            }
            let size = l.size;
            let batch = stock::batch_id(&tx, &p.id, &l.batch, &l.expires, (*cost, size))?;
            stock::record(&tx, now, Move { product: &p.id, batch: &batch, qty: size * l.qty, kind: "delivery", reference: &a.id, note: supplier.trim() })?;
        }
        tx.execute(
            "UPDATE delivery SET status = 'approved', approved_at = ?2, stated = ?3, lines = ?4 WHERE id = ?1",
            (&a.id, now, a.stated, serde_json::to_string(&lines)?),
        )?;
        audit(&tx, now, "delivery_approved", supplier.trim())?;
        tx.commit()?;
        Ok(())
    }
}
