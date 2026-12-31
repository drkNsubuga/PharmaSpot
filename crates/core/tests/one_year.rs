//! A shop with a year of sales must feel like a new one. Run with `--release` for real speed.
mod common;
use common::{Shop, cart, cash, id};
use serde_json::{Value, json};
use std::time::Instant;

const SALES: i64 = 110_000; // 300 a day

#[test]
fn a_year_of_sales_stays_fast() {
    let mut shop = Shop::new();
    let product = shop.product("Paracetamol", "500 mg");
    shop.receive(&product, "B1", "2028-06", 500, 5000);
    let batch = "(SELECT id FROM batch LIMIT 1)";
    let step = 365 * common::DAY / SALES;
    let first = common::START - 365 * common::DAY;
    let numbers = format!("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {SALES})");
    for sql in [
        format!("INSERT INTO sale (id, number, at, gross, discount, total) {numbers} SELECT 'S' || i, i, {first} + i * {step}, 1000, 0, 1000 FROM n"),
        format!(
            "INSERT INTO sale_line (id, sale_id, pos, product_id, name, unit, unit_size, qty, price, net, cost) {numbers} SELECT 'L' || i, 'S' || i, 0, '{product}', 'Paracetamol 500 mg', 'Strip', 10, 1, 1000, 1000, 500 FROM n"
        ),
        format!("INSERT INTO payment {numbers} SELECT 'P' || i, 'S' || i, 'cash', 1000, 1000, '' FROM n"),
        format!(
            "INSERT INTO stock_movement (product_id, batch_id, qty, kind, ref, at) {numbers} SELECT '{product}', {batch}, -10, 'sale', 'L' || i, {first} + i * {step} FROM n"
        ),
        format!(
            "INSERT INTO refund {numbers} SELECT 'R' || i, 'S' || (i * 50), {first} + i * 50 * {step}, 1000, 'wrong', 0, 'cash' FROM n WHERE i <= {SALES} / 50"
        ),
        format!(
            "INSERT INTO refund_line (refund_id, sale_line_id, qty, amount, cost) {numbers} SELECT 'R' || i, 'L' || (i * 50), 1, 1000, 500 FROM n WHERE i <= {SALES} / 50"
        ),
        format!(
            "INSERT INTO day_close (id, at, float_amount, expected, counted, note, sale_to, refund_to) VALUES ('D', {}, 0, 0, 0, '', {}, {})",
            common::START - common::DAY,
            SALES - SALES / 365,
            (SALES - SALES / 365) / 50
        ),
    ] {
        shop.app.execute_raw(&sql).unwrap();
    }
    shop.owner();
    let sale = json!({"id": id(), "cart": cart(&[(&product, 1, 1)]), "pay": cash(1000)});
    let year = json!({"period": "dates", "from": "2025-12-30", "to": "2026-12-30", "after": null});
    let jobs: [(&str, Value); 13] = [
        ("sale_complete", sale),
        ("popular", json!({})),
        ("receipts", json!({"query": ""})),
        ("receipts", json!({"query": "T1-054321"})),
        ("receipts", json!({"query": "nothing like this"})),
        ("receipts", json!({"query": "paracetmol"})),
        ("stock_detail", json!({"id": product})),
        ("cash_check", json!({})),
        ("report_today", json!({})),
        ("past_totals", year.clone()),
        ("past_sales", year),
        ("past_cash_ups", json!({"after": null})),
        ("past_changes", json!({"kind": "shop", "after": null})),
    ];
    let mut slow = vec![];
    for (name, args) in jobs {
        let t = Instant::now();
        shop.ok(name, args.clone());
        let ms = t.elapsed().as_millis();
        println!("{name}: {ms} ms");
        if ms > if cfg!(debug_assertions) { 1500 } else { 100 } {
            slow.push(name);
        }
    }
    assert!(slow.is_empty(), "too slow: {slow:?}");
}
