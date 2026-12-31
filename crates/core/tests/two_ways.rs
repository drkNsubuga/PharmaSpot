//! One sale paid in two ways. No list and no total may count it twice, and no more goes back by a method than came in.
mod common;
use common::{Shop, cart, cash, id};
use serde_json::{Value, json};

fn shop() -> (Shop, String) {
    let mut s = Shop::new(); // Wednesday 30 December 2026, 09:00
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P63", "05/2028", 9, 5000);
    (s, p)
}

fn pay(given: i64, method: &str, amount: i64) -> Value {
    json!({"method": "cash", "given": given, "reference": "", "part": {"method": method, "amount": amount, "reference": "MP24817735"}})
}

/// Strips at 1,000.
fn sell(s: &mut Shop, p: &str, qty: i64, pay: Value) -> Result<Value, String> {
    s.app.call("sale_complete", &json!({"id": id(), "cart": cart(&[(p, 1, qty)]), "pay": pay})).map_err(|e| e.code)
}

fn back(s: &mut Shop, sale: &Value, qty: i64, ways: Value) -> Result<Value, String> {
    s.owner();
    let lines = json!([{"line_id": sale["lines"][0]["id"], "qty": qty}]);
    let input = json!({"sale_id": sale["id"], "reason": "wrong_item", "to_shelf": true, "lines": lines, "ways": ways});
    s.app.call("refund", &json!({"input": input})).map_err(|e| e.code)
}

fn way(method: &str, amount: i64) -> Value {
    json!({"method": method, "amount": amount})
}

/// What the report, the history and the drawer say about today: by method, and the cash that should be there.
fn day(s: &mut Shop) -> (Value, i64) {
    s.owner();
    let report = s.ok("report_today", json!({}));
    let past = s.ok("past_totals", json!({"period": "today", "from": "", "to": ""}));
    for same in ["sales", "customers", "paid", "vat"] {
        assert_eq!(report[same], past[same], "{same}");
    }
    let rows = s.ok("past_sales", json!({"from": "2026-12-30", "to": "2026-12-30", "after": null}))["rows"].clone();
    let listed: i64 = rows.as_array().unwrap().iter().map(|r| r["amount"].as_i64().unwrap()).sum();
    assert_eq!(listed, report["sales"].as_i64().unwrap(), "the list adds up to the total");
    let paid: serde_json::Map<String, Value> =
        report["paid"].as_array().unwrap().iter().map(|p| (p["method"].as_str().unwrap().into(), p["amount"].clone())).collect();
    assert_eq!(paid.values().map(|v| v.as_i64().unwrap()).sum::<i64>(), listed, "the ways of paying add up to the total");
    let drawer = s.ok("cash_check", json!({}))["expected"].as_i64().unwrap();
    assert_eq!(drawer, paid.get("cash").map_or(0, |v| v.as_i64().unwrap()), "the drawer has the cash part and nothing else");
    (Value::Object(paid), drawer)
}

#[test]
fn a_sale_in_two_ways_counts_once_everywhere() {
    let (mut s, p) = shop();
    let r = sell(&mut s, &p, 5, pay(5000, "mobile", 2000)).unwrap();
    assert_eq!((&r["total"], &r["change"]), (&json!(5000), &json!(2000)), "change is counted from the cash part");
    let part = |method: &str, amount: i64, given: i64, reference: &str| json!({"method": method, "amount": amount, "given": given, "reference": reference, "returned": 0});
    assert_eq!(r["paid"], json!([part("cash", 3000, 3000 + 2000, ""), part("mobile", 2000, 2000, "MP24817735")]));
    s.sell(&p, 1, 1);
    assert_eq!(day(&mut s), (json!({"cash": 4000, "mobile": 2000}), 4000));

    s.owner();
    let t = s.ok("report_today", json!({}));
    assert_eq!((&t["sales"], &t["customers"], &t["best"][0]["total"], &t["best"][0]["sales"]), (&json!(6000), &json!(2), &json!(6000), &json!(2)));
    let rows = s.ok("past_sales", json!({"from": "2026-12-30", "to": "2026-12-30", "after": null}))["rows"].clone();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!((&rows[1]["amount"], &rows[1]["methods"]), (&json!(5000), &json!(["cash", "mobile"])));
    assert_eq!(s.ok("receipts", json!({"query": ""})).as_array().unwrap().len(), 2);
    assert_eq!(s.ok("receipts", json!({"query": "5000"})).as_array().unwrap().len(), 1);
    assert_eq!(s.ok("receipts", json!({"query": "paracetamol"})).as_array().unwrap().len(), 2);

    // A recall counts tablets, and must not find 100 where 50 were sold.
    let recall = s.ok("recall", json!({"product": p, "code": "P63"}));
    let found: Vec<_> = recall["sales"].as_array().unwrap().iter().map(|x| (x["qty"].as_i64().unwrap(), x["reference"].as_str().unwrap())).collect();
    assert_eq!(found, [(10, ""), (50, "MP24817735")]);
}

