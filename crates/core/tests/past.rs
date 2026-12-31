//! Looking back. Every figure must be the same one that the owner saw on that day.
mod common;
use common::{DAY, Shop, cart, cash, id};
use serde_json::{Value, json};

const HOUR: i64 = 3_600_000;

fn shop() -> (Shop, String) {
    let mut s = Shop::new(); // Wednesday 30 December 2026, 09:00
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P63", "05/2028", 9, 5000);
    (s, p)
}

fn totals(s: &mut Shop, period: &str, from: &str, to: &str) -> Value {
    s.owner();
    s.ok("past_totals", json!({"period": period, "from": from, "to": to}))
}

fn list(s: &mut Shop, from: &str, to: &str) -> Vec<Value> {
    let (mut all, mut after) = (vec![], Value::Null);
    loop {
        s.owner();
        let page = s.ok("past_sales", json!({"from": from, "to": to, "after": after}));
        all.extend(page["rows"].as_array().unwrap().clone());
        after = page["next"].clone();
        if after.is_null() {
            return all;
        }
    }
}

fn changes(s: &mut Shop, kind: &str) -> Vec<Value> {
    s.owner();
    s.ok("past_changes", json!({"kind": kind, "after": null}))["rows"].as_array().unwrap().clone()
}

fn back(s: &mut Shop, sale: &Value, qty: i64, reason: &str, to_shelf: bool) {
    s.owner();
    let lines = json!([{"line_id": sale["lines"][0]["id"], "qty": qty}]);
    s.ok("refund", json!({"input": {"sale_id": sale["id"], "reason": reason, "to_shelf": to_shelf, "lines": lines}}));
}

#[test]
fn a_day_agrees_with_the_report_and_the_cash_up() {
    let (mut s, p) = shop();
    let first = s.sell(&p, 1, 3);
    s.sell(&p, 2, 1);
    let mut cheaper = cart(&[(&p, 1, 2), (&p, 0, 5)]);
    cheaper["percent"] = json!(10);
    s.ok("sale_complete", json!({"id": id(), "cart": cheaper, "pay": {"method": "mobile", "given": 0, "reference": "MP24817735"}}));
    s.wait(HOUR);
    back(&mut s, &first, 1, "wrong_item", true);

    let t = totals(&mut s, "today", "", "");
    assert_eq!((&t["gross"], &t["discounts"], &t["refunds"], &t["sales"]), (&json!(14_500), &json!(250), &json!(1000), &json!(13_250)));
    let report = s.ok("report_today", json!({}));
    for same in ["sales", "customers", "paid"] {
        assert_eq!(t[same], report[same], "{same}");
    }
    let rows = list(&mut s, "2026-12-30", "2026-12-30");
    assert_eq!(rows.iter().map(|r| r["amount"].as_i64().unwrap()).sum::<i64>(), 13_250, "the list adds up to the total");
    assert_eq!((&rows[0]["refund"], &rows[0]["amount"], &rows[0]["number"]), (&json!(true), &json!(-1000), &json!("T1-000001")));
    assert_eq!((&rows[3]["refunded"], &rows[3]["lines"], &rows[3]["first"]), (&json!(1000), &json!(1), &json!("Paracetamol 500 mg")));

    s.owner();
    let check = s.ok("cash_check", json!({}));
    let cash = t["paid"].as_array().unwrap().iter().find(|m| m["method"] == "cash").unwrap()["amount"].as_i64().unwrap();
    assert_eq!(check["sales"].as_i64().unwrap() - check["refunds"].as_i64().unwrap(), cash);
}

