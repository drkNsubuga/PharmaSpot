//! `fixtures/v1-backup.zip` was made by the real PharmaSpot 1.6: 62 sales for 191,950, one held order, a deleted product.
mod common;
use base64::{Engine, prelude::BASE64_STANDARD};
use common::{Shop, cart, cash, id};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};

const REAL: &[u8] = include_bytes!("fixtures/v1-backup.zip");

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
    for (name, content) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn backup(inventory: &str, orders: &str) -> Vec<u8> {
    let inner = zip(&[("databases/inventory.db", inventory.as_bytes()), ("databases/transactions.db", orders.as_bytes())]);
    let sum: String = Sha256::digest(&inner).iter().map(|b| format!("{b:02x}")).collect();
    zip(&[("backup.zip", &inner), ("sha256.txt", sum.as_bytes())])
}

fn read(shop: &mut Shop, file: &[u8]) -> Value {
    shop.ok("v1_read", json!({"file": BASE64_STANDARD.encode(file)}))
}

fn note<'a>(summary: &'a Value, kind: &str) -> &'a Value {
    summary["notes"].as_array().unwrap().iter().find(|n| n["kind"] == kind).unwrap_or(&Value::Null)
}

fn named(shop: &mut Shop, query: &str) -> Value {
    shop.ok("search", json!({"query": query, "limit": 5}))[0].clone()
}

#[test]
fn a_real_backup_comes_over_completely() {
    let mut shop = Shop::new();
    let seen = read(&mut shop, REAL);
    assert_eq!(
        (&seen["shop"], &seen["products"], &seen["sales"], &seen["sales_total"]),
        (&json!("Sunrise & Sons Pharmacy"), &json!(4), &json!(62), &json!(191_950))
    );
    assert_eq!(seen["vat"], "");
    assert_eq!(note(&seen, "unfinished")["count"], 1);
    assert_eq!(note(&seen, "deleted")["names"], json!(["Discontinued Balm"]));
    assert_eq!(note(&seen, "expired")["names"], json!(["Old Cough Syrup"]));
    assert_eq!(note(&seen, "not_counted")["names"], json!(["Consultation"]));
    assert_eq!(note(&seen, "customers")["count"], 1);
    assert_eq!(shop.app.count("SELECT count(*) FROM product").unwrap(), 0, "looking changes nothing");

    assert_eq!(shop.err("v1_import", json!({})), "owner_needed");
    shop.owner();
    shop.ok("v1_import", json!({}));
    assert_eq!(shop.app.count("SELECT sum(total) FROM sale").unwrap(), 191_950);
    assert_eq!(shop.app.count("SELECT sum(net) FROM sale_line").unwrap(), 191_950, "every line has its share, with tax and discount");
    assert_eq!(shop.app.count("SELECT sum(amount) FROM payment").unwrap(), 191_950);
    assert_eq!(shop.app.count("SELECT count(*) FROM payment WHERE method = 'card'").unwrap(), 5);

    let p = named(&mut shop, "paracetamol");
    assert_eq!((&p["name"], &p["units"][0]["price"], &p["expires"]), (&json!("Paracetamol 500mg"), &json!(1000), &json!("2028-06")));
    assert_eq!(named(&mut shop, "vitamin")["name"], "Vitamin B & C \"Forte\"");
    assert_eq!(named(&mut shop, "cough")["alert"], "expired");
    assert_eq!(shop.ok("search", json!({"query": "balm", "limit": 5})), json!([]), "deleted products cannot be sold");
    assert_eq!(shop.ok("popular", json!({}))[0]["name"], "Paracetamol 500mg", "best sellers from the first minute");
    assert_eq!(shop.ok("status", json!({}))["shop"]["phone"], "0700 000 000");
    // 1.6 had already taken the sold pieces off: 120 minus what was sold.
    let left = 120 - shop.app.count("SELECT sum(l.qty) FROM sale_line l JOIN product p ON p.id = l.product_id WHERE p.name LIKE 'Para%'").unwrap();
    assert_eq!(p["stock"], left);
}