#[test]
fn both_parts_must_make_sense() {
    let (mut s, p) = shop();
    for (what, paid, code) in [
        ("nothing", pay(5000, "mobile", 0), "bad_request"),
        ("less than nothing", pay(9000, "mobile", -1000), "bad_request"),
        ("everything", pay(5000, "mobile", 5000), "bad_request"),
        ("too much", pay(5000, "mobile", 6000), "bad_request"),
        ("cash twice", pay(5000, "cash", 2000), "bad_request"),
        ("an unknown way", pay(5000, "cheque", 2000), "bad_request"),
        ("too little cash", pay(2999, "mobile", 2000), "not_enough"),
        ("card twice", json!({"method": "card", "given": 0, "reference": "", "part": {"method": "card", "amount": 2000, "reference": ""}}), "bad_request"),
        ("cash second", json!({"method": "card", "given": 0, "reference": "", "part": {"method": "cash", "amount": 2000, "reference": ""}}), "bad_request"),
        (
            "no transaction ID",
            json!({"method": "cash", "given": 5000, "reference": "MP24817735", "part": {"method": "mobile", "amount": 2000, "reference": " 1 "}}),
            "reference_needed",
        ),
        (
            "no transaction ID first",
            json!({"method": "mobile", "given": 0, "reference": "", "part": {"method": "card", "amount": 2000, "reference": "MP24817735"}}),
            "reference_needed",
        ),
    ] {
        assert_eq!(sell(&mut s, &p, 5, paid).unwrap_err(), code, "{what}");
    }
    assert_eq!((s.app.count("SELECT count(*) FROM sale").unwrap(), s.app.count("SELECT count(*) FROM payment").unwrap(), s.stock(&p)), (0, 0, 900));
    let r = sell(&mut s, &p, 5, json!({"method": "mobile", "given": 90_000, "reference": "MP1234", "part": {"method": "card", "amount": 1, "reference": ""}}))
        .unwrap();
    assert_eq!((&r["change"], &r["paid"][0]["given"], &r["paid"][1]["given"]), (&json!(0), &json!(4999), &json!(1)), "only cash has change");
}

#[test]
fn sent_twice_is_paid_once() {
    let (mut s, p) = shop();
    let args = json!({"id": id(), "cart": cart(&[(&p, 1, 5)]), "pay": pay(3000, "mobile", 2000)});
    let first = s.ok("sale_complete", args.clone());
    assert_eq!(s.ok("sale_complete", args.clone()), first);
    let mut other = args;
    other["pay"] = cash(5000);
    assert_eq!(s.ok("sale_complete", other), first, "also when the cashier changed the way of paying before the second try");
    assert_eq!((s.app.count("SELECT count(*) FROM payment").unwrap(), s.stock(&p)), (2, 850));
}