#[test]
fn the_day_ends_at_midnight_in_the_shop() {
    let (mut s, p) = shop();
    s.wait(15 * HOUR - 1); // the last moment of 30 December in Kampala, 20:59 UTC
    s.sell(&p, 1, 1);
    assert_eq!(totals(&mut s, "today", "", "")["sales"], 1000);
    s.wait(1);
    s.sell(&p, 1, 2);
    assert_eq!(totals(&mut s, "today", "", "")["sales"], 2000);
    assert_eq!(totals(&mut s, "yesterday", "", "")["sales"], 1000);
    assert_eq!(list(&mut s, "2026-12-30", "2026-12-30").len(), 1);
    assert_eq!(list(&mut s, "2026-12-31", "2026-12-31")[0]["amount"], 2000);
    assert_eq!(totals(&mut s, "dates", "2026-12-30", "2026-12-30")["sales"], 1000);

    // Into the next month and year: the week goes on, the month begins again.
    s.wait(DAY); // Friday 1 January, 00:00
    let sold = s.sell(&p, 1, 4);
    let week = totals(&mut s, "week", "", "");
    assert_eq!((&week["from"], &week["to"], &week["sales"]), (&json!("2026-12-28"), &json!("2027-01-01"), &json!(7000)));
    let month = totals(&mut s, "month", "", "");
    assert_eq!((&month["from"], &month["sales"], &month["customers"]), (&json!("2027-01-01"), &json!(4000), &json!(1)));
    let both = totals(&mut s, "dates", "2026-12-31", "2027-01-01");
    assert_eq!((&both["sales"], both["to_at"].as_i64().unwrap() - both["from_at"].as_i64().unwrap()), (&json!(6000), DAY));

    // A refund counts on its own day, and the day of the sale stays as it was.
    s.wait(DAY);
    back(&mut s, &sold, 4, "changed_mind", false);
    let today = totals(&mut s, "today", "", "");
    assert_eq!((&today["gross"], &today["refunds"], &today["sales"], &today["customers"]), (&json!(0), &json!(4000), &json!(-4000), &json!(0)));
    assert_eq!(today["sales"], s.ok("report_today", json!({}))["sales"]);
    assert_eq!(totals(&mut s, "yesterday", "", "")["sales"], 4000);
    s.wait(3 * DAY); // Monday
    assert_eq!(totals(&mut s, "week", "", "")["from"], "2027-01-04");
}

#[test]
fn vat_of_a_month_is_there_for_the_tax_return() {
    let (mut s, p) = shop(); // 30 December
    let pills = s.product("Zinc", "20 mg");
    let rate = |s: &mut Shop, rate: i64| {
        let mut new = s.ok("status", json!({}))["shop"].clone();
        new["vat_rate"] = json!(rate);
        s.owner();
        s.ok("save_shop", json!({"shop": new}));
    };
    assert_eq!(totals(&mut s, "month", "", "")["vat"], 0);
    rate(&mut s, 1800);
    s.ok("products_vat", json!({"ids": [p], "vat": true}));
    let sold = s.sell(&p, 1, 2); // 2,000 holds 305
    s.sell(&pills, 1, 5); // exempt
    s.wait(DAY);
    rate(&mut s, 1000); // from the last day of the month
    s.sell(&p, 1, 1); // 1,000 holds 91
    assert_eq!(totals(&mut s, "today", "", "")["vat"], s.ok("report_today", json!({}))["vat"]);
    s.wait(DAY); // January
    back(&mut s, &sold, 1, "wrong_item", true);
    rate(&mut s, 0);
    let december = totals(&mut s, "dates", "2026-12-01", "2026-12-31");
    assert_eq!((&december["vat"], &december["sales"]), (&json!(305 + 91), &json!(8000)));
    let january = totals(&mut s, "month", "", "");
    assert_eq!((&january["vat"], &january["sales"]), (&json!(-153), &json!(-1000)), "with the rate of the sale: 152.54");
    let said: Vec<(Value, Value)> =
        changes(&mut s, "").iter().filter(|c| c["action"].as_str().unwrap().contains("vat")).map(|c| (c["action"].clone(), c["about"].clone())).collect();
    let is = |action: &str, about: &str| (json!(action), json!(about));
    assert_eq!(said, [is("vat_rate", "0.00%"), is("vat_rate", "10.00%"), is("product_vat", "Paracetamol 500 mg"), is("vat_rate", "18.00%")]);
}

#[test]
fn a_day_can_have_another_length() {
    // Clocks went forward in Cairo on 30 April 2027 at 00:00, so that day has 23 hours.
    let mut s = Shop::new();
    let mut new = s.ok("status", json!({}))["shop"].clone();
    new["time_zone"] = json!("Africa/Cairo");
    s.owner();
    s.ok("save_shop", json!({"shop": new}));
    let t = totals(&mut s, "dates", "2027-04-30", "2027-05-01");
    assert_eq!(t["to_at"].as_i64().unwrap() - t["from_at"].as_i64().unwrap(), 23 * HOUR);
}

