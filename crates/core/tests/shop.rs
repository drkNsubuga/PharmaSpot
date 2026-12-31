mod common;
use common::*;
use serde_json::{Value, json};

#[test]
fn search_finds_medicines_the_way_people_type() {
    let mut s = Shop::new();
    for (n, d) in [
        ("Amoxicillin", "500 mg"),
        ("Amoxicillin", "250 mg"),
        ("Paracetamol", "500 mg"),
        ("Metformin", "500 mg"),
        ("Metronidazole", "400 mg"),
        ("Metformin", "1000 mg"),
    ] {
        s.product(n, d);
    }
    let mut names = |q: &str| -> Vec<String> {
        let hits = s.ok("search", json!({"query": q, "limit": 20}));
        hits.as_array().unwrap().iter().map(|p| format!("{} {}", p["name"].as_str().unwrap(), p["strength"].as_str().unwrap())).collect()
    };
    for q in ["amox 500", "500 amoxicillin", "amox500", "amoxicilin 500mg", "AMOX 500 tablet"] {
        assert_eq!(names(q), ["Amoxicillin 500 mg"], "for {q}");
    }
    assert_eq!(names("amox"), ["Amoxicillin 250 mg", "Amoxicillin 500 mg"], "lowest strength first");
    assert_eq!(names("metf"), ["Metformin 500 mg", "Metformin 1000 mg"], "1000 comes after 500");
    assert_eq!(names("met").len(), 3, "the screen must not choose for the cashier");
    assert!(names("insulin").is_empty());
}

#[test]
fn barcodes_keep_zeros_and_belong_to_one_product() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    let mut input = json!({"id": null, "name": "Zinc", "strength": "20 mg", "form": "tablet", "brand": "", "shelf": "", "low": 0,
        "zero_rule": "warn", "barcodes": ["0012345ABC"], "units": [{"name": "Tablet", "size": 1, "price": 50}]});
    s.ok("save_product", json!({"input": input}));
    assert_eq!(s.ok("scan", json!({"code": " 0012345ABC "}))["product"]["name"], "Zinc");
    assert_eq!(s.err("scan", json!({"code": "12345ABC"})), "unknown_barcode");
    input["name"] = json!("Copper");
    assert_eq!(s.err("save_product", json!({"input": input})), "barcode_used");
    input["name"] = json!("zinc");
    assert_eq!(s.err("save_product", json!({"input": input})), "already_have");
    input["id"] = json!(p);
    assert_eq!(s.err("save_product", json!({"input": input})), "owner_needed", "prices are protected");
}

#[test]
fn protected_commands_refuse_without_the_owner() {
    let mut s = Shop::new();
    let shop = s.ok("status", json!({}))["shop"].clone();
    for (name, args) in [
        ("report_today", json!({})),
        ("cash_check", json!({})),
        ("day_close", json!({"counted": 0, "leave": 0, "note": ""})),
        ("save_shop", json!({"shop": shop})),
        ("owner_change_pin", json!({"pin": "7391"})),
        ("delivery_approve", json!({"input": {"id": "x", "stated": null, "costs": []}})),
        ("delivery_recount", json!({"id": "x"})),
        ("count_apply", json!({"lines": [], "reason": ""})),
        ("refund", json!({"input": {"sale_id": "x", "lines": [], "reason": "wrong_item", "to_shelf": false}})),
    ] {
        assert_eq!(s.err(name, args), "owner_needed", "{name}");
    }
}

#[test]
fn the_pin_locks_after_five_tries_and_only_the_recovery_code_opens_it() {
    let mut s = Shop::new();
    for left in (1..5).rev() {
        let e = s.app.call("owner_unlock", &json!({"pin": "0000"})).unwrap_err();
        assert_eq!((e.code.as_str(), e.about), ("pin_wrong", left.to_string()));
    }
    assert_eq!(s.err("owner_unlock", json!({"pin": "0000"})), "pin_locked");
    assert_eq!(s.err("owner_unlock", json!({"pin": PIN})), "pin_locked", "even the right PIN");
    assert_eq!(s.err("owner_recover", json!({"code": "AAAA-BBBB-CCCC", "pin": "7391"})), "recovery_wrong");
    let code = s.recovery.to_lowercase().replace('-', " ");
    let next = s.ok("owner_recover", json!({"code": code, "pin": "7391"}));
    s.lock();
    s.ok("owner_unlock", json!({"pin": "7391"}));
    assert_ne!(next, json!(s.recovery), "each code works once");
    assert_eq!(s.err("owner_recover", json!({"code": s.recovery.clone(), "pin": "7391"})), "recovery_wrong");
}

