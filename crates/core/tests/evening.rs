//! The owner's evening page, and throwing medicine away.
mod common;
use common::{DAY, Shop};
use serde_json::{Value, json};

const HOUR: i64 = 3_600_000;

fn today(shop: &mut Shop) -> Value {
    shop.owner();
    shop.ok("report_today", json!({}))
}

#[test]
fn compares_with_the_same_weekday_at_the_same_time() {
    let mut shop = Shop::new(); // Wednesday, 09:00
    let p = shop.product("Paracetamol", "500 mg");
    shop.receive(&p, "B1", "2028-06", 9, 5000);
    shop.sell(&p, 1, 2);
    shop.wait(5 * HOUR); // 14:00
    shop.sell(&p, 1, 7);
    assert_eq!(today(&mut shop)["last_week"], Value::Null, "nothing to compare with yet");
    shop.wait(7 * DAY - 3 * HOUR); // next Wednesday, 11:00
    shop.sell(&p, 1, 3);
    let t = today(&mut shop);
    assert_eq!((&t["sales"], &t["last_week"]), (&json!(3000), &json!(2000)), "the afternoon sale does not count yet");
    shop.wait(4 * HOUR); // 15:00
    assert_eq!(today(&mut shop)["last_week"], 9000);
}

#[test]
fn best_sellers_of_the_day() {
    let mut shop = Shop::new();
    let (a, b) = (shop.product("Amoxicillin", "500 mg"), shop.product("Paracetamol", "500 mg"));
    for p in [&a, &b] {
        shop.receive(p, "B1", "2028-06", 9, 5000);
    }
    shop.sell(&b, 1, 1);
    shop.sell(&b, 1, 1);
    shop.sell(&a, 2, 1);
    let best = today(&mut shop)["best"].clone();
    assert_eq!((&best[0]["name"], &best[0]["total"]), (&json!("Amoxicillin 500 mg"), &json!(9000)));
    assert_eq!((&best[1]["sales"], &best[1]["total"]), (&json!(2), &json!(2000)));
}

#[test]
fn expired_medicine_is_thrown_away_once_and_leaves_a_record() {
    let mut shop = Shop::new();
    let p = shop.product("Paracetamol", "500 mg");
    shop.receive(&p, "OLD", "2026-12", 1, 5000);
    shop.receive(&p, "NEW", "2028-06", 1, 5000);
    shop.wait(3 * DAY); // January: OLD has expired, and NEW hides that in the normal list
    assert_eq!(shop.ok("product", json!({"id": p}))["alert"], "");
    let t = today(&mut shop);
    assert_eq!(t["expired"][0]["name"], "Paracetamol 500 mg");
    shop.lock();
    let batches = shop.ok("stock_detail", json!({"id": p}))["batches"].clone();
    let old = batches.as_array().unwrap().iter().find(|b| b["code"] == "OLD").unwrap()["id"].clone();
    let throw = |qty: i64, reason: &str| json!({"batch": old, "qty": qty, "reason": reason});
    assert_eq!(shop.err("dispose", throw(100, "expired")), "owner_needed");
    shop.owner();
    assert_eq!(shop.err("dispose", throw(101, "expired")), "bad_quantity");
    assert_eq!(shop.err("dispose", throw(0, "expired")), "bad_quantity");
    assert_eq!(shop.err("dispose", throw(5, "sold to a friend")), "reason_needed");
    shop.ok("dispose", throw(100, "expired"));
    assert_eq!(shop.err("dispose", throw(1, "expired")), "bad_quantity", "nothing is left");
    assert_eq!(shop.stock(&p), 100, "the new batch is untouched");
    let t = today(&mut shop);
    assert_eq!((&t["expired"], &t["lost"]), (&json!([]), &json!(5000)), "the loss at cost");
    assert_eq!(shop.ok("stock_detail", json!({"id": p}))["movements"][0]["kind"], "disposal");
}

#[test]
fn medicine_sold_shortly_before_it_expires_counts_as_saved() {
    let mut shop = Shop::new(); // 30 December 2026
    let (soon, later) = (shop.product("Soon", ""), shop.product("Later", ""));
    shop.receive(&soon, "S", "2027-02", 1, 5000);
    shop.receive(&later, "L", "2027-03", 1, 5000);
    shop.sell(&soon, 1, 2);
    shop.sell(&later, 1, 2);
    assert_eq!(today(&mut shop)["in_time"], 2000);
}