#[test]
fn wrong_dates_are_refused() {
    let (mut s, _) = shop();
    for (from, to) in
        [("2026-12-31", "2026-12-30"), ("", ""), ("2026-02-30", "2026-03-01"), ("yesterday", "today"), ("9999-12-31", "9999-12-31"), ("2026-12-01", "")]
    {
        s.owner();
        assert_eq!(s.err("past_totals", json!({"period": "dates", "from": from, "to": to})), "bad_period", "{from} {to}");
        assert_eq!(s.err("past_sales", json!({"from": from, "to": to, "after": null})), "bad_period", "{from} {to}");
    }
    assert_eq!(s.err("past_totals", json!({"period": "year", "from": "", "to": ""})), "bad_request");
    assert_eq!(s.err("past_changes", json!({"kind": "gossip", "after": null})), "bad_request");
    assert_eq!(s.err("past_sale", json!({"id": "nothing"})), "no_receipt");
    assert_eq!(list(&mut s, "2030-01-01", "2030-12-31").len(), 0);
}

#[test]
fn only_the_owner_sees_figures_costs_and_changes() {
    let (mut s, p) = shop();
    let sold = s.sell(&p, 1, 1);
    s.lock();
    let day = json!({"period": "today", "from": "2026-12-30", "to": "2026-12-30", "after": null, "kind": ""});
    for name in ["past_totals", "past_sales", "past_cash_ups", "past_deliveries", "past_changes"] {
        assert_eq!(s.err(name, day.clone()), "owner_needed", "{name}");
    }
    // One receipt is not a figure of the shop: `receipts` shows it to everybody too.
    assert_eq!(s.ok("past_sale", json!({"id": sold["id"]}))["receipt"], s.ok("receipts", json!({"query": ""}))[0]);
}

#[test]
fn pages_miss_nothing_and_repeat_nothing() {
    let (mut s, p) = shop();
    let mut sold = vec![];
    for n in 0..120 {
        sold.push(s.sell(&p, 0, 1 + n % 3));
        if n % 7 == 0 {
            s.wait(1); // so many of them have the same time
        }
    }
    for sale in sold.iter().step_by(10) {
        back(&mut s, sale, 1, "wrong_item", true); // at the same time as the last sale
    }
    s.owner();
    let first = s.ok("past_sales", json!({"from": "2026-12-01", "to": "2026-12-30", "after": null}));
    assert_eq!(first["rows"].as_array().unwrap().len(), 50);
    s.sell(&p, 0, 1); // while somebody reads, the shop goes on
    let rows = list(&mut s, "2026-12-01", "2026-12-30");
    assert_eq!(rows.len(), 121 + 12);
    let mut once: Vec<String> = rows.iter().map(|r| format!("{} {}", r["number"], r["refund"])).collect();
    let times: Vec<i64> = rows.iter().map(|r| r["at"].as_i64().unwrap()).collect();
    assert!(times.windows(2).all(|t| t[0] >= t[1]), "newest first");
    once.sort();
    once.dedup();
    assert_eq!(once.len(), rows.len());
    assert_eq!(rows.iter().map(|r| r["amount"].as_i64().unwrap()).sum::<i64>(), totals(&mut s, "today", "", "")["sales"].as_i64().unwrap());
}

#[test]
fn one_sale_shows_everything_that_belongs_to_it() {
    let (mut s, p) = shop();
    s.receive(&p, "Q1", "05/2027", 1, 5000);
    let c = cart(&[(&p, 1, 12), (&p, 0, 5)]);
    let sold = s.ok("sale_complete", json!({"id": id(), "cart": c, "pay": {"method": "mobile", "given": 0, "reference": "MP24817735"}}));
    back(&mut s, &sold, 2, "wrong_item", true);
    s.wait(DAY);
    back(&mut s, &sold, 1, "damaged", false);
    s.lock();
    let one = s.ok("past_sale", json!({"id": sold["id"]}));
    assert_eq!(one["receipt"]["paid"][0]["reference"], "MP24817735");
    let batches = one["receipt"]["lines"][0]["batches"].as_str().unwrap();
    assert!(batches.contains("Q1 05/2027") && batches.contains("P63 05/2028"), "{batches}");
    let refunds: Vec<_> = one["refunds"].as_array().unwrap().iter().map(|r| (&r["total"], &r["reason"], &r["to_shelf"], &r["lines"][0]["qty"])).collect();
    assert_eq!(refunds, [(&json!(2000), &json!("wrong_item"), &json!(true), &json!(2)), (&json!(1000), &json!("damaged"), &json!(false), &json!(1))]);
    assert_eq!(one["receipt"]["refunded"], 3000);
}

