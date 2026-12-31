//! Many products at once: shelves, strengths that stood in the name, and several barcodes for one product.
mod common;
use common::*;
use serde_json::{Value, json};

/// As it comes from 1.x: no strength, no shelf, one pack.
fn old(s: &mut Shop, name: &str) -> String {
    let input = json!({"id": null, "name": name, "strength": "", "form": "other", "brand": "", "shelf": "", "low": 0, "zero_rule": "warn",
        "barcodes": [], "units": [{"name": "Piece", "size": 1, "price": 100}]});
    s.ok("save_product", json!({"input": input}))["id"].as_str().unwrap().into()
}

fn ideas(s: &mut Shop) -> Vec<Value> {
    s.owner();
    s.ok("strengths", json!({})).as_array().unwrap().clone()
}

fn yes(idea: &Value) -> Value {
    json!({"id": idea["id"], "was": idea["was"], "name": idea["name"], "strength": idea["strength"]})
}

fn last_change(s: &mut Shop) -> Value {
    s.owner();
    s.ok("past_changes", json!({"kind": "products", "after": null}))["rows"][0].clone()
}

#[test]
fn many_products_move_to_one_shelf() {
    let mut s = Shop::new();
    let ids: Vec<String> = ["Zinc", "Copper", "Iron"].iter().map(|n| old(&mut s, n)).collect();
    s.lock();
    assert_eq!(s.err("products_shelf", json!({"ids": ids, "shelf": "B3"})), "owner_needed");
    s.owner();
    assert_eq!(s.err("products_shelf", json!({"ids": ids, "shelf": "  "})), "shelf_needed");
    assert_eq!(s.err("products_shelf", json!({"ids": [ids[0], "nothing"], "shelf": "B3"})), "no_product");
    assert_eq!(s.ok("product", json!({"id": ids[0]}))["shelf"], "", "all or nothing");
    assert_eq!(s.ok("products_shelf", json!({"ids": ids[..2], "shelf": " B  3 "})), 2);
    assert_eq!(s.ok("products_shelf", json!({"ids": ids, "shelf": "B 3"})), 1, "two are there already");
    assert_eq!(s.ok("product", json!({"id": ids[2]}))["shelf"], "B 3");
    let said = last_change(&mut s);
    assert_eq!((&said["action"], &said["about"], &said["amount"]), (&json!("products_shelf"), &json!("B 3"), &json!(1)));
    s.ok("products_shelf", json!({"ids": ids, "shelf": "B 3"}));
    assert_eq!(s.app.count("SELECT count(*) FROM audit_log WHERE action = 'products_shelf'").unwrap(), 2, "nothing changed, nothing written");
}

#[test]
fn a_strength_leaves_the_name_only_when_the_owner_says_so() {
    let mut s = Shop::new();
    let p = old(&mut s, "Paracetamol 500mg");
    old(&mut s, "Vitamin C 1000");
    s.product("Zinc", "20 mg");
    let sold = s.sell(&p, 0, 1);
    s.lock();
    assert_eq!(s.err("strengths", json!({})), "owner_needed");
    let seen = ideas(&mut s);
    let shown: Vec<_> = seen.iter().map(|i| (i["was"].as_str().unwrap(), i["name"].as_str().unwrap(), i["strength"].as_str().unwrap())).collect();
    assert_eq!(shown, [("Paracetamol 500mg", "Paracetamol", "500mg"), ("Vitamin C 1000", "Vitamin C 1000", "")]);
    assert_eq!(s.ok("product", json!({"id": p}))["name"], "Paracetamol 500mg", "looking changes nothing");
    let before = s.app.count("SELECT count(*) FROM audit_log").unwrap();

    s.lock();
    assert_eq!(s.err("products_strength", json!({"list": [yes(&seen[0])]})), "owner_needed");
    s.owner();
    // The second one has no strength yet, so the first one is not saved either.
    assert_eq!(s.err("products_strength", json!({"list": [yes(&seen[0]), yes(&seen[1])]})), "strength_needed");
    let mut nameless = yes(&seen[0]);
    nameless["name"] = json!(" ");
    assert_eq!(s.err("products_strength", json!({"list": [nameless]})), "name_needed");
    assert_eq!(s.ok("product", json!({"id": p}))["strength"], "");
    assert_eq!(s.app.count("SELECT count(*) FROM audit_log").unwrap(), before);

    let mut second = yes(&seen[1]);
    (second["name"], second["strength"]) = (json!("Vitamin C"), json!(" 1000  mg "));
    assert_eq!(s.ok("products_strength", json!({"list": [yes(&seen[0]), second]})), 2);
    let now = s.ok("product", json!({"id": p}));
    assert_eq!((&now["name"], &now["strength"]), (&json!("Paracetamol"), &json!("500mg")));
    assert_eq!(s.ok("search", json!({"query": "vitamin 1000 mg", "limit": 5}))[0]["strength"], "1000 mg");
    assert_eq!(ideas(&mut s), Vec::<Value>::new());

    let old = s.ok("receipts", json!({"query": sold["number"]}))[0].clone();
    assert_eq!(old["lines"][0]["name"], "Paracetamol 500mg", "the receipt stays as it was printed");
    let said = last_change(&mut s);
    assert_eq!((&said["action"], &said["about"], &said["note"]), (&json!("product_strength"), &json!("Vitamin C 1000"), &json!("Vitamin C, 1000 mg")));
}

