//! Random shop days. Whatever people do, money and stock must add up.
mod common;
use common::*;
use proptest::prelude::*;
use serde_json::json;

/// What is really in the drawer, before anything went to the bank at a cash-up.
const ALL_CASH: &str =
    "SELECT (SELECT coalesce(sum(amount), 0) FROM payment) - (SELECT coalesce(sum(total), 0) FROM refund) + (SELECT coalesce(sum(amount), 0) FROM cash_move)";

#[derive(Debug, Clone)]
enum Act {
    /// Money into or out of the drawer, or taking the last one back.
    Cash {
        amount: i64,
        undo: bool,
    },
    Close,
    /// The cashier counts, and the owner compares later.
    Send,
    Approve,
    Sell {
        product: usize,
        unit: usize,
        qty: i64,
        percent: i64,
        retry: bool,
    },
    Receive {
        product: usize,
        boxes: i64,
        month: i64,
    },
    Refund {
        pick: usize,
        qty: i64,
        shelf: bool,
    },
    Count {
        product: usize,
        qty: i64,
    },
    /// The owner sets the rate, or marks a product.
    Vat {
        rate: i64,
        product: usize,
        with: bool,
    },
    /// Also back in time: old computers forget the date.
    Wait {
        days: i64,
    },
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        5 => (0..3_usize, 0..3_usize, 1..15_i64, 0..=30_i64, any::<bool>())
            .prop_map(|(product, unit, qty, percent, retry)| Act::Sell { product, unit, qty, percent, retry }),
        2 => (0..3_usize, 1..4_i64, 1..=12_i64).prop_map(|(product, boxes, month)| Act::Receive { product, boxes, month }),
        2 => (any::<usize>(), 1..6_i64, any::<bool>()).prop_map(|(pick, qty, shelf)| Act::Refund { pick, qty, shelf }),
        1 => (0..3_usize, 0..400_i64).prop_map(|(product, qty)| Act::Count { product, qty }),
        2 => (-9000..9000_i64, any::<bool>()).prop_map(|(amount, undo)| Act::Cash { amount, undo }),
        1 => Just(Act::Close),
        1 => Just(Act::Send),
        1 => Just(Act::Approve),
        2 => (prop_oneof![Just(0), 1..=5000_i64], 0..3_usize, any::<bool>()).prop_map(|(rate, product, with)| Act::Vat { rate, product, with }),
        1 => (-60..80_i64).prop_map(|days| Act::Wait { days }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]
    #[test]
    fn money_and_stock_always_add_up(acts in prop::collection::vec(act(), 1..40)) {
        let mut s = Shop::new();
        let products = [s.product("Aspirin", "75 mg"), s.product("Zinc", "20 mg"), s.product_with("Morphine", "10 mg", "block")];
        let mut taken = 0; // to the bank, at every cash-up
        for a in acts {
            match a {
                Act::Sell { product, unit, qty, percent, retry } => {
                    if percent > 10 { s.owner(); }
                    let mut c = cart(&[(&products[product], unit, qty), (&products[(product + 1) % 3], 0, 1)]);
                    c["percent"] = json!(percent);
                    let args = json!({"id": id(), "cart": c, "pay": cash(10_000_000)});
                    let first = s.app.call("sale_complete", &args);
                    if retry && first.is_ok() { prop_assert_eq!(first, s.app.call("sale_complete", &args)); }
                }
                Act::Receive { product, boxes, month } => s.receive(&products[product], "B", &format!("{month:02}/2028"), boxes, 5000 + month * 37),
                Act::Refund { pick, qty, shelf } => {
                    let all = s.ok("receipts", json!({"query": ""}));
                    let all = all.as_array().unwrap();
                    if !all.is_empty() {
                        let r = &all[pick % all.len()];
                        s.owner();
                        let _ = s.app.call("refund", &json!({"input": {"sale_id": r["id"], "reason": "wrong_item", "to_shelf": shelf, "lines": [{"line_id": r["lines"][0]["id"], "qty": qty}]}}));
                    }
                }
                Act::Count { product, qty } => {
                    s.owner();
                    s.ok("count_apply", json!({"lines": [{"product_id": products[product], "qty": qty}], "reason": "Random"}));
                    let total: i64 = s.app.count(&format!("SELECT coalesce(sum(qty), 0) FROM batch WHERE product_id = '{}'", products[product])).unwrap();
                    prop_assert_eq!(total, qty);
                }
                Act::Cash { amount, undo } => {
                    if amount != 0 {
                        let kind = if amount < 0 { "expense" } else { "other" };
                        s.ok("cash_move", json!({"input": {"id": id(), "kind": kind, "amount": amount.abs(), "note": "Random"}}));
                    }
                    let last = s.ok("cash_moves", json!({}))[0].clone();
                    if undo && last["undone"] == false { s.ok("cash_undo", json!({"id": last["id"]})); }
                }
                Act::Send => {
                    let cash = s.app.count(ALL_CASH).unwrap() - taken;
                    if cash >= 0 { s.ok("cash_send", json!({"id": id(), "counted": cash, "note": ""})); }
                }
                Act::Approve => {
                    s.owner();
                    for c in s.ok("cash_waiting", json!({})).as_array().unwrap() {
                        prop_assert_eq!(&c["counted"], &c["check"]["expected"], "every day is right by itself");
                        s.owner();
                        s.ok("cash_approve", json!({"id": c["id"], "note": ""}));
                    }
                }
                Act::Close => {
                    s.owner();
                    if s.ok("status", json!({}))["cash_waiting"] != 0 {
                        prop_assert_eq!(s.err("cash_check", json!({})), "counts_waiting");
                        continue;
                    }
                    let there = s.ok("cash_check", json!({}))["expected"].as_i64().unwrap();
                    if there >= 0 { taken += s.ok("day_close", json!({"counted": there, "leave": there / 3, "note": ""})).as_i64().unwrap(); }
                }
                Act::Vat { rate, product, with } => {
                    let mut shop = s.ok("status", json!({}))["shop"].clone();
                    shop["vat_rate"] = json!(rate);
                    s.owner();
                    s.ok("save_shop", json!({"shop": shop}));
                    s.ok("products_vat", json!({"ids": [products[product]], "vat": with}));
                }
                Act::Wait { days } => {
                    s.wait(days * DAY);
                    if s.ok("status", json!({}))["clock"]["ahead"] == true { s.ok("clock_right", json!({})); }
                }
            }
        }
        s.owner();
        for c in s.ok("cash_waiting", json!({})).as_array().unwrap() {
            s.owner();
            s.ok("cash_approve", json!({"id": c["id"], "note": ""}));
        }
        let cash = s.app.count(ALL_CASH).unwrap();
        s.owner();
        prop_assert_eq!(s.ok("cash_check", json!({}))["expected"].as_i64().unwrap(), cash - taken, "the drawer is right whatever the clock did");
        for r in s.ok("receipts", json!({"query": ""})).as_array().unwrap() {
            let sum: i64 = r["lines"].as_array().unwrap().iter().map(|l| l["vat"].as_i64().unwrap()).sum();
            prop_assert_eq!(r["vat"].as_i64().unwrap(), sum, "the receipt adds up");
        }
        s.owner();
        let t = s.ok("report_today", json!({}));
        let zero = |sql: &str| s.app.count(sql).unwrap();
        prop_assert_eq!(zero("SELECT count(*) FROM batch b WHERE qty <> (SELECT coalesce(sum(qty), 0) FROM stock_movement WHERE batch_id = b.id)"), 0, "stock equals its movements");
        prop_assert_eq!(zero("SELECT count(*) FROM sale s WHERE total <> (SELECT sum(net) FROM sale_line WHERE sale_id = s.id)"), 0, "lines add up to the total");
        prop_assert_eq!(zero("SELECT count(*) FROM sale s WHERE total <> (SELECT sum(amount) FROM payment WHERE sale_id = s.id)"), 0, "every sale is paid");
        prop_assert_eq!(zero("SELECT count(*) FROM sale s WHERE total < (SELECT coalesce(sum(total), 0) FROM refund WHERE sale_id = s.id)"), 0, "never refund more than was paid");
        prop_assert_eq!(zero("SELECT count(*) FROM sale_line l WHERE qty < (SELECT coalesce(sum(qty), 0) FROM refund_line WHERE sale_line_id = l.id)"), 0, "never return more than was sold");
        prop_assert_eq!(zero("SELECT count(*) FROM sale_line l WHERE qty * unit_size <> (SELECT -sum(qty) FROM stock_movement WHERE ref = l.id AND kind = 'sale')"), 0, "every sale left the shelf");
        prop_assert_eq!(zero("SELECT count(*) FROM sale_line WHERE vat <> CAST((2 * net * vat_rate + 10000 + vat_rate) / (2 * (10000 + vat_rate)) AS INTEGER)"), 0, "every line keeps the VAT of its own rate");
        prop_assert_eq!(zero("SELECT count(*) FROM refund_line WHERE vat < 0 OR vat > amount"), 0, "no refund holds more VAT than money");
        prop_assert_eq!(zero("SELECT count(*) FROM sale_line l JOIN (SELECT sale_line_id, sum(qty) qty, sum(vat) vat FROM refund_line GROUP BY 1) r ON r.sale_line_id = l.id WHERE r.vat > l.vat OR (r.qty = l.qty AND r.vat <> l.vat)"), 0, "refunds together never give back too much VAT, and all of it when everything came back");
        prop_assert!(t["vat"].as_i64().unwrap().abs() <= zero("SELECT coalesce(sum(vat), 0) FROM sale_line"), "a day never has more VAT than was ever sold");
        let block = &products[2];
        prop_assert_eq!(zero(&format!("SELECT count(*) FROM batch WHERE qty < 0 AND product_id = '{block}'")), 0, "controlled medicine never goes below zero");
    }
}