#[test]
fn old_cash_ups_stay_as_they_were() {
    let (mut s, p) = shop();
    let expense = |s: &mut Shop, amount: i64, note: &str| s.ok("cash_move", json!({"input": {"id": id(), "kind": "expense", "amount": amount, "note": note}}));
    s.sell(&p, 1, 5);
    expense(&mut s, 700, "Soap");
    s.owner();
    let seen = s.ok("cash_check", json!({}));
    s.ok("day_close", json!({"counted": 4200, "leave": 1500, "note": "Wrong change"}));

    s.wait(DAY);
    let sold = s.sell(&p, 1, 3);
    back(&mut s, &sold, 1, "wrong_item", true);
    expense(&mut s, 200, "Tea");
    let last = s.ok("cash_moves", json!({}))[0]["id"].clone();
    s.ok("cash_undo", json!({"id": last}));
    s.lock();
    let count = id();
    s.ok("cash_send", json!({"id": count, "counted": 3500, "note": ""})); // the owner is away
    s.wait(DAY);
    s.sell(&p, 1, 9);
    s.owner();
    s.ok("cash_approve", json!({"id": count, "note": ""}));
    // Another setting later does not change what the first drawer started with.
    let mut new = s.ok("status", json!({}))["shop"].clone();
    new["float_amount"] = json!(9999);
    s.ok("save_shop", json!({"shop": new}));

    let all = s.ok("past_cash_ups", json!({"after": null}));
    assert_eq!(all["next"], Value::Null);
    let (second, first) = (&all["rows"][0], &all["rows"][1]);
    assert_eq!(first["check"], seen, "what the owner saw before closing");
    assert_eq!((&first["counted"], &first["left"], &first["note"]), (&json!(4200), &json!(1500), &json!("Wrong change")));
    let c = &second["check"];
    assert_eq!(
        (&c["float_amount"], &c["sales"], &c["refunds"], &c["cash_out"], &c["expected"]),
        (&json!(1500), &json!(3000), &json!(1000), &json!(0), &json!(3500))
    );
    assert_eq!((&second["counted"], &second["left"], &c["moves"][0]["undone"]), (&json!(3500), &json!(3500), &json!(true)));
    assert_eq!(second["at"].as_i64().unwrap() - first["at"].as_i64().unwrap(), DAY, "when it was counted, not when it was approved");

    // The next pages begin with the right drawer too.
    for _ in 0..40 {
        s.wait(HOUR);
        s.sell(&p, 0, 1);
        s.owner();
        let expected = s.ok("cash_check", json!({}))["expected"].clone();
        s.ok("day_close", json!({"counted": expected, "leave": 100, "note": ""}));
    }
    let page = s.ok("past_cash_ups", json!({"after": null}));
    let more = s.ok("past_cash_ups", json!({"after": page["next"]}));
    let rows: Vec<&Value> = page["rows"].as_array().unwrap().iter().chain(more["rows"].as_array().unwrap()).collect();
    assert_eq!(rows.len(), 42);
    for r in rows {
        let n = |k: &str| r["check"][k].as_i64().unwrap();
        assert_eq!(n("float_amount") + n("sales") - n("refunds") + n("cash_in") - n("cash_out"), n("expected"), "{r}");
    }
}