#[test]
fn easy_pins_are_refused_and_the_owner_is_locked_out_after_a_minute() {
    let mut s = Shop::new();
    s.owner();
    for (pin, code) in [("1234", "pin_easy"), ("4321", "pin_easy"), ("7777", "pin_easy"), ("123", "pin_length"), ("12a4", "pin_length")] {
        assert_eq!(s.err("owner_change_pin", json!({"pin": pin})), code);
    }
    s.wait(59_000);
    s.ok("report_today", json!({}));
    s.wait(59_000);
    s.ok("report_today", json!({})); // still in use
    s.wait(60_000);
    assert_eq!(s.err("report_today", json!({})), "owner_needed");
}

fn count(s: &mut Shop, p: &str, exp: &str) -> Result<Value, String> {
    let line = json!({"product_id": p, "unit": 2, "batch": "b1", "expires": exp, "qty": 5, "cost": 1});
    s.app.call("delivery_count", &json!({"input": {"id": null, "supplier": "KMS", "invoice": "9", "lines": [line]}})).map_err(|e| e.code)
}

#[test]
fn a_delivery_is_not_in_stock_until_the_owner_approves() {
    let mut s = Shop::new();
    let p = s.product("Amoxicillin", "500 mg");
    assert_eq!(count(&mut s, &p, "11/2026"), Err("arrived_expired".into()));
    assert_eq!(count(&mut s, &p, "13/2027"), Err("bad_expiry".into()));
    let id = count(&mut s, &p, "09/2028").unwrap();
    assert_eq!(s.stock(&p), 0);
    s.receive(&p, "OLD", "01/2028", 1, 19500);
    let seen = s.ok("deliveries", json!({}));
    assert_eq!((seen[0]["lines"][0]["last_cost"].as_i64(), seen[0]["lines"][0]["line"]["cost"].as_i64()), (Some(0), Some(0)), "staff see no costs");
    s.owner();
    assert_eq!(s.ok("deliveries", json!({}))[0]["lines"][0]["last_cost"], 19500);
    let approve = json!({"input": {"id": id, "stated": 110000, "costs": [22000]}});
    s.ok("delivery_approve", approve.clone());
    assert_eq!(s.err("delivery_approve", approve), "already_done");
    assert_eq!(s.stock(&p), 600);
}

#[test]
fn a_count_corrects_stock_and_explains_itself() {
    let mut s = Shop::new();
    let p = s.product("Ibuprofen", "400 mg");
    s.receive(&p, "I1", "06/2027", 1, 9000);
    let counted = |n: i64| json!([{"product_id": p, "qty": n}]);
    assert_eq!(s.ok("count_compare", json!({"lines": counted(95)}))[0], json!({"product_id": p, "expected": 100, "counted": 95, "value": -500}));
    assert_eq!(s.stock(&p), 100, "comparing changes nothing");
    s.owner();
    assert_eq!(s.err("count_apply", json!({"lines": counted(95), "reason": " "})), "reason_needed");
    for n in [95, 0, 130] {
        s.ok("count_apply", json!({"lines": counted(n), "reason": "Damaged"}));
        assert_eq!(s.stock(&p), n);
    }
}

#[test]
fn a_count_settles_goods_sold_before_they_were_entered() {
    let mut s = Shop::new();
    let p = s.product("Omeprazole", "20 mg");
    s.sell(&p, 1, 2);
    s.receive(&p, "O1", "06/2028", 1, 8000);
    assert_eq!(s.stock(&p), 80);
    s.owner();
    s.ok("count_apply", json!({"lines": [{"product_id": p, "qty": 80}], "reason": ""}));
    let d = s.ok("stock_detail", json!({"id": p}));
    assert_eq!((d["product"]["alert"].as_str(), d["product"]["stock"].as_i64()), (Some(""), Some(80)));
}