#[test]
fn a_product_that_changed_in_the_meantime_is_not_overwritten() {
    let mut s = Shop::new();
    let p = old(&mut s, "Paracetamol 500mg");
    let q = old(&mut s, "Zinc 20mg");
    let seen: Vec<Value> = ideas(&mut s).iter().map(yes).collect();
    s.app.execute_raw(&format!("UPDATE product SET name = 'Paracetamol 250mg' WHERE id = '{p}'")).unwrap();
    assert_eq!(s.err("products_strength", json!({"list": seen})), "product_changed");
    assert_eq!(s.ok("product", json!({"id": q}))["strength"], "", "all or nothing");
    s.ok("products_strength", json!({"list": [seen[1]]}));
    assert_eq!(s.err("products_strength", json!({"list": [seen[1]]})), "product_changed", "twice");
}

#[test]
fn two_products_never_become_the_same() {
    let mut s = Shop::new();
    let input = json!({"id": null, "name": "Zinc", "strength": "20 mg", "form": "other", "brand": "", "shelf": "", "low": 0, "zero_rule": "warn",
        "barcodes": [], "units": [{"name": "Piece", "size": 1, "price": 100}]});
    s.ok("save_product", json!({"input": input}));
    old(&mut s, "Aspirin 75mg");
    old(&mut s, "ASPIRIN 75 mg");
    old(&mut s, "zinc 20MG");
    old(&mut s, "Iron 60mg");
    let seen = ideas(&mut s);
    let same: Vec<_> = seen.iter().map(|i| i["same"].as_str().unwrap()).collect();
    assert_eq!(same, ["Aspirin 75mg", "ASPIRIN 75 mg", "", "Zinc 20 mg"], "said before anything is saved");
    let refused = |s: &mut Shop, list: Value| {
        s.owner();
        s.app.call("products_strength", &json!({"list": list})).unwrap_err()
    };
    let e = refused(&mut s, json!([yes(&seen[2]), yes(&seen[3])]));
    assert_eq!((e.code.as_str(), e.about.as_str()), ("would_be_same", "Zinc 20 mg"));
    assert_eq!(refused(&mut s, json!([yes(&seen[0]), yes(&seen[1])])).code, "would_be_same", "both in one go");
    let id = seen[2]["id"].clone();
    assert_eq!(s.ok("product", json!({"id": id}))["strength"], "", "all or nothing");
    // The owner makes them different.
    let mut corrected = yes(&seen[1]);
    corrected["name"] = json!("Aspirin Cardio");
    s.owner();
    assert_eq!(s.ok("products_strength", json!({"list": [yes(&seen[0]), corrected]})), 2);
}

/// Strip and box have their own barcode. Tablets at 100, strips of 10 at 1,000 and boxes of 100 at 9,000.
fn tablets(id: Option<&str>, barcodes: Value, scans: Value) -> Value {
    json!({"input": {"id": id, "name": "Paracetamol", "strength": "500 mg", "form": "tablet", "brand": "", "shelf": "A1", "low": 0, "zero_rule": "warn",
        "barcodes": barcodes, "scans": scans,
        "units": [{"name": "Tablet", "size": 1, "price": 100}, {"name": "Strip", "size": 10, "price": 1000}, {"name": "Box", "size": 100, "price": 9000}]}})
}

fn scanned(s: &mut Shop, code: &str) -> (String, i64) {
    let hit = s.ok("scan", json!({"code": code}));
    let unit = &hit["product"]["units"][hit["unit"].as_u64().unwrap() as usize];
    (hit["product"]["name"].as_str().unwrap().into(), unit["size"].as_i64().unwrap())
}

