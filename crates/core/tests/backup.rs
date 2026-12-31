mod common;
use common::{DAY, Shop};
use serde_json::json;
use std::{fs, path::PathBuf};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("pharmaspot-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn names(shop: &mut Shop) -> Vec<String> {
    shop.ok("backups", json!({}))["list"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap().into()).collect()
}

#[test]
fn a_restore_brings_everything_back_and_can_be_undone() {
    let at = folder("undo");
    let mut shop = Shop::new();
    shop.app.keep_backups_in(at.clone());
    let p = shop.product("Paracetamol", "500 mg");
    shop.receive(&p, "B1", "2028-06", 1, 5000);
    let first = shop.ok("backup_now", json!({}));
    shop.sell(&p, 1, 3);
    assert_eq!(shop.stock(&p), 70);

    assert_eq!(shop.err("restore", json!({"name": first})), "owner_needed");
    shop.owner();
    shop.ok("restore", json!({"name": first}));
    assert_eq!(shop.stock(&p), 100, "the sale is gone");
    assert_eq!(shop.err("report_today", json!({})), "owner_needed", "a restore locks the owner's pages");

    let safety = names(&mut shop)[0].clone();
    assert_ne!(json!(safety), first);
    shop.owner();
    shop.ok("restore", json!({"name": safety}));
    assert_eq!(shop.stock(&p), 70, "and back again");
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn a_new_computer_continues_from_a_copy() {
    let at = folder("new");
    let mut old = Shop::new();
    old.app.keep_backups_in(at.clone());
    let p = old.product("Paracetamol", "500 mg");
    let copy = old.ok("backup_now", json!({}));

    let mut new = pharmaspot_core::App::in_memory(Box::new(|| common::START)).unwrap();
    new.keep_backups_in(at.clone());
    new.call("restore", &json!({"name": copy})).unwrap();
    assert_eq!(new.call("product", &json!({"id": p})).unwrap()["name"], "Paracetamol");
    new.call("owner_unlock", &json!({"pin": common::PIN})).unwrap();
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn damaged_and_foreign_files_change_nothing() {
    let at = folder("bad");
    let mut shop = Shop::new();
    shop.app.keep_backups_in(at.clone());
    let p = shop.product("Paracetamol", "500 mg");
    let good = shop.ok("backup_now", json!({}));
    let good = at.join(good.as_str().unwrap());
    let bytes = fs::read(&good).unwrap();
    fs::write(at.join("half.db"), &bytes[..bytes.len() / 2]).unwrap();
    fs::write(at.join("text.db"), "not a shop").unwrap();
    fs::write(at.join("empty.db"), "").unwrap();
    fs::write(at.with_extension("outside.db"), &bytes).unwrap();
    let outside = format!("../{}", at.with_extension("outside.db").file_name().unwrap().to_string_lossy());
    for name in ["half.db", "text.db", "empty.db", "missing.db", &outside] {
        shop.owner();
        assert_eq!(shop.err("restore", json!({"name": name})), "backup_broken", "{name}");
    }
    assert_eq!(shop.stock(&p), 0);
    fs::remove_file(at.with_extension("outside.db")).unwrap();
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn copies_of_thirty_days_and_of_every_month_are_kept() {
    let at = folder("daily");
    let mut shop = Shop::new();
    shop.app.keep_backups_in(at.clone());
    fs::create_dir_all(&at).unwrap();
    fs::write(at.join("my own file.db"), "").unwrap();
    for _ in 0..35 {
        shop.app.backup_if_due().unwrap();
        shop.app.backup_if_due().unwrap();
        shop.wait(DAY);
    }
    let all = names(&mut shop);
    assert_eq!(all.len(), 32, "30 days, the last one of December, and a file that is not ours: {all:?}");
    assert!(all.contains(&"PharmaSpot 2026-12-31 0900 00.db".to_string()), "{all:?}");

    // Somebody presses the button again and again: no older day may disappear.
    for _ in 0..40 {
        shop.wait(1000);
        shop.ok("backup_now", json!({}));
    }
    let after = names(&mut shop);
    let days = |all: &[String]| all.iter().filter_map(|n| n.get(..21).map(str::to_string)).collect::<std::collections::BTreeSet<_>>();
    assert!(days(&all).iter().filter(|d| !d.contains("2027-01-04")).all(|d| days(&after).contains(d)), "{after:?}");
    assert!(after.len() < 45, "and the disk does not fill up: {}", after.len());
    assert!(all.contains(&"PharmaSpot 2027-02-02 0900 00.db".to_string()), "{all:?}");
    assert!(!fs::read_dir(&at).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().ends_with(".part")));
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn a_copy_from_an_older_version_is_brought_up_to_date() {
    let at = folder("older");
    let mut shop = Shop::new();
    shop.app.keep_backups_in(at.clone());
    let p = shop.product("Paracetamol", "500 mg");
    let copy = shop.ok("backup_now", json!({}));
    let old = rusqlite::Connection::open(at.join(copy.as_str().unwrap())).unwrap();
    old.execute_batch(
        "ALTER TABLE product DROP COLUMN vat; ALTER TABLE sale_line DROP COLUMN vat_rate; ALTER TABLE sale_line DROP COLUMN vat; ALTER TABLE refund_line DROP COLUMN vat; DROP TABLE recall; DROP TABLE cash_count; ALTER TABLE product DROP COLUMN unchecked; DROP TABLE cash_move; ALTER TABLE day_close DROP COLUMN cash_to; DROP TRIGGER audit_seen; DROP TRIGGER movement_seen; ALTER TABLE day_close DROP COLUMN sale_to; ALTER TABLE day_close DROP COLUMN refund_to; DROP TABLE product_picture; DROP INDEX movement_disposal; ALTER TABLE product DROP COLUMN counted_at; DROP INDEX sale_old_number; ALTER TABLE sale DROP COLUMN old_number; ALTER TABLE product DROP COLUMN archived; UPDATE setting SET value = json_set(value, '$.country', 'KE', '$.currency', 'KSh') WHERE key = 'shop'; PRAGMA user_version = 1;",
    )
    .unwrap();
    drop(old);
    shop.owner();
    shop.ok("restore", json!({"name": copy}));
    shop.sell(&p, 1, 1);
    assert_eq!(shop.ok("receipts", json!({"query": ""}))[0]["number"], "T1-000001");
    assert_eq!(shop.ok("status", json!({}))["shop"]["currency"], "KES", "the old sign becomes the official code");
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn every_copy_also_goes_to_a_second_folder() {
    let (at, stick) = (folder("second-own"), folder("second-stick"));
    let mut shop = Shop::new();
    shop.app.keep_backups_in(at.clone());
    let path = |p: &std::path::Path| p.display().to_string();
    fs::create_dir_all(&stick).unwrap();
    assert_eq!(shop.err("backup_second", json!({"folder": path(&stick)})), "owner_needed");
    shop.owner();
    assert_eq!(shop.err("backup_second", json!({"folder": path(&stick.join("nothing here"))})), "second_failed");
    shop.owner();
    shop.ok("backup_now", json!({}));
    assert_eq!(shop.err("backup_second", json!({"folder": path(&at)})), "second_same", "the same folder is no second place");
    assert_eq!(shop.ok("report_today", json!({}))["copy_outside_days"], json!(null));

    shop.owner();
    shop.ok("backup_second", json!({"folder": path(&stick)}));
    let own = stick.join("PharmaSpot, Test Pharmacy");
    let count = |p: &std::path::Path| fs::read_dir(p).map_or(0, |d| d.count());
    assert_eq!(count(&own), 1, "the first copy goes there at once");
    shop.wait(DAY);
    let name = shop.ok("backup_now", json!({}));
    assert!(own.join(name.as_str().unwrap()).exists());

    // The stick is taken home. Copies go on, and it catches up when it is back.
    let home = folder("second-home");
    let _ = fs::remove_dir_all(&home);
    fs::rename(&stick, &home).unwrap();
    shop.wait(9 * DAY);
    shop.app.backup_if_due().unwrap();
    let out = shop.app.copy_out_due().unwrap().unwrap();
    assert_eq!(out.run().unwrap_err().code, "second_failed");
    assert!(!stick.exists(), "a missing stick is never made up");
    let second = shop.ok("backups", json!({}))["second"].clone();
    assert_eq!(second["there"], false);
    shop.owner();
    assert_eq!(shop.ok("report_today", json!({}))["copy_outside_days"], 9);
    fs::rename(&home, &stick).unwrap();
    let done = shop.app.copy_out_due().unwrap().unwrap().run().unwrap();
    shop.app.copied_out(&done).unwrap();
    assert!(shop.app.copy_out_due().unwrap().is_none(), "only once");
    assert_eq!(count(&own), 3);
    assert_eq!(shop.ok("report_today", json!({}))["copy_outside_days"], 0);

    // A copy from the stick is a real backup.
    fs::remove_dir_all(&at).unwrap();
    fs::create_dir_all(&at).unwrap();
    fs::copy(own.join(&done), at.join(&done)).unwrap();
    shop.owner();
    shop.ok("restore", json!({"name": done}));
    shop.owner();
    shop.ok("backup_second", json!({"folder": ""}));
    assert_eq!(shop.ok("backups", json!({}))["second"], json!(null));
    for f in [at, stick] {
        fs::remove_dir_all(f).unwrap();
    }
}