#[test]
fn approved_deliveries_show_what_came_in() {
    let (mut s, p) = shop();
    s.wait(DAY);
    let line = |batch: &str, qty: i64| json!({"product_id": p, "unit": 1, "batch": batch, "expires": "03/2028", "qty": qty});
    let input = json!({"id": null, "supplier": "Quality Chemicals", "invoice": "INV-7", "lines": [line("X1", 4), line("X2", 6)]});
    let waiting = s.ok("delivery_count", json!({"input": input}));
    s.owner();
    assert_eq!(s.ok("past_deliveries", json!({"after": null}))["rows"].as_array().unwrap().len(), 1, "one that waits is not in stock yet");
    s.wait(HOUR);
    s.owner();
    s.ok("delivery_approve", json!({"input": {"id": waiting, "stated": 7000, "costs": [600, 650]}}));
    // A wrong batch that is corrected later is right here too, as on receipts.
    let batch = s.app.call("stock_detail", &json!({"id": p})).unwrap()["batches"].as_array().unwrap().iter().find(|b| b["code"] == "X2").unwrap()["id"].clone();
    s.ok("batch_correct", json!({"batch": batch, "code": "X3", "expires": "04/2028"}));

    let d = s.ok("past_deliveries", json!({"after": null}))["rows"][0].clone();
    assert_eq!((&d["supplier"], &d["invoice"], &d["stated"], &d["total"]), (&json!("Quality Chemicals"), &json!("INV-7"), &json!(7000), &json!(6300)));
    assert_eq!(d["at"].as_i64().unwrap() - d["counted_at"].as_i64().unwrap(), HOUR);
    assert_eq!(d["lines"][0], json!({"name": "Paracetamol 500 mg", "pack": "Strip", "qty": 4, "cost": 600, "batch": "X1", "expires": "2028-03"}));
    assert_eq!((&d["lines"][1]["batch"], &d["lines"][1]["expires"]), (&json!("X3"), &json!("2028-04")));

    for n in 0..60 {
        s.receive(&p, &format!("B{n}"), "03/2028", 1, 5000);
    }
    s.owner();
    let page = s.ok("past_deliveries", json!({"after": null}));
    let more = s.ok("past_deliveries", json!({"after": page["next"]}));
    assert_eq!((page["rows"].as_array().unwrap().len(), more["rows"].as_array().unwrap().len(), &more["next"]), (50, 12, &Value::Null));
    assert_eq!(more["rows"][11]["lines"][0]["batch"], "P63");
}

#[test]
fn changes_say_what_happened() {
    let (mut s, p) = shop();
    let sold = s.sell(&p, 1, 3);
    back(&mut s, &sold, 1, "wrong_item", true);
    let mut half = cart(&[(&p, 1, 2)]);
    half["percent"] = json!(50);
    s.ok("sale_complete", json!({"id": id(), "cart": half, "pay": cash(5000)}));
    s.ok("cash_move", json!({"input": {"id": id(), "kind": "expense", "amount": 300, "note": "Soap and tea"}}));
    let last = s.ok("cash_moves", json!({}))[0]["id"].clone();
    s.ok("cash_undo", json!({"id": last}));
    let batch = s.ok("stock_detail", json!({"id": p}))["batches"][0]["id"].clone();
    s.ok("dispose", json!({"batch": batch, "qty": 10, "reason": "damaged"}));
    s.ok("batch_correct", json!({"batch": batch, "code": "P-63", "expires": "06/2028"}));
    s.ok("count_apply", json!({"lines": [{"product_id": p, "qty": 860}], "reason": "Damaged"}));
    s.ok("recall_start", json!({"product": p, "code": "P63"}));
    s.ok("recall_lift", json!({"product": p, "code": "P63"}));
    s.ok("day_close", json!({"counted": 2900, "leave": 0, "note": "Short"}));
    s.lock();
    assert!(s.app.call("owner_unlock", &json!({"pin": "9999"})).is_err());

    let all = changes(&mut s, "");
    let get = |action: &str| {
        let c = all.iter().find(|c| c["action"] == action).unwrap_or_else(|| panic!("no {action}"));
        (
            c["about"].as_str().unwrap().to_string(),
            c["amount"].as_i64().unwrap(),
            c["reason"].as_str().unwrap().to_string(),
            c["note"].as_str().unwrap().to_string(),
        )
    };
    let is = |about: &str, amount: i64, reason: &str, note: &str| (about.to_string(), amount, reason.to_string(), note.to_string());
    assert_eq!(get("refund"), is("T1-000001", 1000, "wrong_item", ""));
    assert_eq!(get("large_discount"), is("T1-000002", 1000, "", ""));
    assert_eq!(get("cash_move"), is("", -300, "expense", "Soap and tea"));
    assert_eq!(get("cash_undone"), is("", -300, "expense", "Soap and tea"));
    assert_eq!(get("disposal"), is("Paracetamol 500 mg", 10, "damaged", "Tablet"));
    assert_eq!(get("batch_corrected"), is("P63 05/2028", 0, "", "P-63 06/2028"));
    assert_eq!(get("count"), is("", 1, "Damaged", ""));
    assert_eq!(get("recall_lifted"), is("Paracetamol 500 mg P63", 0, "", ""), "a name, not a number from the database");
    assert_eq!(get("day_closed"), is("", -100, "", ""));
    assert_eq!(get("wrong_pin"), is("", 1, "", ""));
    assert_eq!(get("delivery_approved"), is("Medical Stores", 0, "", ""));
    assert_eq!((&all[0]["action"], &all[all.len() - 1]["action"]), (&json!("wrong_pin"), &json!("setup")), "newest first");

    let money: Vec<String> = changes(&mut s, "money").iter().map(|c| c["action"].as_str().unwrap().into()).collect();
    assert_eq!(money, ["day_closed", "cash_undone", "cash_move", "large_discount", "refund"]);
}

