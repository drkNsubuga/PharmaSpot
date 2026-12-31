//! VAT: inside the price, for each product by itself, and fixed at the moment of the sale.
mod common;
use common::*;
use serde_json::{Value, json};

/// Turns VAT on, or off with 0. Leaves the owner's pages open.
fn rate(s: &mut Shop, rate: i64) {
    let mut shop = s.ok("status", json!({}))["shop"].clone();
    shop["vat_rate"] = json!(rate);
    s.owner();
    s.ok("save_shop", json!({"shop": shop}));
}

fn mark(s: &mut Shop, products: &[&str], vat: bool) -> i64 {
    s.owner();
    s.ok("products_vat", json!({"ids": products, "vat": vat})).as_i64().unwrap()
}

/// Net, rate and VAT of every line, then the VAT of the receipt.
fn vat_of(r: &Value) -> (Vec<(i64, i64, i64)>, i64) {
    let n = |v: &Value| v.as_i64().unwrap();
    (r["lines"].as_array().unwrap().iter().map(|l| (n(&l["net"]), n(&l["vat_rate"]), n(&l["vat"]))).collect(), n(&r["vat"]))
}

fn give_back(s: &mut Shop, sale: &Value, line: usize, qty: i64) -> Value {
    s.owner();
    s.ok(
        "refund",
        json!({"input": {"sale_id": sale["id"], "reason": "wrong_item", "to_shelf": true, "lines": [{"line_id": sale["lines"][line]["id"], "qty": qty}]}}),
    )
}

#[test]
fn a_shop_without_vat_stays_as_it_was() {
    let mut s = Shop::new();
    let p = s.product("Soap", "100 g");
    assert_eq!(s.ok("status", json!({}))["shop"]["vat_rate"], 0);
    assert_eq!(vat_of(&s.sell(&p, 1, 1)), (vec![(1000, 0, 0)], 0));
    mark(&mut s, &[&p], true);
    assert_eq!(vat_of(&s.sell(&p, 1, 1)), (vec![(1000, 0, 0)], 0), "without a rate there is no VAT");
    s.owner();
    assert_eq!(s.ok("report_today", json!({}))["vat"], 0);
}

#[test]
fn vat_is_inside_the_price_and_only_of_marked_products() {
    let mut s = Shop::new();
    let (soap, pills) = (s.product("Soap", "100 g"), s.product("Paracetamol", "500 mg"));
    rate(&mut s, 1800);
    assert_eq!(vat_of(&s.sell(&soap, 1, 1)).1, 0, "every product is exempt until the owner says otherwise");
    assert_eq!(mark(&mut s, &[&soap], true), 1);
    let mut c = cart(&[(&soap, 1, 3), (&pills, 1, 2)]);
    c["percent"] = json!(10);
    let r = s.ok("sale_complete", json!({"id": id(), "cart": c, "pay": cash(5000)}));
    assert_eq!((&r["total"], &r["change"]), (&json!(4500), &json!(500)), "the customer pays the same as without VAT");
    assert_eq!(vat_of(&r), (vec![(2700, 1800, 412), (1800, 0, 0)], 412), "2,700 after the discount: 411.86");
}

#[test]
fn a_new_rate_never_changes_old_sales() {
    let mut s = Shop::new();
    let p = s.product("Soap", "100 g");
    rate(&mut s, 1650);
    mark(&mut s, &[&p], true);
    let old = s.sell(&p, 1, 1);
    assert_eq!(vat_of(&old), (vec![(1000, 1650, 142)], 142));
    rate(&mut s, 2000);
    mark(&mut s, &[&p], false);
    assert_eq!(vat_of(&s.sell(&p, 1, 1)).1, 0);
    mark(&mut s, &[&p], true);
    assert_eq!(vat_of(&s.sell(&p, 1, 1)), (vec![(1000, 2000, 167)], 167));
    rate(&mut s, 0);
    let all = s.ok("receipts", json!({"query": "T1-000001"}));
    assert_eq!(vat_of(&all[0]), vat_of(&old));
    assert_eq!(give_back(&mut s, &old, 0, 1)["receipt"]["refunded_vat"], 142, "the old VAT goes back, although VAT is off now");
    assert!(s.app.execute_raw("UPDATE sale_line SET vat = 0").is_err(), "not even in the database");
}