#[test]
fn suggests_the_shelf_that_was_not_counted_for_longest() {
    let mut shop = Shop::new();
    let a = shop.product("Paracetamol", "500 mg"); // on shelf A1
    assert_eq!(today(&mut shop)["shelf"], Value::Null, "a new shop has time");
    shop.wait(20 * DAY);
    assert_eq!(today(&mut shop)["shelf"], json!({"shelf": "A1", "days": 20}));
    shop.owner();
    shop.ok("count_apply", json!({"lines": [{"product_id": a, "qty": 0}], "reason": ""}));
    assert_eq!(today(&mut shop)["shelf"], Value::Null, "counted, even though nothing was wrong");
}

#[test]
fn the_currency_can_be_corrected_until_money_is_recorded() {
    let mut shop = Shop::new();
    let p = shop.product("Paracetamol", "500 mg");
    let mut new = shop.ok("status", json!({}))["shop"].clone();
    new["currency"] = json!("KES");
    new["decimals"] = json!(2);
    new["float_amount"] = json!(500);
    assert_eq!(shop.err("save_shop", json!({"shop": new})), "owner_needed");
    shop.owner();
    assert_eq!(shop.ok("save_shop", json!({"shop": new}))["float_amount"], 50_000);
    let price = |shop: &mut Shop| shop.ok("product", json!({"id": p}))["units"][1]["price"].clone();
    assert_eq!(price(&mut shop), 100_000, "1,000 stays 1,000.00");
    new["decimals"] = json!(0);
    new["float_amount"] = json!(50_000);
    shop.owner();
    shop.ok("save_shop", json!({"shop": new}));
    assert_eq!(price(&mut shop), 1000);

    shop.sell(&p, 1, 1);
    shop.owner();
    new["decimals"] = json!(2);
    assert_eq!(shop.err("save_shop", json!({"shop": new})), "decimals_fixed", "old sales would change their meaning");
    new["decimals"] = json!(0);
    new["currency"] = json!("TZS");
    assert_eq!(shop.ok("save_shop", json!({"shop": new}))["currency"], "TZS", "the code can always change");
    for wrong in ["USh", "ugx", "$", "UGXX", ""] {
        new["currency"] = json!(wrong);
        assert_eq!(shop.err("save_shop", json!({"shop": new})), "bad_request", "{wrong}");
    }
}

#[test]
fn the_receipt_can_be_set_up_and_shows_batches() {
    let mut shop = Shop::new();
    let mut new = shop.ok("status", json!({}))["shop"].clone();
    assert_eq!(new["receipt"]["paper"], "80", "sensible from the start");
    new["address"] = json!("Plot 12\nKampala");
    new["tax_number"] = json!("TIN 1000123456");
    new["receipt"]["paper"] = json!("58");
    shop.owner();
    shop.ok("save_shop", json!({"shop": new}));
    assert_eq!(shop.ok("status", json!({}))["shop"]["tax_number"], "TIN 1000123456");
    for (field, value) in [("paper", json!("100")), ("copies", json!(0)), ("copies", json!(50))] {
        let mut wrong = new.clone();
        wrong["receipt"][field] = value;
        assert_eq!(shop.err("save_shop", json!({"shop": wrong})), "bad_request", "{field}");
    }
    shop.lock();
    assert_eq!(shop.err("save_logo", json!({"content": ""})), "owner_needed");
    shop.owner();
    assert_eq!(shop.err("save_logo", json!({"content": "aGVsbG8="})), "not_a_picture");
    assert!(shop.ok("save_logo", json!({"content": "/9j/4AAQ"})).as_str().unwrap().starts_with("data:image/jpeg;base64,"));

    let p = shop.product("Paracetamol", "500 mg");
    shop.receive(&p, "A1", "2027-05", 1, 5000);
    shop.receive(&p, "B2", "2028-06", 1, 5000);
    let sold = shop.sell(&p, 1, 12);
    let batches = sold["lines"][0]["batches"].as_str().unwrap();
    assert!(batches.contains("A1 05/2027") && batches.contains("B2 06/2028"), "{batches}");
}