#[test]
fn a_change_nobody_foresaw_is_still_readable() {
    let (mut s, _) = shop();
    s.app.execute_raw("INSERT INTO audit_log (at, action, detail) VALUES (1798610400000, 'moon_phase', 'full moon 3'), (1798610400000, 'refund', 'odd'), (1798610400000, 'disposal', '7 expired')").unwrap();
    let all = changes(&mut s, "");
    assert_eq!((&all[2]["action"], &all[2]["about"]), (&json!("moon_phase"), &json!("full moon 3")));
    assert_eq!(all[1]["about"], "odd");
    assert_eq!((&all[0]["about"], &all[0]["amount"]), (&json!(""), &json!(7)), "a medicine that cannot be found is not invented");
}

/// Every call of `audit(` in the core needs a filter in `ACTIONS` and a text on the screen.
#[test]
fn every_change_has_a_text() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let past = std::fs::read_to_string(here.join("src/past.rs")).unwrap();
    let en: Value = serde_json::from_str(&std::fs::read_to_string(here.join("../../apps/client/src/lib/texts/en.json")).unwrap()).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for file in std::fs::read_dir(here.join("src")).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let code = std::fs::read_to_string(&path).unwrap();
        for (at, _) in code.match_indices("audit(").filter(|(at, _)| !code[..*at].ends_with("fn ")) {
            let call = &code[at..at + code[at..].find([';', '}']).unwrap()];
            let words =
                call.split('"').skip(1).step_by(2).filter(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
            let found: Vec<&str> = words.collect();
            assert!(!found.is_empty(), "write the action itself in this call, so that this test finds it: {} {call}", path.display());
            seen.extend(found.into_iter().map(String::from));
        }
    }
    assert!(seen.len() > 25, "{seen:?}");
    for action in seen {
        assert!(past.contains(&format!("(\"{action}\", \"")), "add {action} to ACTIONS in past.rs");
        assert!(en[format!("change_{action}")].is_string(), "add the text change_{action} to en.json, and to the other languages");
    }
}

#[test]
fn looking_changes_nothing() {
    let (mut s, p) = shop();
    let sold = s.sell(&p, 1, 1);
    s.owner();
    s.ok("day_close", json!({"counted": 1000, "leave": 0, "note": ""}));
    let before = s.app.count("SELECT total_changes()").unwrap();
    for (name, args) in [
        ("past_totals", json!({"period": "month", "from": "", "to": ""})),
        ("past_sales", json!({"from": "2026-12-01", "to": "2026-12-31", "after": null})),
        ("past_sale", json!({"id": sold["id"]})),
        ("past_cash_ups", json!({"after": null})),
        ("past_deliveries", json!({"after": null})),
        ("past_changes", json!({"kind": "", "after": null})),
    ] {
        s.ok(name, args);
    }
    assert_eq!(s.app.count("SELECT total_changes()").unwrap(), before);
}
