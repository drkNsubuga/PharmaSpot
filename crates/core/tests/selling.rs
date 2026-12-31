mod common;
use common::*;
use serde_json::json;

#[test]
fn change_is_right_and_stock_goes_down() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 1, 6500);
    let r = s.ok("sale_complete", json!({"id": id(), "cart": cart(&[(&p, 1, 2)]), "pay": cash(5000)}));
    assert_eq!((r["total"].as_i64(), r["change"].as_i64(), r["number"].as_str()), (Some(2000), Some(3000), Some("T1-000001")));
    assert_eq!(s.stock(&p), 80);
}

#[test]
fn sending_a_sale_twice_charges_once() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 1, 6500);
    let args = json!({"id": id(), "cart": cart(&[(&p, 1, 1)]), "pay": cash(1000)});
    assert_eq!(s.ok("sale_complete", args.clone()), s.ok("sale_complete", args));
    assert_eq!((s.stock(&p), s.app.count("SELECT count(*) FROM sale").unwrap()), (90, 1));
}

#[test]
fn a_refused_sale_leaves_nothing_behind() {
    let mut s = Shop::new();
    let (ok, controlled) = (s.product("Paracetamol", "500 mg"), s.product_with("Morphine", "10 mg", "block"));
    s.receive(&ok, "P1", "05/2028", 1, 6500);
    let args = json!({"id": id(), "cart": cart(&[(&ok, 1, 1), (&controlled, 0, 1)]), "pay": cash(5000)});
    assert_eq!(s.err("sale_complete", args), "none_left");
    assert_eq!((s.stock(&ok), s.app.count("SELECT (SELECT count(*) FROM sale) + (SELECT count(*) FROM payment)").unwrap()), (100, 0));
}

#[test]
fn the_batch_that_expires_first_is_sold_first() {
    let mut s = Shop::new();
    let p = s.product("Cetirizine", "10 mg");
    s.receive(&p, "LATE", "06/2028", 1, 6000);
    s.receive(&p, "EARLY", "03/2027", 1, 6000);
    assert_eq!(s.ok("product", json!({"id": p}))["batch"], "EARLY");
    s.sell(&p, 1, 12); // 120 tablets: all of EARLY and 20 of LATE
    let d = s.ok("stock_detail", json!({"id": p}));
    assert_eq!((d["batches"][0]["code"].as_str(), d["batches"][0]["qty"].as_i64()), (Some("LATE"), Some(80)));
}

#[test]
fn medicine_can_be_sold_to_the_end_of_its_month_and_not_after() {
    let mut s = Shop::new();
    let p = s.product("Hydrocortisone", "1%");
    s.receive(&p, "H1", "12/2026", 1, 5000);
    s.wait(DAY); // 31 December
    s.sell(&p, 0, 1);
    s.wait(DAY); // 1 January
    let args = json!({"id": id(), "cart": cart(&[(&p, 0, 1)]), "pay": cash(100)});
    assert_eq!(s.err("sale_complete", args), "expired");
    assert_eq!(s.ok("product", json!({"id": p}))["alert"], "expired");
}

#[test]
fn a_wrong_count_does_not_stop_a_sale_and_asks_for_a_recount() {
    let mut s = Shop::new();
    let p = s.product("Omeprazole", "20 mg");
    s.sell(&p, 1, 2);
    let shown = s.ok("product", json!({"id": p}));
    assert_eq!((shown["stock"].as_i64(), shown["alert"].as_str()), (Some(-20), Some("recount")));
}

#[test]
fn discounts_above_the_limit_need_the_owner() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 1, 6500);
    let with = |percent: i64, amount: i64| json!({"lines": [{"product_id": p, "unit": 1, "qty": 3}], "percent": percent, "amount": amount});
    let args = |c| json!({"id": id(), "cart": c, "pay": cash(5000)});
    assert_eq!(s.ok("sale_complete", args(with(10, 0)))["total"], 2700);
    assert_eq!(s.ok("sale_complete", args(with(0, 300)))["total"], 2700);
    assert_eq!(s.err("sale_complete", args(with(11, 0))), "owner_needed");
    assert_eq!(s.err("sale_complete", args(with(0, 301))), "owner_needed");
    s.owner();
    assert_eq!(s.ok("sale_complete", args(with(50, 0)))["total"], 1500);
}

#[test]
fn payment_is_checked() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    let mut pay = |method: &str, given: i64, reference: &str| {
        s.err("sale_complete", json!({"id": id(), "cart": cart(&[(&p, 1, 1)]), "pay": {"method": method, "given": given, "reference": reference}}))
    };
    assert_eq!(pay("cash", 999, ""), "not_enough");
    assert_eq!(pay("mobile", 0, "12"), "reference_needed");
    assert_eq!(pay("cheque", 1000, ""), "bad_request");
}

#[test]
fn held_sales_come_back_once() {
    let mut s = Shop::new();
    let p = s.product("Omeprazole", "20 mg");
    s.ok("hold", json!({"cart": cart(&[(&p, 1, 1)])}));
    let held = s.ok("held", json!({}));
    let back = s.ok("resume", json!({"id": held[0]["id"]}));
    assert_eq!(back["lines"][0]["qty"], 1);
    assert_eq!(s.err("resume", json!({"id": held[0]["id"]})), "no_receipt");
}

#[test]
fn completed_sales_cannot_be_changed_even_in_the_database() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.sell(&p, 1, 1);
    for sql in [
        "UPDATE sale SET total = 1, discount = gross - 1",
        "DELETE FROM sale_line",
        "DELETE FROM payment",
        "DELETE FROM stock_movement",
        "UPDATE audit_log SET detail = ''",
    ] {
        assert!(s.app.execute_raw(sql).is_err(), "{sql} must be refused");
    }
}

#[test]
fn best_sellers_come_first_and_keep_their_place_all_day() {
    let mut shop = Shop::new();
    let (a, b, c) = (shop.product("Amoxicillin", "500 mg"), shop.product("Paracetamol", "500 mg"), shop.product("Zinc", "20 mg"));
    for p in [&a, &b, &c] {
        shop.receive(p, "B1", "2027-01", 5, 5000);
    }
    let order =
        |shop: &mut Shop| -> Vec<String> { shop.ok("popular", json!({})).as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().into()).collect() };
    shop.sell(&b, 1, 1);
    shop.sell(&b, 1, 1);
    shop.sell(&c, 1, 9);
    assert!(order(&mut shop).is_empty(), "the first day has no history yet");
    shop.wait(common::DAY);
    assert_eq!(order(&mut shop), [b.clone(), c.clone()], "how often, not how much");
    for _ in 0..5 {
        shop.sell(&a, 1, 1);
    }
    assert_eq!(order(&mut shop), [b.clone(), c.clone()], "nothing moves during the day");
    shop.wait(common::DAY);
    assert_eq!(order(&mut shop)[0], a);
    shop.wait(33 * common::DAY);
    assert!(order(&mut shop).is_empty(), "old sales no longer count, and expired medicine is never offered");
}
