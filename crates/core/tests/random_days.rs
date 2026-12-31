//! Random shop days. Whatever people do, money and stock must add up.
mod common;
use common::*;
use proptest::prelude::*;
use serde_json::json;

/// What is really in the drawer, before anything went to the bank at a cash-up.
const ALL_CASH: &str = "SELECT (SELECT coalesce(sum(amount), 0) FROM payment WHERE method = 'cash') - (SELECT coalesce(sum(total), 0) FROM refund WHERE method = 'cash') + (SELECT coalesce(sum(amount), 0) FROM cash_move)";

/// The first way of paying, and the second one.
type Way = (&'static str, Option<&'static str>);
const WAYS: [Way; 6] = [("cash", None), ("mobile", None), ("card", None), ("cash", Some("mobile")), ("cash", Some("card")), ("mobile", Some("card"))];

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
        pay: Way,
        /// Hundredths of the total that the second way pays.
        share: i64,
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
        /// Hundredths that go back by the first way. None: as the app suggests.
        share: Option<i64>,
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
        5 => (0..3_usize, 0..3_usize, 1..15_i64, 0..=30_i64, any::<bool>(), prop::sample::select(&WAYS[..]), -5..=105_i64)
            .prop_map(|(product, unit, qty, percent, retry, pay, share)| Act::Sell { product, unit, qty, percent, retry, pay, share }),
        2 => (0..3_usize, 1..4_i64, 1..=12_i64).prop_map(|(product, boxes, month)| Act::Receive { product, boxes, month }),
        4 => (any::<usize>(), 1..6_i64, any::<bool>(), prop::option::of(-5..=105_i64)).prop_map(|(pick, qty, shelf, share)| Act::Refund { pick, qty, shelf, share }),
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
                Act::Sell { product, unit, qty, percent, retry, pay, share } => {
                    if percent > 10 { s.owner(); }
                    let mut c = cart(&[(&products[product], unit, qty), (&products[(product + 1) % 3], 0, 1)]);
                    c["percent"] = json!(percent);
                    let total = s.ok("sale_quote", json!({"cart": c}))["total"].as_i64().unwrap();
                    let mut paid = json!({"method": pay.0, "given": 10_000_000, "reference": "MP24817735"});
                    let part = total * share / 100;
                    if let Some(method) = pay.1 { paid["part"] = json!({"method": method, "amount": part, "reference": "MP11111111"}); }
                    let args = json!({"id": id(), "cart": c, "pay": paid});
                    let first = s.app.call("sale_complete", &args);
                    if pay.1.is_some() && !(1..total).contains(&part) { prop_assert_eq!(first.as_ref().unwrap_err().code.as_str(), "bad_request"); }
                    if retry && first.is_ok() { prop_assert_eq!(first, s.app.call("sale_complete", &args)); }
                }
                Act::Receive { product, boxes, month } => s.receive(&products[product], "B", &format!("{month:02}/2028"), boxes, 5000 + month * 37),
                Act::Refund { pick, qty, shelf, share } => {
                    let all = s.ok("receipts", json!({"query": ""}));
                    let all = all.as_array().unwrap();
                    if !all.is_empty() {
                        let r = &all[pick % all.len()];
                        s.owner();
                        let l = &r["lines"][0];
                        let upto = |n: i64| l["net"].as_i64().unwrap() * n / l["qty"].as_i64().unwrap();
                        let before = l["returned"].as_i64().unwrap();
                        let total = upto(before + qty) - upto(before);
                        // What the person types, also when it is impossible.
                        let first = total * share.unwrap_or(0) / 100;
                        let typed = r["paid"].as_array().unwrap().iter().zip([first, total - first]).filter(|(_, n)| *n != 0);
                        let ways: Vec<_> = typed.map(|(p, n)| json!({"method": p["method"], "amount": n})).collect();
                        let ways = if share.is_some() { json!(ways) } else { json!([]) };
                        let _ = s.app.call("refund", &json!({"input": {"sale_id": r["id"], "reason": "wrong_item", "to_shelf": shelf, "ways": ways, "lines": [{"line_id": l["id"], "qty": qty}]}}));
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
            let part = |name: &str| r["paid"].as_array().unwrap().iter().map(|p| p[name].as_i64().unwrap()).sum::<i64>();
            prop_assert_eq!((part("amount"), part("returned")), (r["total"].as_i64().unwrap(), r["refunded"].as_i64().unwrap()), "the ways of paying add up");
            prop_assert_eq!(part("given") - part("amount"), r["change"].as_i64().unwrap());
        }
        let all = json!({"period": "dates", "from": "2020-01-01", "to": "2100-12-31", "after": null});
        s.owner();
        let sums = s.ok("past_totals", all.clone());
        prop_assert_eq!(sums["paid"].as_array().unwrap().iter().map(|p| p["amount"].as_i64().unwrap()).sum::<i64>(), sums["sales"].as_i64().unwrap(), "how people paid is what was sold");
        let list = s.ok("past_sales", all);
        prop_assert!(list["next"].is_null());
        prop_assert_eq!(list["rows"].as_array().unwrap().iter().map(|r| r["amount"].as_i64().unwrap()).sum::<i64>(), sums["sales"].as_i64().unwrap(), "the list counts everything once");
        s.owner();
        let t = s.ok("report_today", json!({}));
        let zero = |sql: &str| s.app.count(sql).unwrap();
        prop_assert_eq!(zero("SELECT count(*) FROM batch b WHERE qty <> (SELECT coalesce(sum(qty), 0) FROM stock_movement WHERE batch_id = b.id)"), 0, "stock equals its movements");
        prop_assert_eq!(zero("SELECT count(*) FROM sale s WHERE total <> (SELECT sum(net) FROM sale_line WHERE sale_id = s.id)"), 0, "lines add up to the total");
        prop_assert_eq!(zero("SELECT count(*) FROM sale s WHERE total <> (SELECT sum(amount) FROM payment WHERE sale_id = s.id)"), 0, "every sale is paid");
        prop_assert_eq!(zero("SELECT count(*) FROM sale s WHERE total < (SELECT coalesce(sum(total), 0) FROM refund WHERE sale_id = s.id)"), 0, "never refund more than was paid");
        prop_assert_eq!(zero("SELECT count(*) FROM payment p WHERE amount < (SELECT coalesce(sum(total), 0) FROM refund WHERE sale_id = p.sale_id AND method = p.method)"), 0, "never more by one method than was paid by it");
        prop_assert_eq!(zero("SELECT count(*) FROM payment WHERE amount < 0 OR given < amount OR (method <> 'cash' AND given <> amount)"), 0, "only cash has change");
        prop_assert_eq!(zero("SELECT count(*) FROM (SELECT 1 FROM payment GROUP BY sale_id HAVING count(*) > 2 OR count(DISTINCT method) < count(*))"), 0, "two different ways at most");
        prop_assert_eq!(zero("SELECT (SELECT coalesce(sum(total), 0) FROM refund) - (SELECT coalesce(sum(amount), 0) FROM refund_line)"), 0, "what came back is what was paid back");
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
