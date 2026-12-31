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
fn guessing_the_pin_gets_slower_but_never_locks_the_owner_out() {
    let mut s = Shop::new();
    for left in (1..5).rev() {
        let e = s.app.call("owner_unlock", &json!({"pin": "0000"})).unwrap_err();
        assert_eq!((e.code.as_str(), e.about), ("pin_wrong", left.to_string()));
    }
    let minute = 60_000;
    let wait = |s: &mut Shop, pin: &str| s.app.call("owner_unlock", &json!({"pin": pin})).map_err(|e| (e.code, e.about));
    let must = |m: &str| Err(("pin_wait".to_string(), m.to_string()));
    assert_eq!(wait(&mut s, "0000"), must("1"));
    assert_eq!(wait(&mut s, PIN), must("1"), "even the right PIN");
    for next in ["5", "15", "60", "60"] {
        s.wait(60 * minute);
        assert_eq!(wait(&mut s, "0000"), must(next));
    }
    s.wait(-400 * DAY);
    assert_eq!(wait(&mut s, PIN), must("60"), "a changed clock does not make it shorter or endless");
    s.wait(400 * DAY);
    s.wait(60 * minute);
    s.ok("owner_unlock", json!({"pin": PIN}));
    s.lock();
    assert_eq!(wait(&mut s, "0000"), Err(("pin_wrong".into(), "4".into())), "the right PIN starts the counting again");
    for _ in 0..4 {
        let _ = wait(&mut s, "0000");
    }
    assert_eq!(wait(&mut s, PIN), must("1"));
    // The recovery code does not wait.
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

#[test]
fn an_owner_who_lost_the_paper_makes_a_new_recovery_code() {
    let mut s = Shop::new();
    assert_eq!(s.err("owner_new_code", json!({})), "owner_needed");
    s.owner();
    let new = s.ok("owner_new_code", json!({}));
    let old = s.recovery.clone();
    assert_eq!(s.err("owner_recover", json!({"code": old, "pin": "7391"})), "recovery_wrong");
    s.ok("owner_recover", json!({"code": new, "pin": "7391"}));
}

#[test]
fn a_new_pack_does_not_change_what_was_already_counted() {
    let mut s = Shop::new();
    let p = s.product("Zinc", "20 mg");
    let line = json!({"product_id": p, "unit": 2, "batch": "Z1", "expires": "05/2028", "qty": 3}); // 3 boxes of 100
    let id = s.ok("delivery_count", json!({"input": {"id": null, "supplier": "Medical Stores", "invoice": "", "lines": [line]}}));
    s.ok("hold", json!({"cart": {"lines": [{"key": 1, "product_id": p, "unit": 2, "size": 100, "qty": 1}], "percent": 0, "amount": 0}}));
    let change = |s: &mut Shop, units: serde_json::Value| {
        s.owner();
        s.ok("save_product", json!({"input": {"id": p, "name": "Zinc", "strength": "20 mg", "form": "tablet", "brand": "", "shelf": "A1", "low": 20, "zero_rule": "warn", "barcodes": [], "units": units}}));
    };
    let held = s.ok("held", json!({}))[0]["cart"].clone();
    change(
        &mut s,
        json!([{"name": "Tablet", "size": 1, "price": 100}, {"name": "Strip", "size": 10, "price": 1000}, {"name": "Half box", "size": 50, "price": 4500}, {"name": "Box", "size": 100, "price": 9000}]),
    );
    let quote = s.ok("sale_quote", json!({"cart": held}))["lines"][0].clone();
    assert_eq!((quote["unit"].as_i64(), quote["qty"].as_i64(), quote["sum"].as_i64()), (Some(3), Some(1), Some(9000)), "still one box");
    let shown = s.ok("deliveries", json!({}))[0]["lines"][0].clone();
    assert_eq!((shown["line"]["pack"].as_str(), shown["line"]["unit"].as_i64(), shown["sells_for"].as_i64()), (Some("Box"), Some(3), Some(9000)));

    // Now the box is gone altogether.
    change(&mut s, json!([{"name": "Tablet", "size": 1, "price": 100}]));
    let quote = s.ok("sale_quote", json!({"cart": held}))["lines"][0].clone();
    assert_eq!((quote["unit"].as_i64(), quote["qty"].as_i64(), quote["sum"].as_i64()), (Some(0), Some(100), Some(10_000)), "100 single tablets");
    assert_eq!(s.ok("deliveries", json!({}))[0]["lines"][0]["sells_for"], 10_000);
    s.owner();
    s.ok("delivery_approve", json!({"input": {"id": id, "stated": null, "costs": [6500]}}));
    assert_eq!(s.stock(&p), 300, "3 boxes of 100 are 300 tablets, whatever happened to the product");
}

#[test]
fn expired_stock_is_counted_apart_from_what_can_be_sold() {
    let mut s = Shop::new();
    let p = s.product("Hydrocortisone", "1%");
    s.receive(&p, "H1", "12/2026", 1, 1000);
    s.receive(&p, "H2", "05/2028", 2, 1000);
    let seen = |s: &mut Shop| {
        let p = s.ok("product", json!({"id": p}));
        (p["stock"].as_i64().unwrap(), p["expired_stock"].as_i64().unwrap())
    };
    assert_eq!(seen(&mut s), (300, 0));
    s.wait(3 * DAY); // January
    assert_eq!(seen(&mut s), (200, 100));
}

#[test]
fn a_wrong_expiry_date_or_batch_can_be_corrected() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 2, 6500);
    let sold = s.sell(&p, 1, 1);
    let batches = |s: &mut Shop| s.ok("stock_detail", json!({"id": p}))["batches"].clone();
    let b = batches(&mut s)[0]["id"].clone();
    let fix = |code: &str, expires: &str, b: &serde_json::Value| json!({"batch": b, "code": code, "expires": expires});
    assert_eq!(s.err("batch_correct", fix("P7", "05/2028", &b)), "owner_needed");
    s.owner();
    assert_eq!(s.err("batch_correct", fix("P7", "13/2028", &b)), "bad_expiry");
    assert_eq!(s.err("batch_correct", fix(" ", "05/2028", &b)), "line_incomplete");
    s.ok("batch_correct", fix("p7", "11/2026", &b));
    assert_eq!((batches(&mut s)[0]["code"].as_str(), batches(&mut s)[0]["expired"].as_bool()), (Some("P7"), Some(true)));
    let sale = json!({"id": id(), "cart": cart(&[(&p, 1, 1)]), "pay": cash(5000)});
    assert_eq!(s.err("sale_complete", sale), "expired", "it is blocked at once");
    let old = s.ok("receipts", json!({"query": sold["number"]}));
    assert!(old[0]["lines"][0]["batches"].as_str().unwrap().contains("P7"), "a recall finds the customer under the right number: {old}");

    // The right batch is there already: what is left joins it, and nothing is lost.
    s.receive(&p, "P9", "08/2028", 1, 6500);
    s.owner();
    s.ok("batch_correct", fix("P9", "08/2028", &b));
    let all = batches(&mut s);
    assert_eq!((all.as_array().unwrap().len(), all[0]["qty"].as_i64()), (1, Some(290)));
    s.owner();
    // Stock without a batch gets one.
    s.ok("count_apply", json!({"lines": [{"product_id": p, "qty": 300}], "reason": "Not sure"}));
    let unknown = batches(&mut s).as_array().unwrap().iter().find(|b| b["code"] == "").unwrap()["id"].clone();
    s.owner();
    s.ok("batch_correct", fix("P9", "08/2028", &unknown));
    assert_eq!(batches(&mut s)[0]["qty"], 300);
}

