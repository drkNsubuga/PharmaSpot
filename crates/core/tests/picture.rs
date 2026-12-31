mod common;
use base64::{Engine, prelude::BASE64_STANDARD};
use common::Shop;
use serde_json::{Value, json};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsmall";
const JPEG: &[u8] = b"\xff\xd8\xff\xe0other";

fn input(id: Option<&str>, name: &str, picture: Value) -> Value {
    json!({"input": {"id": id, "name": name, "strength": "", "form": "cream", "brand": "", "shelf": "", "low": 0, "zero_rule": "warn",
        "barcodes": [], "units": [{"name": "Tube", "size": 1, "price": 100}], "picture": picture}})
}

#[test]
fn a_new_product_may_have_a_picture_and_only_the_owner_changes_it() {
    let mut shop = Shop::new();
    let p = shop.ok("save_product", input(None, "Balm", json!(BASE64_STANDARD.encode(PNG))));
    let id = p["id"].as_str().unwrap().to_string();
    let first = p["picture"].as_i64().unwrap();
    assert!(first > 0);
    let seen = shop.ok("pictures", json!({"ids": [&id, "unknown"]}));
    assert_eq!(seen, json!({&id: format!("data:image/png;base64,{}", BASE64_STANDARD.encode(PNG))}));

    let change = input(Some(&id), "Balm", json!(BASE64_STANDARD.encode(JPEG)));
    assert_eq!(shop.err("save_product", change.clone()), "owner_needed");
    shop.owner();
    assert!(shop.ok("save_product", change)["picture"].as_i64().unwrap() > first, "screens notice the new picture");
    assert_ne!(shop.ok("save_product", input(Some(&id), "Balm", json!(null)))["picture"], 0, "other changes keep it");
    assert_eq!(shop.ok("save_product", input(Some(&id), "Balm", json!("")))["picture"], 0);
    assert_eq!(shop.ok("pictures", json!({"ids": [&id]})), json!({}));
}

#[test]
fn only_small_real_pictures_are_accepted() {
    let mut shop = Shop::new();
    let large = [JPEG, &[0; 200_001]].concat();
    for (what, content) in [("text", b"<svg onload=alert(1)>".as_slice()), ("a page", b"<html>"), ("too large", &large)] {
        assert_eq!(shop.err("save_product", input(None, what, json!(BASE64_STANDARD.encode(content)))), "not_a_picture", "{what}");
    }
    assert_eq!(shop.err("save_product", input(None, "x", json!("%%"))), "not_a_picture");
    assert_eq!(shop.app.count("SELECT count(*) FROM product").unwrap(), 0, "nothing is half saved");
}

#[test]
fn backups_hold_the_pictures() {
    let at = std::env::temp_dir().join(format!("pharmaspot-pictures-{}", std::process::id()));
    let mut shop = Shop::new();
    shop.app.keep_backups_in(at.clone());
    let p = shop.ok("save_product", input(None, "Balm", json!(BASE64_STANDARD.encode(PNG))));
    let copy = shop.ok("backup_now", json!({}));
    let mut other = pharmaspot_core::App::in_memory(Box::new(|| common::START)).unwrap();
    other.keep_backups_in(at.clone());
    other.call("restore", &json!({"name": copy})).unwrap();
    assert_eq!(other.call("pictures", &json!({"ids": [p["id"]]})).unwrap().as_object().unwrap().len(), 1);
    std::fs::remove_dir_all(at).unwrap();
}