#[test]
fn refunds_give_back_exactly_the_vat_of_the_sale() {
    let mut s = Shop::new();
    let p = s.product("Soap", "100 g");
    rate(&mut s, 1800);
    mark(&mut s, &[&p], true);
    let r = s.sell(&p, 0, 7); // 700, and 106.78 of it is VAT
    assert_eq!(r["vat"], 107);
    let mut seen = vec![];
    for _ in 0..7 {
        seen.push(give_back(&mut s, &r, 0, 1)["receipt"]["refunded_vat"].as_i64().unwrap());
    }
    assert_eq!(seen, [15, 31, 46, 61, 76, 92, 107]);
    s.owner();
    let input = json!({"input": {"sale_id": r["id"], "reason": "wrong_item", "to_shelf": true, "lines": [{"line_id": r["lines"][0]["id"], "qty": 1}]}});
    assert_eq!(s.err("refund", input), "too_many_back");
}

#[test]
fn reports_take_vat_out_of_the_profit() {
    let mut s = Shop::new();
    let (soap, pills) = (s.product("Soap", "100 g"), s.product("Paracetamol", "500 mg"));
    s.receive(&soap, "S", "05/2028", 1, 5000); // 50 for one
    s.receive(&pills, "P", "05/2028", 1, 5000);
    rate(&mut s, 1800);
    mark(&mut s, &[&soap], true);
    let r = s.sell(&soap, 1, 2);
    s.sell(&pills, 1, 1);
    s.owner();
    let t = s.ok("report_today", json!({}));
    assert_eq!((&t["sales"], &t["vat"], &t["profit"]), (&json!(3000), &json!(305), &json!(3000 - 305 - 1500)));
    give_back(&mut s, &r, 0, 1);
    let t = s.ok("report_today", json!({}));
    assert_eq!((&t["sales"], &t["vat"], &t["profit"]), (&json!(2000), &json!(152), &json!(2000 - 152 - 1000)));
    s.wait(DAY);
    give_back(&mut s, &r, 0, 1);
    let t = s.ok("report_today", json!({}));
    assert_eq!((&t["sales"], &t["vat"]), (&json!(-1000), &json!(-152)), "a refund counts on its own day");
}

#[test]
fn the_margin_of_a_delivery_knows_about_vat() {
    let mut s = Shop::new();
    let p = s.product("Soap", "100 g");
    rate(&mut s, 1800);
    let line = json!({"product_id": p, "unit": 2, "batch": "S", "expires": "05/2028", "qty": 1});
    s.ok("delivery_count", json!({"input": {"id": null, "supplier": "Medical Stores", "invoice": "", "lines": [line]}}));
    assert_eq!(s.ok("deliveries", json!({}))[0]["lines"][0]["vat"], 0);
    mark(&mut s, &[&p], true);
    let shown = s.ok("deliveries", json!({}))[0]["lines"][0].clone();
    assert_eq!((&shown["sells_for"], &shown["vat"]), (&json!(9000), &json!(1373)));
}

#[test]
fn only_the_owner_decides_about_vat() {
    let mut s = Shop::new();
    let p = s.product("Soap", "100 g");
    let shop = s.ok("status", json!({}))["shop"].clone();
    assert_eq!(s.err("save_shop", json!({"shop": shop})), "owner_needed");
    assert_eq!(s.err("products_vat", json!({"ids": [p], "vat": true})), "owner_needed");
    let new = |id: Value, vat: Value| {
        json!({"input": {"id": id, "name": "Cream", "strength": "", "form": "cream", "brand": "", "shelf": "", "low": 0, "zero_rule": "warn", "barcodes": [], "vat": vat,
            "units": [{"name": "Tube", "size": 1, "price": 100}]}})
    };
    assert_eq!(s.err("save_product", new(json!(null), json!(true))), "owner_needed", "staff cannot add a product with VAT");
    let cream = s.ok("save_product", new(json!(null), json!(false)));
    assert_eq!(cream["vat"], false);
    s.owner();
    assert_eq!(s.ok("save_product", new(cream["id"].clone(), json!(true)))["vat"], true);
    assert_eq!(s.ok("save_product", new(cream["id"].clone(), json!(null)))["vat"], true, "a screen that does not know VAT keeps it");
}

#[test]
fn a_wrong_rate_is_refused() {
    let mut s = Shop::new();
    let mut shop = s.ok("status", json!({}))["shop"].clone();
    s.owner();
    for wrong in [-1, 5001, 180_000] {
        shop["vat_rate"] = json!(wrong);
        assert_eq!(s.err("save_shop", json!({"shop": shop})), "vat_rate_wrong");
    }
    shop["vat_rate"] = json!(16.5);
    assert_eq!(s.err("save_shop", json!({"shop": shop})), "bad_request", "whole numbers only");
    assert_eq!(s.ok("status", json!({}))["shop"]["vat_rate"], 0);
}

