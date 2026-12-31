//! Sample products. The names are common medicines; prices and stock are invented. The PIN is 2468.
use pharmaspot_core::{App, Result};
use serde_json::{Value, json};

/// name, strength, form, brand, base unit, price, per strip (0: none), barcode, shelf, batch, expiry, strips, cost
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, i64, i64, &'static str, &'static str, &'static str, &'static str, i64, i64);

const PRODUCTS: [Row; 12] = [
    ("Amoxicillin", "250 mg", "capsule", "Amoxil", "Capsule", 200, 10, "8901001", "B2", "A118", "08/2027", 34, 1400),
    ("Amoxicillin", "500 mg", "capsule", "Amoxil", "Capsule", 300, 10, "8901002", "B2", "A204", "03/2028", 92, 2200),
    ("Artemether + Lumefantrine", "20/120 mg", "tablet", "Coartem", "Pack of 24", 12000, 0, "8901003", "A1", "L77", "11/2027", 46, 9000),
    ("Cetirizine", "10 mg", "tablet", "Zyrtec", "Tablet", 200, 10, "8901004", "C1", "C09", "01/2027", 55, 1400),
    ("Hydrocortisone", "1%", "cream", "Dermacort", "Tube 15 g", 6000, 0, "8901005", "D4", "H31", "11/2026", 11, 4200),
    ("Ibuprofen", "400 mg", "tablet", "Brufen", "Tablet", 150, 10, "8901006", "B4", "I52", "06/2027", 8, 1000),
    ("Metformin", "500 mg", "tablet", "Glucophage", "Tablet", 250, 14, "8901007", "C3", "M40", "02/2028", 120, 2600),
    ("Metronidazole", "400 mg", "tablet", "Flagyl", "Tablet", 150, 10, "8901008", "C3", "M88", "09/2027", 70, 1000),
    ("Omeprazole", "20 mg", "capsule", "Losec", "Capsule", 300, 14, "8901009", "B5", "", "", 0, 0),
    ("Oral rehydration salts", "20.5 g", "sachet", "ORS", "Sachet", 800, 0, "8901010", "A3", "R02", "12/2027", 210, 500),
    ("Paracetamol", "500 mg", "tablet", "Panadol", "Tablet", 100, 10, "8901011", "A2", "P63", "05/2028", 340, 650),
    ("Salbutamol", "100 mcg", "inhaler", "Ventolin", "Inhaler", 18000, 0, "8901012", "D1", "S21", "07/2027", 14, 13500),
];

pub fn fill(app: &mut App) -> Result<()> {
    let setup =
        json!({"name": "Sunrise Pharmacy", "country": "UG", "currency": "UGX", "decimals": 0, "language": "en", "time_zone": "Africa/Kampala", "pin": "2468"});
    app.call("setup", &json!({"input": setup}))?;
    app.call("owner_unlock", &json!({"pin": "2468"}))?; // so these products are not "added by staff"
    let (mut lines, mut costs): (Vec<Value>, Vec<i64>) = (vec![], vec![]);
    for (name, strength, form, brand, base, price, strip, code, shelf, batch, expires, qty, cost) in PRODUCTS {
        let mut units = vec![json!({"name": base, "size": 1, "price": price})];
        if strip > 0 {
            units.push(json!({"name": "Strip", "size": strip, "price": price * strip}));
        }
        let input = json!({"id": null, "name": name, "strength": strength, "form": form, "brand": brand, "shelf": shelf,
            "low": if strip > 0 { strip * 10 } else { 5 }, "zero_rule": "warn", "units": units, "barcodes": [code]});
        let saved = app.call("save_product", &json!({"input": input}))?;
        if qty > 0 {
            lines.push(json!({"product_id": saved["id"], "unit": usize::from(strip > 0), "batch": batch, "expires": expires, "qty": qty}));
            costs.push(cost);
        }
    }
    let id = app.call("delivery_count", &json!({"input": {"id": null, "supplier": "Opening stock", "invoice": "", "lines": lines}}))?;
    app.call("owner_unlock", &json!({"pin": "2468"}))?;
    app.call("delivery_approve", &json!({"input": {"id": id, "stated": null, "costs": costs}}))?;
    app.call("owner_lock", &json!({}))?;
    Ok(())
}

/// A day of invented sales. Paracetamol sells most, then amoxicillin, and so on.
pub fn trade(app: &mut App, day: usize) -> Result<()> {
    let ranks = ["paracetamol", "amoxicillin 500", "oral", "cetirizine", "artemether", "metronidazole", "metformin", "ibuprofen"];
    let mut ids = vec![];
    for name in ranks {
        ids.push(app.call("search", &json!({"query": name, "limit": 1}))?[0].clone());
    }
    for n in 0..14 + day % 4 {
        let lines: Vec<Value> = ids
            .iter()
            .enumerate()
            .filter(|(rank, _)| n % (rank + 1) == 0 && (*rank < 7 || day > 6))
            .map(|(_, p)| json!({"product_id": p["id"], "unit": usize::from(p["units"][1].is_object()), "qty": 1}))
            .take(3)
            .collect();
        let mut pay =
            json!({"method": if n % 3 == 0 { "mobile" } else { "cash" }, "given": 1_000_000, "reference": if n % 3 == 0 { "MP20817735" } else { "" }});
        if n == 4 {
            pay["part"] = json!({"method": "mobile", "amount": 500, "reference": "MP20817736"});
        }
        let id = format!("00000000-0000-4000-8000-{:012}", day * 100 + n);
        app.call("sale_complete", &json!({"id": id, "cart": {"lines": lines, "percent": 0, "amount": 0}, "pay": pay}))?;
    }
    app.call("owner_unlock", &json!({"pin": "2468"}))?;
    let counted = app.call("cash_check", &json!({}))?["expected"].clone();
    app.call("day_close", &json!({"counted": counted, "leave": 0, "note": ""}))?;
    app.call("owner_lock", &json!({}))?;
    Ok(())
}