#[test]
fn the_person_chooses_how_the_money_goes_back() {
    let (mut s, p) = shop();
    let sale = sell(&mut s, &p, 5, pay(3000, "mobile", 2000)).unwrap();
    for (what, qty, ways, code) in [
        ("more cash than was paid", 4, json!([way("cash", 4000)]), "too_much_way"),
        ("more mobile money than was paid", 3, json!([way("cash", 500), way("mobile", 2500)]), "too_much_way"),
        ("a way nobody paid", 1, json!([way("card", 1000)]), "too_much_way"),
        ("less than the refund", 2, json!([way("cash", 1000), way("mobile", 999)]), "bad_request"),
        ("more than the refund", 2, json!([way("cash", 1500), way("mobile", 501)]), "bad_request"),
        ("below zero", 2, json!([way("cash", 2500), way("mobile", -500)]), "bad_request"),
        ("the same way twice", 4, json!([way("cash", 2000), way("cash", 2000)]), "bad_request"),
    ] {
        assert_eq!(back(&mut s, &sale, qty, ways).unwrap_err(), code, "{what}");
    }
    assert_eq!(s.app.count("SELECT count(*) FROM refund").unwrap(), 0, "nothing was written");

    let done = back(&mut s, &sale, 2, json!([way("mobile", 1500), way("cash", 500)])).unwrap();
    assert_eq!((&done["total"], &done["ways"]), (&json!(2000), &json!([way("mobile", 1500), way("cash", 500)])));
    let returned: Vec<_> = done["receipt"]["paid"].as_array().unwrap().iter().map(|p| p["returned"].as_i64().unwrap()).collect();
    assert_eq!((returned, &done["receipt"]["refunded"], &done["receipt"]["lines"][0]["returned"]), (vec![500, 1500], &json!(2000), &json!(2)));
    assert_eq!(day(&mut s), (json!({"cash": 2500, "mobile": 500}), 2500));
    assert_eq!(back(&mut s, &sale, 1, json!([way("mobile", 1000)])).unwrap_err(), "too_much_way", "500 of it is left");

    // One refund is one row in History, however the money went back.
    s.owner();
    let rows = s.ok("past_sales", json!({"from": "2026-12-30", "to": "2026-12-30", "after": null}))["rows"].clone();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(
        (&rows[0]["amount"], &rows[0]["methods"], &rows[0]["first"], &rows[0]["lines"]),
        (&json!(-2000), &json!(["mobile", "cash"]), &json!("Paracetamol 500 mg"), &json!(1))
    );
    let one = s.ok("past_sale", json!({"id": sale["id"]}));
    assert_eq!(one["refunds"].as_array().unwrap().len(), 1);
    let refund = &one["refunds"][0];
    assert_eq!((&refund["total"], &refund["ways"], &refund["lines"][0]["amount"]), (&json!(2000), &done["ways"], &json!(2000)));
    let audit = s.ok("past_changes", json!({"kind": "money", "after": null}))["rows"].clone();
    assert_eq!((audit.as_array().unwrap().len(), &audit[0]["amount"]), (1, &json!(2000)));

    // The rest: nobody chose, and everything goes back exactly as it came.
    let rest = back(&mut s, &sale, 3, json!([])).unwrap();
    assert_eq!(rest["ways"], json!([way("cash", 2500), way("mobile", 500)]));
    assert_eq!(day(&mut s), (json!({"cash": 0, "mobile": 0}), 0));
    assert_eq!(s.stock(&p), 900);
}

#[test]
fn a_refund_in_two_ways_belongs_to_one_cash_up() {
    let (mut s, p) = shop();
    let sale = sell(&mut s, &p, 5, pay(3000, "card", 2000)).unwrap();
    s.owner();
    assert_eq!(s.ok("day_close", json!({"counted": 3000, "leave": 3000, "note": ""})), 0);
    back(&mut s, &sale, 5, json!([])).unwrap();
    s.owner();
    let check = s.ok("cash_check", json!({}));
    assert_eq!((&check["sales"], &check["refunds"], &check["expected"]), (&json!(0), &json!(3000), &json!(0)));
    s.ok("day_close", json!({"counted": 0, "leave": 0, "note": ""}));
    let days = s.ok("past_cash_ups", json!({"after": null}))["rows"].clone();
    let seen: Vec<_> = days.as_array().unwrap().iter().map(|d| (d["check"]["sales"].as_i64().unwrap(), d["check"]["refunds"].as_i64().unwrap())).collect();
    assert_eq!(seen, [(0, 3000), (3000, 0)]);
}

#[test]
fn refunds_of_one_moment_come_in_pages_without_losing_the_second_part() {
    let (mut s, p) = shop();
    for _ in 0..30 {
        let sale = sell(&mut s, &p, 2, pay(1000, "mobile", 1000)).unwrap();
        back(&mut s, &sale, 2, json!([])).unwrap();
    }
    let (mut rows, mut after) = (vec![], Value::Null);
    loop {
        s.owner();
        let page = s.ok("past_sales", json!({"from": "2026-12-30", "to": "2026-12-30", "after": after}));
        rows.extend(page["rows"].as_array().unwrap().clone());
        after = page["next"].clone();
        if after.is_null() {
            break;
        }
    }
    assert_eq!(rows.len(), 60);
    assert!(rows.iter().all(|r| r["amount"] == if r["refund"] == true { -2000 } else { 2000 } && r["methods"] == json!(["cash", "mobile"])));
}