#[test]
fn old_and_new_sales_live_together() {
    let mut shop = Shop::new();
    read(&mut shop, REAL);
    shop.owner();
    shop.ok("v1_import", json!({}));
    let p = named(&mut shop, "paracetamol");
    let (product, before) = (p["id"].as_str().unwrap().to_string(), p["stock"].as_i64().unwrap());
    let new = shop.ok("sale_complete", json!({"id": id(), "cart": cart(&[(&product, 0, 1)]), "pay": cash(1000)}));
    assert_eq!(new["number"], "T1-000001", "new receipts start at 1");
    assert_eq!(shop.ok("receipts", json!({"query": ""}))[0]["number"], "T1-000001");
    shop.owner();
    assert_eq!(shop.ok("cash_check", json!({}))["sales"], 1000, "old money is not in the drawer");

    let old = shop.ok("receipts", json!({"query": "1650000003"}))[0].clone();
    assert_eq!(old["number"], "1650000003", "found by the number on the old receipt");
    let line = json!({"line_id": old["lines"][0]["id"], "qty": 1});
    shop.owner();
    let back = shop.ok("refund", json!({"input": {"sale_id": old["id"], "lines": [line], "reason": "wrong_item", "to_shelf": true}}));
    assert_eq!(back["total"], 1000);
    assert_eq!(shop.stock(&product), before - 1 + 1, "what comes back is counted again");
    shop.owner();
    assert_eq!(shop.err("v1_import", json!({})), "v1_not_empty", "never twice");
}

#[test]
fn old_pictures_come_one_by_one() {
    let mut shop = Shop::new();
    assert_eq!(read(&mut shop, REAL)["pictures"], 2);
    shop.owner();
    shop.ok("v1_import", json!({}));
    shop.lock(); // the owner went back to selling
    let mut seen = 0;
    // The screen makes each one small. What is not a picture is sent back empty.
    while let Some(content) = shop.ok("v1_next_picture", json!({}))["content"].as_str().map(String::from) {
        seen += 1;
        let real = BASE64_STANDARD.decode(&content).unwrap().starts_with(b"\x89PNG");
        shop.ok("v1_save_picture", json!({"content": if real { content.as_str() } else { "" }}));
    }
    assert_eq!(seen, 2);
    assert_ne!(named(&mut shop, "paracetamol")["picture"], 0);
    assert_eq!(named(&mut shop, "vitamin")["picture"], 0);
    assert_eq!(shop.ok("v1_next_picture", json!({})), Value::Null);
}

