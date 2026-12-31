//! The authority calls: one batch is dangerous. Every hour counts, and nobody may be forgotten.
mod common;
use common::{DAY, Shop, cart, cash, id};
use serde_json::{Value, json};

fn shop() -> (Shop, String) {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "P-63", "05/2027", 2, 6500);
    s.receive(&p, "Q1", "05/2028", 1, 6500);
    (s, p)
}

fn sell(s: &mut Shop, p: &str, unit: usize, qty: i64) -> Result<Value, String> {
    s.app.call("sale_complete", &json!({"id": id(), "cart": cart(&[(p, unit, qty)]), "pay": cash(1_000_000)})).map_err(|e| e.code)
}

#[test]
fn a_recalled_batch_is_stopped_at_once_and_found_again() {
    let (mut s, p) = shop();
    let first = sell(&mut s, &p, 1, 3).unwrap(); // 30 of P-63
    let mobile = json!({"id": id(), "cart": cart(&[(&p, 1, 2), (&p, 0, 5)]), "pay": {"method": "mobile", "given": 0, "reference": "MP24817735"}});
    s.ok("sale_complete", mobile); // 25 on two lines
    s.owner();
    let back = json!({"sale_id": first["id"], "reason": "wrong_item", "to_shelf": true, "lines": [{"line_id": first["lines"][0]["id"], "qty": 1}]});
    s.ok("refund", json!({"input": back}));
    s.lock();

    // The number is typed as it was heard on the phone.
    let found = s.ok("recall_find", json!({"code": "p 63"}));
    assert_eq!((found[0]["name"].as_str(), found[0]["code"].as_str(), found[0]["recalled"].as_bool()), (Some("Paracetamol 500 mg"), Some("P-63"), Some(false)));
    assert_eq!(s.ok("recall_find", json!({"code": "X"})), json!([]));
    s.ok("recall_start", json!({"product": p, "code": "P63"})); // no PIN: a cashier may stop it
    s.ok("recall_start", json!({"product": p, "code": "p-63"})); // twice is once
    assert_eq!(s.ok("recall_find", json!({"code": ""})).as_array().unwrap().len(), 1, "what is recalled now");

    let r = s.ok("recall", json!({"product": p, "code": "P63"}));
    assert_eq!((r["left"].as_i64(), r["unknown"].as_i64(), r["at"].is_i64()), (Some(155), Some(0), true));
    let sales: Vec<_> =
        r["sales"].as_array().unwrap().iter().map(|x| (x["number"].as_str().unwrap(), x["qty"].as_i64().unwrap(), x["reference"].as_str().unwrap())).collect();
    assert_eq!(sales, [("T1-000002", 25, "MP24817735"), ("T1-000001", 20, "")], "newest first, without what came back");
    assert_eq!((r["sources"][0]["supplier"].as_str(), r["sources"][0]["qty"].as_i64()), (Some("Medical Stores"), Some(200)));

    // The other batch is sold, and only that one.
    let product = s.ok("product", json!({"id": p}));
    assert_eq!(
        (
            product["alert"].as_str(),
            product["stock"].as_i64(),
            product["recalled_stock"].as_i64(),
            product["recalled_batches"].as_str(),
            product["batch"].as_str()
        ),
        (Some("recalled"), Some(100), Some(155), Some("P-63"), Some("Q1"))
    );
    let sold = sell(&mut s, &p, 1, 9).unwrap();
    assert_eq!(sold["lines"][0]["batches"], "Q1 05/2028");
    assert_eq!(sell(&mut s, &p, 1, 2).unwrap_err(), "recalled", "one strip is left, so the second one is from the recalled batch");
    sell(&mut s, &p, 1, 1).unwrap();
    assert_eq!(sell(&mut s, &p, 0, 1).unwrap_err(), "recalled");
}

#[test]
fn a_recalled_batch_does_not_come_in_again() {
    let (mut s, p) = shop();
    let line = |batch: &str| json!({"input": {"id": null, "supplier": "X", "invoice": "", "lines": [{"product_id": p, "unit": 2, "batch": batch, "expires": "05/2027", "qty": 1}]}});
    let waiting = s.ok("delivery_count", line("P63"));
    s.ok("recall_start", json!({"product": p, "code": "P63"}));
    assert_eq!(s.err("delivery_count", line("p 63")), "batch_recalled");
    s.owner();
    assert_eq!(s.err("delivery_approve", json!({"input": {"id": waiting, "stated": null, "costs": [1]}})), "batch_recalled", "also when it was counted before");
    s.ok("delivery_count", line("P64"));
}

#[test]
fn only_the_owner_allows_a_batch_again() {
    let (mut s, p) = shop();
    s.ok("recall_start", json!({"product": p, "code": "P63"}));
    s.owner();
    let today = s.ok("report_today", json!({}));
    assert_eq!(today["recalled"][0]["recalled_batches"], "P-63");
    assert_eq!(today["attention"], json!([]), "said once");
    // It is thrown away or sent back: then the job is done, and the recall stays.
    let batch = s.ok("stock_detail", json!({"id": p}))["batches"][0].clone();
    assert_eq!(batch["recalled"], true);
    s.owner();
    s.ok("dispose", json!({"batch": batch["id"], "qty": 200, "reason": "recalled"}));
    assert_eq!(s.ok("report_today", json!({}))["recalled"], json!([]));
    s.receive(&p, "Q2", "05/2028", 1, 6500);
    assert_eq!(s.err("recall_lift", json!({"product": p, "code": "P63"})), "owner_needed");
    s.owner();
    s.ok("recall_lift", json!({"product": p, "code": "P-63"}));
    assert_eq!(s.ok("recall_find", json!({"code": ""})), json!([]));
    assert_eq!(s.ok("recall", json!({"product": p, "code": "P63"}))["at"], json!(null));
    s.receive(&p, "P63", "05/2027", 1, 6500);
    s.ok("recall_start", json!({"product": p, "code": "P63"})); // it can begin again
    assert!(s.app.execute_raw("DELETE FROM recall").is_err());
}

#[test]
fn stock_without_a_batch_is_not_forgotten() {
    let (mut s, p) = shop();
    s.owner();
    s.ok("count_apply", json!({"lines": [{"product_id": p, "qty": 340}], "reason": "Not sure"}));
    s.wait(DAY);
    s.ok("recall_start", json!({"product": p, "code": "P63"}));
    let r = s.ok("recall", json!({"product": p, "code": "P63"}));
    assert_eq!((r["left"].as_i64(), r["unknown"].as_i64()), (Some(200), Some(40)));
}