#[test]
fn a_product_is_retired_and_comes_back() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 1, 6500);
    let sold = s.sell(&p, 2, 1);
    let retire = |on: bool| json!({"id": p, "retired": on});
    assert_eq!(s.err("product_retire", retire(true)), "owner_needed");
    s.ok("hold", json!({"cart": cart(&[(&p, 0, 1)])}));
    s.owner();
    assert_eq!(s.err("product_retire", retire(true)), "still_in_use");
    let held = s.ok("held", json!({}))[0]["id"].clone();
    s.ok("resume", json!({"id": held}));
    s.receive(&p, "P2", "05/2028", 1, 6500);
    s.owner();
    assert_eq!(s.err("product_retire", retire(true)), "still_in_stock");
    s.ok("count_apply", json!({"lines": [{"product_id": p, "qty": 0}], "reason": "Not sure"}));
    s.ok("product_retire", retire(true));
    assert_eq!(s.ok("search", json!({"query": "", "limit": 9})), json!([]));
    assert_eq!(s.err("scan", json!({"code": "Paracetamol500mg"})), "unknown_barcode");
    assert_eq!(s.err("sale_quote", json!({"cart": cart(&[(&p, 0, 1)])})), "retired");
    assert_eq!(s.ok("receipts", json!({"query": sold["number"]}))[0]["lines"][0]["name"], "Paracetamol 500 mg", "old receipts stay");
    assert_eq!(s.ok("retired", json!({}))[0]["name"], "Paracetamol");

    let twin = s.product("Paracetamol", "500 mg");
    s.owner();
    assert_eq!(s.err("product_retire", retire(false)), "already_have");
    s.ok("product_retire", json!({"id": twin, "retired": true}));
    s.ok("product_retire", retire(false));
    assert_eq!(s.ok("search", json!({"query": "para", "limit": 9})).as_array().unwrap().len(), 1);
}