#[test]
fn every_barcode_sells_its_own_pack() {
    let mut s = Shop::new();
    let p = s.ok("save_product", tablets(None, json!(["0012345678905", "8901000", "00777"]), json!({"0012345678905": 100, "00777": 1})));
    assert_eq!(p["barcodes"], json!(["0012345678905", "00777", "8901000"]));
    assert_eq!(p["scans"], json!({"0012345678905": 100, "00777": 1}));
    for (code, size) in [("0012345678905", 100), ("012345678905", 100), ("12345678905", 100), ("8901000", 10), ("00777", 1)] {
        assert_eq!(scanned(&mut s, code), ("Paracetamol".into(), size), "{code}");
    }
    assert_eq!(s.err("scan", json!({"code": "777"})), "unknown_barcode", "short codes are not numbers");

    // A form or a spreadsheet that does not know about packs keeps them.
    let id = p["id"].as_str().unwrap();
    s.owner();
    let mut input = tablets(Some(id), json!(["0012345678905", "8901000", "555000"]), Value::Null);
    input["input"]["units"][2] = json!({"name": "Box", "size": 120, "price": 9900});
    let p = s.ok("save_product", input);
    assert_eq!(p["scans"], json!({"0012345678905": 120}), "still the box, although it holds more now");
    assert_eq!(scanned(&mut s, "555000").1, 10, "a new one sells the strip");
    assert_eq!(s.err("scan", json!({"code": "00777"})), "unknown_barcode", "taken away");
    assert_eq!(s.err("save_product", tablets(Some(id), json!(["1"]), json!({"1": 7}))), "bad_request", "there is no pack of 7");
}

#[test]
fn a_barcode_without_a_pack_follows_the_usual_one() {
    let mut s = Shop::new();
    let mut input = tablets(None, json!(["8901000"]), Value::Null);
    let all = input["input"]["units"].clone();
    input["input"]["units"] = json!([all[0]]);
    let p = s.ok("save_product", input);
    assert_eq!(scanned(&mut s, "8901000").1, 1);
    let id = p["id"].as_str().unwrap();
    s.owner();
    s.ok("save_product", tablets(Some(id), json!(["8901000"]), Value::Null));
    assert_eq!(scanned(&mut s, "8901000").1, 10, "strips came, as with a product from 1.x");
    // Without strips, a scan sells one tube and not the box of twelve.
    let cream = json!({"id": null, "name": "Cream", "strength": "1%", "form": "cream", "brand": "", "shelf": "", "low": 0, "zero_rule": "warn",
        "barcodes": ["8902000"], "units": [{"name": "Tube", "size": 1, "price": 100}, {"name": "Box", "size": 12, "price": 1000}]});
    s.ok("save_product", json!({"input": cream}));
    assert_eq!(scanned(&mut s, "8902000").1, 1);
}

#[test]
fn a_barcode_belongs_to_one_product_with_or_without_zeros() {
    let mut s = Shop::new();
    s.ok("save_product", tablets(None, json!(["12345678905", "0012345678905", " 12345678905 "]), Value::Null));
    assert_eq!(s.app.count("SELECT count(*) FROM product_barcode").unwrap(), 1, "the same number twice is one barcode");
    let mut zinc = tablets(None, json!(["8901000", "0012345678905"]), Value::Null);
    zinc["input"]["name"] = json!("Zinc");
    let e = s.app.call("save_product", &zinc).unwrap_err();
    assert_eq!((e.code.as_str(), e.about.as_str()), ("barcode_used", "Paracetamol 500 mg"));
    assert_eq!(s.err("scan", json!({"code": "8901000"})), "unknown_barcode", "nothing of it was saved");
    // Two products that came from 1.x like this can still get a new price.
    zinc["input"]["barcodes"] = json!([]);
    let id = s.ok("save_product", zinc.clone())["id"].clone();
    s.app.execute_raw(&format!("INSERT INTO product_barcode VALUES ('0012345678905', '{}', 1)", id.as_str().unwrap())).unwrap();
    (zinc["input"]["id"], zinc["input"]["barcodes"]) = (id, json!(["0012345678905"]));
    s.owner();
    s.ok("save_product", zinc);
    assert_eq!(scanned(&mut s, "0012345678905").0, "Zinc");
}

/// A whole shop after the move: 5,000 products.
#[test]
fn a_big_shop_is_done_in_seconds() {
    let mut s = Shop::new();
    s.app
        .execute_raw(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000)
             INSERT INTO product (id, name, strength, form, brand, shelf, low, zero_rule, created_at) SELECT 'p' || i, 'Medicine Q' || char(65 + i % 26, 65 + i / 26 % 26, 65 + i / 676) || ' ' || i || 'mg', '', 'other', '', '', 0, 'warn', 0 FROM n",
        )
        .unwrap();
    let start = std::time::Instant::now();
    let seen = ideas(&mut s);
    let list: Vec<Value> = seen.iter().map(yes).collect();
    assert_eq!(seen.iter().filter(|i| i["strength"] != "" && i["same"] == "").count(), 5000);
    let ids: Vec<&Value> = seen.iter().map(|i| &i["id"]).collect();
    assert_eq!(s.ok("products_shelf", json!({"ids": ids, "shelf": "A1"})), 5000);
    assert_eq!(s.ok("products_strength", json!({"list": list})), 5000);
    println!("5,000 products: {:?}", start.elapsed());
    assert!(start.elapsed().as_secs() < 20);
    assert_eq!(s.app.count("SELECT count(*) FROM product WHERE shelf = 'A1' AND strength LIKE '%mg'").unwrap(), 5000);
}