#[test]
fn many_products_are_marked_together_or_not_at_all_and_it_is_written_down() {
    let mut s = Shop::new();
    let (a, b) = (s.product("Soap", "100 g"), s.product("Cream", "50 ml"));
    s.owner();
    assert_eq!(s.err("products_vat", json!({"ids": [a, "nobody"], "vat": true})), "no_product");
    assert_eq!(s.ok("product", json!({"id": a}))["vat"], false, "nothing happened");
    assert_eq!(mark(&mut s, &[&a, &b, &a], true), 2, "twice is once");
    assert_eq!(mark(&mut s, &[&a], true), 0);
    assert_eq!(mark(&mut s, &[&a], false), 1);
    rate(&mut s, 1650);
    rate(&mut s, 1650);
    let count = |sql: &str| s.app.count(&format!("SELECT count(*) FROM audit_log WHERE {sql}")).unwrap();
    assert_eq!(count("action = 'product_vat' AND detail IN ('Soap 100 g', 'Cream 50 ml')"), 2);
    assert_eq!(count("action IN ('product_vat', 'product_exempt')"), 3);
    assert_eq!((count("action = 'vat_rate' AND detail = '16.50%'"), count("action = 'vat_rate'")), (1, 1), "only a real change");
}

/// A shop as version 9 left it: a sale of three, one of them already returned.
#[test]
fn a_shop_from_before_vat_keeps_its_sales() {
    let folder = std::env::temp_dir().join(format!("pharmaspot-vat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("shop.db");
    let old = rusqlite::Connection::open(&path).unwrap();
    for step in [
        include_str!("../src/schema.sql"),
        include_str!("../src/migration-2.sql"),
        include_str!("../src/migration-3.sql"),
        include_str!("../src/migration-4.sql"),
        include_str!("../src/migration-5.sql"),
        include_str!("../src/migration-6.sql"),
        include_str!("../src/migration-7.sql"),
        include_str!("../src/migration-8.sql"),
        include_str!("../src/migration-9.sql"),
        "INSERT INTO product (id, name, strength, form, brand, shelf, low, zero_rule, created_at) VALUES ('P', 'Soap', '', 'other', '', '', 0, 'warn', 1);
         INSERT INTO product_unit VALUES ('P', 0, 'Piece', 1, 1000);
         INSERT INTO sale (id, number, at, gross, discount, total) VALUES ('S', 1, 5, 3000, 0, 3000);
         INSERT INTO sale_line VALUES ('L', 'S', 0, 'P', 'Soap', 'Piece', 1, 3, 1000, 3000, 1500);
         INSERT INTO payment VALUES ('M', 'S', 'cash', 3000, 3000, '');
         INSERT INTO refund VALUES ('R', 'S', 6, 1000, 'damaged', 0, 'cash');
         INSERT INTO refund_line VALUES ('R', 'L', 1, 1000, 0);
         PRAGMA user_version = 9;",
    ] {
        old.execute_batch(step).unwrap();
    }
    drop(old);
    let mut app = pharmaspot_core::App::open(&path).unwrap();
    let mut call = |name: &str, args: Value| app.call(name, &args).unwrap_or_else(|e| panic!("{name}: {e}"));
    let setup = json!({"name": "Old Shop", "country": "UG", "currency": "UGX", "decimals": 0, "language": "en", "time_zone": "Africa/Kampala", "pin": PIN});
    call("setup", json!({"input": setup}));
    call("owner_unlock", json!({"pin": PIN}));
    assert_eq!(call("product", json!({"id": "P"}))["vat"], false);
    let mut shop = call("status", json!({}))["shop"].clone();
    shop["vat_rate"] = json!(1800);
    call("save_shop", json!({"shop": shop}));
    call("products_vat", json!({"ids": ["P"], "vat": true}));
    let old = call("receipts", json!({"query": ""}))[0].clone();
    assert_eq!((vat_of(&old), &old["refunded"], &old["refunded_vat"]), ((vec![(3000, 0, 0)], 0), &json!(1000), &json!(0)));
    let back = call("refund", json!({"input": {"sale_id": "S", "reason": "wrong_item", "to_shelf": true, "lines": [{"line_id": "L", "qty": 2}]}}));
    assert_eq!((&back["total"], &back["receipt"]["refunded_vat"]), (&json!(2000), &json!(0)), "no VAT was in it, so none goes back");
    let new = call("sale_complete", json!({"id": id(), "cart": cart(&[("P", 0, 1)]), "pay": cash(1000)}));
    assert_eq!(new["vat"], 153);

    // The settings of version 9 had no rate at all.
    app.execute_raw("UPDATE setting SET value = json_remove(value, '$.vat_rate') WHERE key = 'shop'").unwrap();
    assert_eq!(app.call("status", &json!({})).unwrap()["shop"]["vat_rate"], 0);
    drop(app);
    std::fs::remove_dir_all(folder).unwrap();
}