#[test]
fn a_sale_in_the_middle_of_a_count_is_not_a_mistake() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 1, 6500);
    let mark = s.ok("stock_mark", json!({}));
    // 100 were counted, then a customer bought a strip, then the count was finished.
    s.sell(&p, 1, 1);
    let compare =
        |s: &mut Shop, qty: i64, after: serde_json::Value| s.ok("count_compare", json!({"lines": [{"product_id": p, "qty": qty, "after": after}]}))[0].clone();
    let d = compare(&mut s, 100, mark.clone());
    assert_eq!((d["expected"].as_i64(), d["counted"].as_i64()), (Some(90), Some(90)), "nothing is wrong");
    assert_eq!(compare(&mut s, 98, mark.clone())["counted"], 88, "a real difference stays");
    s.owner();
    s.ok("count_apply", json!({"lines": [{"product_id": p, "qty": 98, "after": mark}], "reason": "Missing"}));
    assert_eq!(s.stock(&p), 88);
}

#[test]
fn a_cashier_closes_the_day_without_the_owner() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 10, 6500);
    s.sell(&p, 1, 3); // 3,000
    let first = id();
    let sent = json!({"id": first, "counted": 3000, "note": ""});
    assert_eq!(s.ok("cash_send", sent.clone()), json!(null), "it never says whether the count is right");
    s.ok("cash_send", sent); // pressed twice
    assert_eq!(s.ok("status", json!({}))["cash_waiting"], 1);
    assert_eq!(s.err("cash_waiting", json!({})), "owner_needed");

    // The next day: a sale, an expense, and 500 are missing.
    s.wait(DAY);
    s.sell(&p, 1, 2); // 2,000
    s.ok("cash_move", json!({"input": {"id": id(), "kind": "expense", "amount": 700, "note": "Soap"}}));
    let second = id();
    s.ok("cash_send", json!({"id": second, "counted": 3800, "note": "Wrong change"}));
    let soap = s.ok("cash_moves", json!({}));
    assert_eq!(soap, json!([]), "a counted line cannot be undone any more");
    s.sell(&p, 1, 1); // 1,000 after the count

    s.wait(DAY);
    s.owner();
    assert_eq!(s.err("cash_check", json!({})), "counts_waiting");
    assert_eq!(s.err("day_close", json!({"counted": 0, "leave": 0, "note": ""})), "counts_waiting");
    assert_eq!(s.ok("report_today", json!({}))["cash_waiting"], 2);
    let all = s.ok("cash_waiting", json!({}));
    let seen: Vec<_> = all.as_array().unwrap().iter().map(|c| (c["counted"].as_i64().unwrap(), c["check"]["expected"].as_i64().unwrap())).collect();
    assert_eq!(seen, [(3000, 3000), (3800, 4300)], "each day by itself");
    assert_eq!(all[1]["check"]["moves"][0]["note"], "Soap");
    assert_eq!(s.err("cash_approve", json!({"id": second, "note": ""})), "already_done", "in order");
    s.ok("cash_approve", json!({"id": first, "note": ""}));
    assert_eq!(s.err("cash_approve", json!({"id": first, "note": ""})), "already_done");
    s.ok("cash_approve", json!({"id": second, "note": ""}));

    let now = s.ok("cash_check", json!({}));
    assert_eq!((now["float_amount"].as_i64(), now["expected"].as_i64()), (Some(3800), Some(4800)), "the money stayed in the drawer");
    s.ok("cash_send", json!({"id": id(), "counted": 100, "note": ""}));
    s.owner();
    let last = s.ok("cash_waiting", json!({}))[0]["id"].clone();
    assert_eq!(s.err("cash_approve", json!({"id": last, "note": " "})), "reason_needed");
    s.ok("cash_approve", json!({"id": last, "note": "Taken home"}));
}