#[test]
fn a_picture_name_cannot_leave_the_folder() {
    let folder = std::env::temp_dir().join(format!("pharmaspot-v1-pictures-{}", std::process::id()));
    let (tables, uploads) = (folder.join("server/databases"), folder.join("uploads"));
    std::fs::create_dir_all(&tables).unwrap();
    std::fs::create_dir_all(&uploads).unwrap();
    std::fs::write(folder.join("secret.png"), "secret").unwrap();
    std::fs::write(uploads.join("ok.png"), "fine").unwrap();
    let row = |id: i64, img: &str| json!({"_id": id, "name": format!("P{id}"), "price": "5", "img": img}).to_string();
    let rows = [row(1, "../secret.png"), row(2, "..\\secret.png"), row(3, "C:secret.png"), row(4, "gone.png"), row(5, "ok.png"), row(6, "")];
    std::fs::write(tables.join("inventory.db"), rows.join("\n")).unwrap();
    let mut shop = Shop::new();
    shop.app.look_for_v1_in(tables);
    assert_eq!(shop.ok("v1_read", json!({"file": null}))["pictures"], 2);
    shop.owner();
    shop.ok("v1_import", json!({}));
    assert_eq!(shop.ok("v1_next_picture", json!({}))["content"], BASE64_STANDARD.encode("fine"));
    shop.ok("v1_save_picture", json!({"content": ""}));
    assert_eq!(shop.ok("v1_next_picture", json!({})), Value::Null, "the missing file is skipped");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn awkward_data_from_older_versions() {
    let inventory = [
        json!({"_id": 1, "name": "Zinc", "barcode": 12345678905_i64, "price": "500", "quantity": "10", "stock": 1, "minStock": "3", "expirationDate": "31-May-2028"}),
        json!({"_id": 2, "name": "zinc", "barcode": 12345678905_i64, "price": "600", "quantity": "-4", "stock": 1}),
        json!({"_id": 3, "name": "", "barcode": null, "price": "", "quantity": "7.9", "stock": 1}),
        json!({"_id": 1, "name": "Zinc", "barcode": 12345678905_i64, "price": "550", "quantity": "8", "stock": 1, "expirationDate": "31-May-2028"}),
        json!({"_id": 4, "name": "Gone", "price": "1", "quantity": "1"}),
        json!({"$$deleted": true, "_id": 4}),
    ];
    let orders = [
        json!({"_id": 9, "status": 1, "total": "825.00", "date": "2026-12-01 10:00:00", "items": [{"id": 1, "product_name": "Zinc", "price": "550", "quantity": 1.5}], "payment_type": 3}),
        json!({"_id": 10, "status": 1, "total": "nothing", "date": "2026-12-01", "items": []}),
    ];
    let lines = |rows: &[Value]| rows.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("\n");
    let file = backup(&(lines(&inventory) + "\n{damaged"), &lines(&orders));
    let mut shop = Shop::new();
    let seen = read(&mut shop, &file);
    assert_eq!((&seen["products"], &seen["sales"], &seen["sales_total"]), (&json!(3), &json!(1), &json!(825)));
    for (kind, count) in [("damaged", 1), ("same_name", 1), ("same_barcode", 1), ("below_zero", 1), ("no_price", 1), ("unreadable_sale", 1)] {
        assert_eq!(note(&seen, kind)["count"], count, "{kind}: {seen}");
    }
    shop.owner();
    shop.ok("v1_import", json!({}));
    // 1.x lost the zeros in front. The scanner still sends them.
    for code in ["12345678905", "012345678905", "0012345678905"] {
        let hit = shop.ok("scan", json!({"code": code}));
        assert_eq!(
            (&hit["product"]["name"], &hit["product"]["stock"], &hit["product"]["units"][0]["price"]),
            (&json!("Zinc"), &json!(8), &json!(550)),
            "{code}"
        );
    }
    let nameless = named(&mut shop, "product 3");
    assert_eq!(nameless["stock"], 7);
    assert_eq!(shop.err("sale_quote", json!({"cart": cart(&[(nameless["id"].as_str().unwrap(), 0, 1)])})), "no_price", "nothing is given away");
    assert_eq!(shop.ok("receipts", json!({"query": "zinc"}))[0]["paid"][0]["method"], "card");
}

#[test]
fn damaged_and_foreign_files_change_nothing() {
    let mut shop = Shop::new();
    let mut flipped = REAL.to_vec();
    let middle = flipped.len() / 2;
    flipped[middle] ^= 0xff;
    let inner = zip(&[("databases/inventory.db", b"")]);
    for (what, file) in [
        ("cut", REAL[..REAL.len() / 2].to_vec()),
        ("changed", flipped),
        ("text", b"hello".to_vec()),
        ("another zip", zip(&[("photo.db", b"x")])),
        ("wrong checksum", zip(&[("backup.zip", &inner), ("sha256.txt", b"00")])),
        ("no products", backup("", "").into_iter().rev().collect()),
    ] {
        assert_eq!(shop.err("v1_read", json!({"file": BASE64_STANDARD.encode(file)})), "v1_broken", "{what}");
    }
    assert_eq!(shop.err("v1_read", json!({"file": "%%%"})), "v1_broken");
    assert_eq!(shop.ok("v1_read", json!({"file": null})), Value::Null, "no 1.x on this computer");
    shop.owner();
    assert_eq!(shop.err("v1_import", json!({})), "v1_broken");
}

#[test]
fn finds_1x_on_this_computer_and_only_reads_it() {
    let folder = std::env::temp_dir().join(format!("pharmaspot-v1-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let inventory = json!({"_id": 1, "name": "Zinc", "price": "500", "quantity": "10", "stock": 1}).to_string();
    std::fs::write(folder.join("inventory.db"), &inventory).unwrap();
    let mut shop = Shop::new();
    shop.app.look_for_v1_in(folder.clone());
    assert_eq!(shop.ok("v1_read", json!({"file": null}))["products"], 1);
    shop.owner();
    shop.ok("v1_import", json!({}));
    assert_eq!(std::fs::read_to_string(folder.join("inventory.db")).unwrap(), inventory);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_shop_from_before_the_update_keeps_working() {
    let folder = std::env::temp_dir().join(format!("pharmaspot-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("shop.db");
    let old = rusqlite::Connection::open(&path).unwrap();
    old.execute_batch(include_str!("../src/schema.sql")).unwrap();
    old.execute_batch("PRAGMA user_version = 1; INSERT INTO sale VALUES ('00000000-0000-4000-8000-000000000001', 1, 5, 100, 0, 100);").unwrap();
    drop(old);
    let app = pharmaspot_core::App::open(&path).unwrap();
    assert_eq!(app.count("PRAGMA user_version").unwrap(), 10);
    assert_eq!(app.count("SELECT count(*) FROM sale WHERE old_number = ''").unwrap(), 1);
    assert!(folder.join("shop.before-update.db").exists(), "the shop as it was is kept");
    drop(app);
    assert_eq!(pharmaspot_core::App::open(&path).unwrap().count("SELECT total FROM sale").unwrap(), 100);
    std::fs::remove_dir_all(folder).unwrap();
}

/// 1.x added VAT to its prices at the till. Here the price is what the customer pays, so the shop would earn less.
#[test]
fn a_shop_that_charged_vat_hears_about_it() {
    let folder = std::env::temp_dir().join(format!("pharmaspot-v1-vat-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("inventory.db"), json!({"_id": 1, "name": "Soap", "price": "1000", "quantity": "1", "stock": 1}).to_string()).unwrap();
    let mut shop = Shop::new();
    shop.app.look_for_v1_in(folder.clone());
    assert_eq!(shop.ok("v1_read", json!({"file": null}))["vat"], "", "no settings");
    for (charge, percent, want) in [
        (json!(true), json!("18"), "18"),
        (json!("on"), json!(16.5), "16.5"),
        (json!(false), json!("18"), ""),
        (Value::Null, json!("18"), ""),
        (json!(true), json!("0"), ""),
        (json!(true), json!(""), ""),
    ] {
        let settings = json!({"_id": 1, "settings": {"store": "S", "charge_tax": charge, "percentage": percent}}).to_string();
        std::fs::write(folder.join("settings.db"), settings).unwrap();
        assert_eq!(shop.ok("v1_read", json!({"file": null}))["vat"], want, "{charge} {percent}");
    }
    let settings = json!({"_id": 1, "settings": {"charge_tax": true, "percentage": "18"}}).to_string();
    std::fs::write(folder.join("settings.db"), settings).unwrap();
    shop.ok("v1_read", json!({"file": null}));
    shop.owner();
    assert_eq!(shop.ok("v1_import", json!({}))["vat"], "18");
    assert_eq!(named(&mut shop, "soap")["units"][0]["price"], 1000, "a price never changes by itself");
    std::fs::remove_dir_all(folder).unwrap();
}

/// A large shop: 5,000 products and 60,000 sales.
#[test]
fn years_of_sales_come_over_in_seconds() {
    let inventory: String = (0..5000)
        .map(|i| {
            json!({"_id": i, "name": format!("Medicine {i}"), "barcode": 7_000_000_000_i64 + i, "price": "1500", "quantity": "50", "stock": 1}).to_string()
                + "\n"
        })
        .collect();
    let orders: String = (0..60_000_i64)
        .map(|i| {
            let items: Vec<Value> = (0..2).map(|k| json!({"id": (i * 7 + k) % 5000, "product_name": "M", "price": "1500", "quantity": 1})).collect();
            let date = jiff::Timestamp::from_millisecond(common::START - (60_000 - i) * 600_000).unwrap().to_string();
            json!({"_id": 1_600_000_000 + i, "status": 1, "total": "3000.00", "paid": "3000", "date": date, "items": items, "payment_type": "Cash"}).to_string()
                + "\n"
        })
        .collect();
    let file = backup(&inventory, &orders);
    let mut shop = Shop::new();
    let start = std::time::Instant::now();
    assert_eq!(read(&mut shop, &file)["sales_total"], 180_000_000);
    let seen = start.elapsed();
    shop.owner();
    shop.ok("v1_import", json!({}));
    println!("read in {seen:?}, everything in {:?}", start.elapsed());
    assert_eq!(shop.app.count("SELECT sum(total) FROM sale").unwrap(), 180_000_000);
    assert!(start.elapsed().as_secs() < 60);
}
