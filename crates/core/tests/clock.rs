//! Old computers forget the date. No medicine may become good again, and no money may disappear.
mod common;
use common::{DAY, Shop, cart, cash, id};
use serde_json::json;

const HOUR: i64 = 3_600_000;

fn shop() -> (Shop, String) {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P1", "05/2028", 10, 6500);
    s.sell(&p, 1, 1);
    (s, p)
}

fn clock(s: &mut Shop) -> serde_json::Value {
    s.ok("status", json!({}))["clock"].clone()
}

#[test]
fn a_right_clock_and_small_corrections_ask_nothing() {
    let (mut s, p) = shop();
    assert!(clock(&mut s).is_null());
    s.wait(-10 * 60_000); // the computer fetched the exact time
    assert!(clock(&mut s).is_null());
    s.sell(&p, 1, 1);
    s.wait(30 * DAY); // a long holiday
    assert!(clock(&mut s).is_null());
}

#[test]
fn with_a_clock_that_is_behind_selling_goes_on_and_expired_medicine_stays_blocked() {
    let (mut s, p) = shop();
    let old = s.product("Amoxicillin", "250 mg");
    s.receive(&old, "A1", "01/2027", 1, 1000);
    s.wait(40 * DAY); // 8 February 2027
    s.sell(&p, 1, 1);
    let quote = |s: &mut Shop| s.ok("sale_quote", json!({"cart": cart(&[(&old, 1, 1)])}));
    let blocked = quote(&mut s);
    s.wait(-3000 * DAY);
    let c = clock(&mut s);
    assert_eq!((c["ahead"].as_bool(), c["possible"].as_bool()), (Some(false), Some(false)), "{c}");
    assert_eq!(quote(&mut s), blocked, "the medicine is still expired");
    let sale = json!({"id": id(), "cart": cart(&[(&old, 1, 1)]), "pay": cash(5000)});
    assert_eq!(s.err("sale_complete", sale), "expired");

    // Everything after it still counts, in order.
    s.wait(2 * HOUR);
    let first = s.sell(&p, 1, 1)["at"].as_i64().unwrap();
    s.wait(HOUR);
    let second = s.sell(&p, 1, 1)["at"].as_i64().unwrap();
    assert_eq!(second - first, HOUR, "time goes on");
    s.owner();
    assert_eq!(s.ok("cash_check", json!({}))["expected"], 4000);
    assert_eq!(s.ok("report_today", json!({}))["customers"], 3);

    // Nobody can call a date before this app existed right.
    s.owner();
    assert_eq!(s.err("clock_right", json!({})), "clock_impossible");
    s.wait(3000 * DAY);
    assert!(clock(&mut s).is_null(), "the right date ends the warning by itself");
}

#[test]
fn medicine_that_expired_on_a_day_without_sales_stays_blocked() {
    let (mut s, _) = shop();
    let old = s.product("Amoxicillin", "250 mg");
    s.receive(&old, "A1", "12/2026", 1, 1000);
    s.wait(3 * DAY); // January: opened, nothing sold
    s.ok("status", json!({}));
    s.wait(-1000 * DAY);
    let sale = json!({"id": id(), "cart": cart(&[(&old, 1, 1)]), "pay": cash(5000)});
    assert_eq!(s.err("sale_complete", sale), "expired");
}

#[test]
fn an_impossible_clock_is_noticed_on_the_first_day() {
    let s = pharmaspot_core::App::in_memory(Box::new(|| 1_577_836_800_000)).unwrap(); // 2020
    let c = s.status().unwrap().clock.unwrap();
    assert!(!c.ahead && !c.possible);
}

#[test]
fn a_clock_far_ahead_is_a_question_before_anything_is_recorded() {
    let (mut s, p) = shop();
    s.wait(400 * DAY);
    assert_eq!(clock(&mut s)["ahead"], true);
    for (name, args) in [("search", json!({"query": "", "limit": 5})), ("sale_complete", json!({"id": id(), "cart": cart(&[(&p, 1, 1)]), "pay": cash(1000)}))] {
        assert_eq!(s.err(name, args), "clock_ahead", "{name}");
    }
    s.wait(-399 * DAY); // corrected
    assert!(clock(&mut s).is_null());
    s.sell(&p, 1, 1);
    s.wait(100 * DAY); // really closed that long
    s.ok("clock_right", json!({}));
    assert!(clock(&mut s).is_null());
    s.sell(&p, 1, 1);
}

#[test]
fn going_back_to_the_right_date_needs_the_owner_and_keeps_the_drawer_right() {
    let (mut s, p) = shop();
    s.wait(200 * DAY); // a wrong date that somebody confirmed
    s.ok("clock_right", json!({}));
    s.sell(&p, 1, 1);
    s.owner();
    s.ok("day_close", json!({"counted": 2000, "leave": 500, "note": ""}));
    s.sell(&p, 1, 1);
    s.wait(-200 * DAY + HOUR);
    assert_eq!(clock(&mut s)["ahead"], false);
    assert_eq!(s.err("clock_right", json!({})), "owner_needed", "the owner's pages closed when the clock changed");
    s.owner();
    s.ok("clock_right", json!({}));
    assert!(clock(&mut s).is_null());
    let at = s.sell(&p, 1, 1)["at"].as_i64().unwrap();
    assert!(at < common::START + DAY, "new sales have the right day again");
    s.owner();
    let drawer = s.ok("cash_check", json!({}));
    assert_eq!(drawer["expected"], 2500, "500 stayed, and two sales since the cash-up");
}

#[test]
fn setting_the_clock_back_does_not_keep_the_owner_unlocked() {
    let (mut s, _) = shop();
    s.owner();
    s.wait(-5000);
    assert_eq!(s.err("owner_confirm", json!({})), "owner_needed");
}