#[test]
fn the_owner_looks_at_prices_that_staff_typed() {
    let mut s = Shop::new();
    let cheap = s.product("Cheap", "1 mg");
    let new = |s: &mut Shop| {
        s.owner();
        s.ok("report_today", json!({}))["new_products"].clone()
    };
    let list = new(&mut s);
    assert_eq!((list[0]["name"].as_str(), list[0]["unit"].as_str(), list[0]["price"].as_i64()), (Some("Cheap 1 mg"), Some("Strip"), Some(1000)));
    s.lock();
    assert_eq!(s.err("products_checked", json!({"ids": []})), "owner_needed");
    s.owner();
    s.product("By the owner", "2 mg");
    assert_eq!(new(&mut s).as_array().unwrap().len(), 1);
    s.ok("products_checked", json!({"ids": [cheap]}));
    assert_eq!(new(&mut s), json!([]));
    s.lock();
    s.product("One", "");
    s.product("Two", "");
    assert_eq!(new(&mut s).as_array().unwrap().len(), 2);
    s.ok("products_checked", json!({"ids": []}));
    assert_eq!(new(&mut s), json!([]));
}

#[test]
fn every_sale_on_hold_can_be_found() {
    let mut s = Shop::new();
    let (a, b) = (s.product("Zinc", "20 mg"), s.product("Aspirin", "75 mg"));
    s.ok("hold", json!({"cart": cart(&[(&a, 1, 2), (&b, 1, 1)])}));
    s.wait(1000);
    s.ok("hold", json!({"cart": cart(&[(&b, 2, 1)])}));
    let held = s.ok("held", json!({}));
    assert_eq!((held[0]["first"].as_str(), held[0]["lines"].as_i64(), held[0]["total"].as_i64()), (Some("Aspirin 75 mg"), Some(1), Some(9000)));
    assert_eq!((held[1]["first"].as_str(), held[1]["lines"].as_i64(), held[1]["total"].as_i64()), (Some("Zinc 20 mg"), Some(2), Some(3000)));
    s.ok("held_drop", json!({"id": held[0]["id"]}));
    assert_eq!(s.ok("resume", json!({"id": held[1]["id"]}))["lines"].as_array().unwrap().len(), 2);
    assert_eq!(s.ok("held", json!({})), json!([]));
}