#[test]
fn refunds_follow_the_receipt() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 1, 6500);
    let sale = s.sell(&p, 1, 3);
    let refund = |qty: i64, reason: &str, shelf: bool| json!({"input": {"sale_id": sale["id"], "reason": reason, "to_shelf": shelf, "lines": [{"line_id": sale["lines"][0]["id"], "qty": qty}]}});
    s.owner();
    assert_eq!(s.err("refund", refund(1, "", false)), "reason_needed");
    assert_eq!(s.err("refund", refund(1, "damaged", true)), "not_for_sale");
    assert_eq!(s.err("refund", refund(4, "wrong_item", false)), "too_many_back");
    assert_eq!(s.err("refund", refund(0, "wrong_item", false)), "nothing_back");
    assert_eq!(s.ok("refund", refund(1, "wrong_item", true))["total"], 1000);
    assert_eq!(s.stock(&p), 80);
    assert_eq!(s.ok("refund", refund(1, "damaged", false))["total"], 1000);
    assert_eq!(s.stock(&p), 80, "damaged medicine never returns to stock");
    assert_eq!(s.err("refund", refund(2, "wrong_item", false)), "too_many_back");
    let again = s.ok("receipts", json!({"query": "t1-000001"}));
    assert_eq!((again[0]["total"].as_i64(), again[0]["refunded"].as_i64()), (Some(3000), Some(2000)), "the sale itself never changes");
}

#[test]
fn cash_up_and_the_report_agree_with_the_day() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 10, 6500);
    s.sell(&p, 2, 1); // 9,000 in cash, cost 6,500
    s.ok("sale_complete", json!({"id": id(), "cart": cart(&[(&p, 1, 1)]), "pay": {"method": "mobile", "given": 0, "reference": "MP123456"}}));
    s.owner();
    let r = s.ok("report_today", json!({}));
    assert_eq!((r["sales"].as_i64(), r["profit"].as_i64(), r["customers"].as_i64()), (Some(10_000), Some(10_000 - 7150), Some(2)));
    assert_eq!(s.ok("cash_check", json!({}))["expected"], 9000);
    assert_eq!(s.err("day_close", json!({"counted": 8500, "leave": 1000, "note": ""})), "reason_needed");
    assert_eq!(s.ok("day_close", json!({"counted": 8500, "leave": 1000, "note": "Wrong change"})), 7500);
    s.wait(1000);
    s.sell(&p, 1, 1);
    assert_eq!(s.ok("cash_check", json!({}))["expected"], 2000);
}

#[test]
fn money_in_and_out_of_the_drawer_is_explained_at_the_cash_up() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 10, 6500);
    s.sell(&p, 2, 1); // 9,000 in cash
    let line = |kind: &str, amount: i64, note: &str| json!({"input": {"id": id(), "kind": kind, "amount": amount, "note": note}});

    // The cashier is alone: no PIN, but always a reason.
    assert_eq!(s.err("cash_move", line("expense", 1000, " ")), "reason_needed");
    assert_eq!(s.err("cash_move", line("expense", 0, "Soap")), "bad_request");
    assert_eq!(s.err("cash_move", line("expense", -500, "Soap")), "bad_request");
    assert_eq!(s.err("cash_move", line("gift", 500, "Soap")), "bad_request");
    let soap = line("expense", 1000, "Soap");
    s.ok("cash_move", soap.clone());
    s.ok("cash_move", soap.clone()); // pressed twice
    s.ok("cash_move", line("change", 5000, ""));
    let wrong = line("supplier", 7000, "Typed one zero too many");
    s.ok("cash_move", wrong.clone());
    s.ok("cash_undo", json!({"id": wrong["input"]["id"]}));
    assert_eq!(s.err("cash_undo", json!({"id": wrong["input"]["id"]})), "already_done");
    s.ok("cash_move", line("supplier", 700, ""));

    let list = s.ok("cash_moves", json!({}));
    let seen: Vec<_> = list.as_array().unwrap().iter().map(|m| (m["amount"].as_i64().unwrap(), m["undone"].as_bool().unwrap())).collect();
    assert_eq!(seen, [(-700, false), (-7000, true), (5000, false), (-1000, false)], "a mistake stays visible");
    assert!(s.app.execute_raw("DELETE FROM cash_move").is_err());
    assert!(s.app.execute_raw("UPDATE cash_move SET amount = -1").is_err());

    assert_eq!(s.err("cash_check", json!({})), "owner_needed", "a cashier never sees what should be there");
    s.owner();
    let c = s.ok("cash_check", json!({}));
    assert_eq!((c["cash_in"].as_i64(), c["cash_out"].as_i64(), c["expected"].as_i64()), (Some(5000), Some(1700), Some(12_300)));
    assert_eq!(s.ok("report_today", json!({}))["paid_out"], 1700);
    s.ok("day_close", json!({"counted": 12_300, "leave": 2000, "note": ""}));

    // The next day starts clean, and what was compared stays as it was.
    assert_eq!(s.ok("cash_moves", json!({})), json!([]));
    assert_eq!(s.err("cash_undo", json!({"id": soap["input"]["id"]})), "already_done");
    assert_eq!(s.ok("cash_check", json!({}))["expected"], 2000);
}
