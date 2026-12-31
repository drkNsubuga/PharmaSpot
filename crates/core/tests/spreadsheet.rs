//! Products from a spreadsheet, and the data of the shop back out. A wrong price or a lost batch must never slip in.
mod common;
use base64::{Engine, prelude::BASE64_STANDARD};
use common::{DAY, Shop, cart, cash, id};
use serde_json::{Value, json};
use std::time::Instant;

fn read(s: &mut Shop, file: &[u8]) -> Value {
    s.owner();
    s.ok("sheet_read", json!({"file": BASE64_STANDARD.encode(file), "words": words()}))
}

fn words() -> Value {
    json!([
        {"text": "Medicine name", "key": "name"}, {"text": "Prix d’une seule unité", "key": "price"}, {"text": "Units in a strip", "key": "strip_size"},
        {"text": "Price of a strip", "key": "strip_price"}, {"text": "Units in a box", "key": "box_size"}, {"text": "Price of a box", "key": "box_price"},
        {"text": "Counted in", "key": "stock_pack"}, {"text": "When the count says zero", "key": "zero"}, {"text": "Warn below (single units)", "key": "low"},
        {"text": "Block the sale", "key": "block"}, {"text": "Comprimé", "key": "tablet"}, {"text": "Comprimé", "key": "Tablet"}, {"text": "Plaquette", "key": "Strip"}
    ])
}

/// Reads the file and uses the columns as they were recognised.
fn check(s: &mut Shop, file: &[u8]) -> Value {
    let found = read(s, file);
    let columns: Vec<Value> = found["columns"].as_array().unwrap().iter().map(|c| c["field"].clone()).collect();
    s.ok("sheet_check", json!({"columns": columns}))
}

fn numbers(c: &Value) -> [i64; 4] {
    ["products", "batches", "there", "problem_rows"].map(|k| c[k].as_i64().unwrap())
}

/// "4 no_number 5/10"
fn problems(c: &Value) -> Vec<String> {
    c["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| format!("{} {} {}", p["row"], p["code"].as_str().unwrap(), p["about"].as_str().unwrap()).trim().into())
        .collect()
}

fn notes(c: &Value) -> Vec<String> {
    c["notes"].as_array().unwrap().iter().map(|n| format!("{} {}", n["count"], n["kind"].as_str().unwrap())).collect()
}

/// Everything about products and stock, to see that nothing changed.
fn all(s: &mut Shop) -> Value {
    s.owner();
    s.ok("stock_list", json!({"query": ""}))
}

const HEAD: &str = "Medicine name,Strength,Form,Brand,Shelf,Barcode,Price,Units in a strip,Price of a strip,Stock,Counted in,Batch,Expiry date,Cost\n";

fn sheet(rows: &str) -> Vec<u8> {
    format!("{HEAD}{rows}").into_bytes()
}

#[test]
fn products_come_in_with_their_stock_and_can_be_sold() {
    let mut s = Shop::new();
    let file = sheet(
        "Paracetamol,500 mg,Comprimé,Panadol,A2,0012345678905,100,10,900,34,Plaquette,p63,05/2028,650\n\
         Paracetamol,500 mg,tablet,Panadol,,,,,,5,strip,P71,31/08/2027,\n\
         Hydrocortisone,1%,cream,,D4,,\"6,000\",,,,,,,\n",
    );
    let seen = check(&mut s, &file);
    assert_eq!(numbers(&seen), [2, 2, 0, 0]);
    assert_eq!(seen["first"][0]["units"], json!([{"name": "Tablet", "size": 1, "price": 100}, {"name": "Strip", "size": 10, "price": 900}]));
    assert_eq!(seen["first"][0]["batches"][0], json!({"code": "P63", "expires": "2028-05", "qty": 340, "cost": 650, "cost_size": 10}));
    assert_eq!(all(&mut s), json!([]), "looking saves nothing");

    s.owner();
    assert_eq!(numbers(&s.ok("sheet_import", json!({}))), [2, 2, 0, 0]);
    s.lock();
    let hit = s.ok("scan", json!({"code": "0012345678905"}));
    let p = &hit["product"];
    assert_eq!((p["stock"].as_i64(), p["batch"].as_str(), p["shelf"].as_str(), p["unchecked"].as_bool()), (Some(390), Some("P71"), Some("A2"), Some(false)));
    assert_eq!(hit["unit"], 1, "a scan sells the strip");
    let product = p["id"].as_str().unwrap().to_string();
    let sold = s.ok("sale_complete", json!({"id": id(), "cart": cart(&[(&product, 1, 1)]), "pay": cash(900)}));
    assert_eq!((sold["total"].as_i64(), sold["lines"][0]["batches"].as_str()), (Some(900), Some("P71 08/2027")));
    assert_eq!(s.app.count("SELECT count(*) FROM stock_movement WHERE kind = 'count' AND ref = 'import'").unwrap(), 2);
    assert_eq!(s.app.count("SELECT count(*) FROM batch b WHERE qty <> (SELECT sum(qty) FROM stock_movement WHERE batch_id = b.id)").unwrap(), 0);
    assert_eq!(s.ok("search", json!({"query": "hydro", "limit": 5}))[0]["units"][0], json!({"name": "Tube", "size": 1, "price": 6000}));
}

#[test]
fn the_same_file_twice_changes_nothing() {
    let mut s = Shop::new();
    let old = s.product("Ibuprofen", "400 mg");
    let file = sheet("Zinc,20 mg,tablet,,B1,77,100,10,1000,8,,Z1,05/2028,50\nibuprofen,400mg,tablet,,NEW SHELF,,999,,,500,,X,05/2028,1\n");
    assert_eq!(numbers(&check(&mut s, &file)), [1, 1, 1, 0]);
    s.ok("sheet_import", json!({}));
    assert_eq!(s.err("sheet_import", json!({})), "sheet_gone", "a second click");
    let after = all(&mut s);
    let mine = s.ok("product", json!({"id": old}));
    assert_eq!(
        (mine["stock"].as_i64(), mine["shelf"].as_str(), mine["units"][0]["price"].as_i64()),
        (Some(0), Some("A1"), Some(100)),
        "never changed silently"
    );

    let again = check(&mut s, &file);
    assert_eq!((numbers(&again), problems(&again).len()), ([0, 0, 2, 0], 0));
    assert_eq!(s.err("sheet_import", json!({})), "sheet_changed", "nothing to bring in");
    assert_eq!(all(&mut s), after);

    // It was sold out and taken off the list. The file must not bring it back by itself.
    let zinc = s.ok("search", json!({"query": "zinc", "limit": 1}))[0]["id"].clone();
    s.ok("count_apply", json!({"lines": [{"product_id": zinc, "qty": 0}], "reason": "Missing"}));
    s.ok("product_retire", json!({"id": zinc, "retired": true}));
    let c = check(&mut s, &file);
    assert_eq!((numbers(&c), problems(&c)), ([0, 0, 1, 1], vec!["2 retired".to_string()]));
}

#[test]
fn every_problem_has_a_row_and_a_reason() {
    let mut s = Shop::new();
    s.product("Known", "1 g"); // its barcode is Known1g
    let c = check(
        &mut s,
        &sheet(
            ",5 mg,tablet,,,,100,,,,,,,\n\
             A,,tablet,,,,,,,,,,,\n\
             B,,tablet,,,,abc,,,1.5,,,soon,\n\
             C,,tablet,,,8.90123E+12,100.50,,,,,,,\n\
             D,,tablet,,,Known1g,1.500,,,,,,,\n\
             E,,tablet,,,55,0,10,900,,,,,\n\
             F,,tablet,,,55,100,,900,,,,,\n\
             G,,cream,,,,100,10,900,5,box,,,\n\
             H,,tablet,,,,100,1,900,,,,,\n\
             I,05-Oct,tablet,,,,#N/A,,,-3,,,,\n\
             J,,tablet,,,,=1+1,,,9999999,strip,,,\n",
        ),
    );
    assert_eq!(
        problems(&c),
        [
            "2 name_needed",
            "3 price_needed Tablet",
            "4 no_number abc",
            "4 bad_expiry soon",
            "4 not_whole 1.5",
            "5 decimals 100.50",
            "5 barcode_lost 8.90123E+12",
            "6 unclear 1.500",
            "6 barcode_used Known 1 g",
            "7 price_needed Tablet",
            "8 size_needed Strip",
            "8 barcode_used E",
            "9 strip_form",
            "9 stock_pack Box",
            "10 size_wrong Strip",
            "11 became_date 05-Oct",
            "11 broken_cell #N/A",
            "11 not_whole -3",
            "12 no_number =1+1",
            "12 stock_pack Strip"
        ]
    );
    assert_eq!(numbers(&c), [0, 0, 0, 11]);
    assert_eq!(s.err("sheet_import", json!({})), "sheet_changed");
}

#[test]
fn rows_of_one_product_belong_together() {
    let mut s = Shop::new();
    let c = check(
        &mut s,
        &sheet(
            "Good,,tablet,,,,100,,,5,,A,05/2028,\n\
             Half,,tablet,,,,100,,,5,,A,05/2028,\n\
             Half,,tablet,,,,,,,5,,B,99/2028,\n\
             Price,,tablet,,,,100,,,5,,A,05/2028,\n\
             Price,,tablet,,,,120,,,5,,B,05/2028,\n\
             Twice,,tablet,,,,100,,,5,,A,05/2028,\n\
             Twice,,tablet,,,,100,,,5,,A,05/2028,\n\
             Again,,tablet,,,,100,,,,,,,\n\
             again,,TABLETS,,,,100,,,,,,,\n",
        ),
    );
    assert_eq!(numbers(&c), [1, 1, 0, 8]);
    let expected = ["3 with_row 4", "4 bad_expiry 99/2028", "5 with_row 6", "6 differs 5", "7 with_row 8", "8 same_batch 7", "9 with_row 10", "10 repeated 9"];
    assert_eq!(problems(&c), expected);
    s.ok("sheet_import", json!({}));
    assert_eq!(s.app.count("SELECT count(*) FROM product").unwrap(), 1, "no product comes in without one of its batches");
}

#[test]
fn what_needs_a_look_is_said_before() {
    let mut s = Shop::new();
    let c = check(
        &mut s,
        &sheet(
            "Old,,tablet,,,,100,,,5,,A,11/2026,10\nNever,,pessary,,,,100,,,5,,,,\nEmpty,,tablet,,,,100,,,,,B,05/2028,\nNone,,tablet,,,,100,,,0,,B,05/2028,\n",
        ),
    );
    assert_eq!((numbers(&c), notes(&c)), ([4, 2, 0, 0], ["1 expired", "1 other_form", "1 no_expiry", "1 no_cost", "1 left_out"].map(String::from).to_vec()));
    s.ok("sheet_import", json!({}));
    let old = s.ok("search", json!({"query": "old", "limit": 1}))[0].clone();
    assert_eq!((old["stock"].as_i64(), old["expired_stock"].as_i64()), (Some(0), Some(5)));
    let sale = json!({"id": id(), "cart": cart(&[(old["id"].as_str().unwrap(), 0, 1)]), "pay": cash(100)});
    assert_eq!(s.err("sale_complete", sale), "expired", "expired stock comes in, but nobody can sell it");
}

#[test]
fn only_the_owner_and_only_what_was_seen() {
    let mut s = Shop::new();
    let file = sheet("Zinc,20 mg,tablet,,,,100,,,,,,,\nIron,,tablet,,,,100,,,,,,,\n");
    let read = json!({"file": BASE64_STANDARD.encode(&file), "words": []});
    let input = json!({"input": {"what": "sales", "period": "month", "from": "", "to": "", "words": {}, "mirrored": false}});
    for (name, args) in [("sheet_read", read.clone()), ("sheet_check", json!({"columns": []})), ("sheet_import", json!({})), ("sheet_export", input)] {
        assert_eq!(s.err(name, args), "owner_needed", "{name}");
    }
    s.owner();
    assert_eq!(s.err("sheet_check", json!({"columns": ["name"]})), "sheet_gone");
    assert_eq!(s.err("sheet_import", json!({})), "sheet_gone");
    s.ok("sheet_read", read.clone());
    assert_eq!(s.err("sheet_import", json!({})), "sheet_changed", "nobody has seen the products");
    for (columns, code) in
        [(json!(["name", "strength"]), "sheet_columns"), (json!(["name", "price", "price"]), "sheet_twice"), (json!(["name", "price", "evil"]), "sheet_twice")]
    {
        assert_eq!(s.err("sheet_check", json!({"columns": columns})), code);
    }
    check(&mut s, &file);
    s.product("Zinc", "20mg"); // a cashier adds it at this moment
    s.owner();
    assert_eq!(s.err("sheet_import", json!({})), "sheet_changed");
    assert_eq!(s.app.count("SELECT count(*) FROM product").unwrap(), 1);
    s.wait(120_000);
    assert_eq!(s.err("sheet_import", json!({})), "owner_needed", "the owner went away");
}

/// Everything or nothing, also when the database refuses in the middle.
#[test]
fn a_failure_in_the_middle_leaves_nothing_behind() {
    let mut s = Shop::new();
    check(&mut s, &sheet("One,,tablet,,,,100,,,5,,A,05/2028,\nTwo,,tablet,,,,100,,,5,,B,05/2028,\n"));
    s.app.execute_raw("CREATE TRIGGER broken BEFORE INSERT ON batch WHEN NEW.code = 'B' BEGIN SELECT RAISE(ABORT, 'disk'); END").unwrap();
    assert_eq!(s.err("sheet_import", json!({})), "database");
    for table in ["product", "product_unit", "batch", "stock_movement"] {
        assert_eq!(s.app.count(&format!("SELECT count(*) FROM {table}")).unwrap(), 0, "{table}");
    }
    s.app.execute_raw("DROP TRIGGER broken").unwrap();
    assert_eq!(numbers(&s.ok("sheet_import", json!({}))), [2, 2, 0, 0], "and it can be tried again");
}

#[test]
fn a_copy_is_made_first() {
    let folder = std::env::temp_dir().join(format!("pharmaspot-sheet-{}", id()));
    let mut s = Shop::new();
    s.app.keep_backups_in(folder.clone());
    check(&mut s, &sheet("One,,tablet,,,,100,,,5,,A,05/2028,\n"));
    s.ok("sheet_import", json!({}));
    let copy = s.ok("backups", json!({}))["list"][0]["name"].clone();
    s.ok("restore", json!({"name": copy}));
    assert_eq!(s.app.count("SELECT count(*) FROM product").unwrap(), 0, "the copy is from before the import");
    std::fs::remove_dir_all(folder).unwrap();
}

/// A file that Excel itself wrote, with everything Excel does to numbers and dates.
#[test]
fn a_real_file_from_excel() {
    let mut s = Shop::new();
    let file = include_bytes!("fixtures/excel.xlsx");
    let found = read(&mut s, file);
    let fields: Vec<&str> = found["columns"].as_array().unwrap().iter().map(|c| c["field"].as_str().unwrap()).collect();
    let want = ["name", "strength", "form", "brand", "shelf", "low", "barcode", "pack", "price", "strip_price", "stock", "batch", "expires", "cost", ""];
    assert_eq!((found["heading_row"].as_i64(), found["rows"].as_i64(), fields), (Some(3), Some(4), want.to_vec()));
    let c = check(&mut s, file);
    assert_eq!(numbers(&c), [3, 2, 0, 1]);
    assert_eq!(problems(&c), ["7 became_date 2026-10-05", "7 broken_cell #DIV/0!", "7 not_whole 12.5"]);
    let first = &c["first"];
    assert_eq!((first[0]["units"][0]["price"].as_i64(), first[0]["barcodes"][0].as_str()), (Some(110), Some("8901234567890")), "a formula, and a long number");
    assert_eq!(first[0]["batches"][0], json!({"code": "P63", "expires": "2028-05", "qty": 340, "cost": 65, "cost_size": 1}));
    assert_eq!((first[1]["name"].as_str(), first[1]["barcodes"][0].as_str()), (Some("Hydrocortisone 1%"), Some("0012345678905")));
    assert_eq!((first[1]["units"][0]["name"].as_str(), first[1]["batches"][0]["code"].as_str()), (Some("Tube 15 g"), Some("007")));
    assert_eq!((first[2]["name"].as_str(), first[2]["barcodes"][0].as_str()), (Some("=Vitamin C 100 mg"), Some("0012")));
}

fn vat_on(s: &mut Shop) {
    s.owner();
    let mut shop = s.ok("status", json!({}))["shop"].clone();
    shop["vat_rate"] = json!(1650);
    s.ok("save_shop", json!({"shop": shop}));
}

#[test]
fn vat_is_marked_only_where_the_file_says_so() {
    let mut s = Shop::new();
    let file = "name,price,vat,form,batch,stock\nSoap,100,yes,,A,1\nSoap,,,,B,1\nSoda,100,With VAT,,,\nZinc,100,no,,,\nIron,100,,,,\nOdd,100,18%,,,\nTwo,100,yes,,A,1\nTwo,,no,,B,1\n";
    let c = check(&mut s, file.as_bytes());
    assert_eq!((numbers(&c), problems(&c)), ([4, 2, 0, 3], vec!["7 vat_unknown 18%".to_string(), "8 with_row 9".into(), "9 differs 8".into()]));
    s.ok("sheet_import", json!({}));
    let marked: Vec<Value> = all(&mut s).as_array().unwrap().iter().filter(|p| p["vat"] == true).map(|p| p["name"].clone()).collect();
    assert_eq!(marked, ["Soap", "Soda"]);
}

fn export(s: &mut Shop, what: &str, period: (&str, &str, &str)) -> (Value, Vec<u8>) {
    s.owner();
    let words = json!({"name": "Medicine name", "pack": "Unit", "vat_yes": "Yes", "vat_no": "No", "price": "Prix d’une seule unité", "strip_size": "Units in a strip", "strip_price": "Price of a strip",
        "box_size": "Units in a box", "box_price": "Price of a box", "zero": "When the count says zero", "low": "Warn below (single units)",
        "block": "Block the sale", "stock_pack": "Counted in", "file_sales": "Sales / <all>"});
    let input = json!({"what": what, "period": period.0, "from": period.1, "to": period.2, "words": words, "mirrored": false});
    let file = s.ok("sheet_export", json!({"input": input}));
    let content = BASE64_STANDARD.decode(file["content"].as_str().unwrap()).unwrap();
    (file, content)
}

/// Rows of a file as our own import shows them: the first three of each column.
fn columns(s: &mut Shop, file: &[u8]) -> Vec<(String, Vec<String>)> {
    let list = read(s, file)["columns"].as_array().unwrap().clone();
    let text = |v: &Value| v.as_str().unwrap().to_string();
    list.iter().map(|c| (text(&c["heading"]), c["examples"].as_array().unwrap().iter().map(text).collect())).collect()
}

#[test]
fn products_go_out_and_into_another_shop_without_a_loss() {
    let mut s = Shop::new();
    vat_on(&mut s);
    let strange = json!({"input": {"id": null, "name": "=cmd|' /C calc'!A0", "strength": "+1", "form": "other", "brand": "@SUM(1)", "shelf": "-A1", "low": 3,
        "zero_rule": "block", "vat": true, "barcodes": ["0012", "A-7"], "scans": {"A-7": 12}, "units": [{"name": "Kit & <co>", "size": 1, "price": 5}, {"name": "Box", "size": 12, "price": 50}]}});
    s.owner();
    s.ok("save_product", strange);
    s.product("Paracetamol", "500 mg");
    s.owner();
    s.ok(
        "save_product",
        json!({"input": {"id": null, "name": "Zinc", "strength": "20 mg", "form": "tablet", "brand": "", "shelf": "", "low": 0, "zero_rule": "warn",
        "barcodes": ["6009000000011", "6009000000028", "6009000000035"], "scans": {"6009000000011": 1, "6009000000035": 100},
        "units": [{"name": "Tablet", "size": 1, "price": 100}, {"name": "Strip", "size": 10, "price": 900}, {"name": "Box", "size": 100, "price": 8000}]}}),
    );
    let (file, content) = export(&mut s, "products", ("month", "", ""));
    assert_eq!((file["name"].as_str(), file["rows"].as_i64()), (Some("PharmaSpot fileproducts 2026-12-30.xlsx"), Some(3)));

    let mut other = Shop::new();
    let c = check(&mut other, &content);
    assert_eq!((numbers(&c), problems(&c), notes(&c)), ([3, 0, 0, 0], vec![], vec![]));
    other.ok("sheet_import", json!({}));
    let bare = |mut list: Value| {
        for p in list.as_array_mut().unwrap() {
            p.as_object_mut().unwrap().remove("id");
            p.as_object_mut().unwrap().remove("unchecked");
        }
        list
    };
    assert_eq!(bare(all(&mut other)), bare(all(&mut s)));
}

#[test]
fn stock_goes_out_by_batch() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "007", "05/2028", 2, 6500);
    s.receive(&p, "B2", "01/2027", 1, 7000);
    s.ok("recall_start", json!({"product": p, "code": "B2"}));
    s.wait(5 * 30 * DAY);
    s.app.clock_right().unwrap(); // closed for long, and the date is right
    let (file, content) = export(&mut s, "stock", ("month", "", ""));
    assert_eq!(file["rows"], 2);
    let c = columns(&mut s, &content);
    let of = |name: &str| c.iter().find(|(h, _)| h == name).unwrap().1.clone();
    assert_eq!(of("batch"), ["B2", "007"], "first to expire first, and zeros stay");
    assert_eq!((of("expires"), of("stock")), (vec!["2027-01-31".into(), "2028-05-31".into()], vec!["100".into(), "200".into()]));
    assert_eq!(
        (of("batch_cost"), of("batch_cost_size"), of("state")),
        (vec!["7000".to_string(), "6500".into()], vec!["100".to_string(), "100".into()], vec!["recalled".to_string(), "good".into()])
    );
}

#[test]
fn sales_go_out_with_refunds_and_add_up() {
    let mut s = Shop::new();
    vat_on(&mut s);
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "A", "05/2028", 2, 6500);
    s.owner();
    s.ok("products_vat", json!({"ids": [p], "vat": true}));
    s.lock();
    let mut discount = cart(&[(&p, 1, 3), (&p, 0, 1)]);
    discount["percent"] = json!(10);
    let pay = json!({"method": "mobile", "given": 0, "reference": "=MP24817735"});
    let sold = s.ok("sale_complete", json!({"id": id(), "cart": discount, "pay": pay}));
    s.wait(DAY);
    s.owner();
    let back = json!({"sale_id": sold["id"], "reason": "changed_mind", "to_shelf": true, "lines": [{"line_id": sold["lines"][0]["id"], "qty": 1}]});
    let returned = s.ok("refund", json!({"input": back}))["total"].as_i64().unwrap();

    let (file, content) = export(&mut s, "sales", ("month", "", ""));
    assert_eq!((file["name"].as_str(), file["rows"].as_i64()), (Some("PharmaSpot Sales all 2026-12-01 2026-12-31.xlsx"), Some(3)));
    let c = columns(&mut s, &content);
    let of = |name: &str| c.iter().find(|(h, _)| h == name).unwrap().1.clone();
    assert_eq!(of("day"), ["2026-12-30", "2026-12-30", "2026-12-31"], "days of the shop, not of London");
    assert_eq!(
        (of("time")[0].as_str(), of("receipt")[2].as_str(), of("what")),
        ("09:00", "T1-000001", vec!["sale".to_string(), "sale".into(), "refund".into()])
    );
    assert_eq!(
        (of("qty"), of("reason"), of("reference")[0].as_str()),
        (vec!["3".to_string(), "1".into(), "-1".into()], vec!["reason_changed_mind".to_string()], "=MP24817735")
    );
    let paid: i64 = of("paid").iter().map(|n| n.parse::<i64>().unwrap()).sum();
    assert_eq!(paid, sold["total"].as_i64().unwrap() - returned);
    assert_eq!(of("vat_rate"), ["16.5%", "16.5%", "16.5%"]);
    let vat: i64 = of("line_vat").iter().map(|n| n.parse::<i64>().unwrap()).sum();
    s.owner();
    let days = s.ok("receipts", json!({"query": ""}))[0].clone();
    assert_eq!(vat, days["vat"].as_i64().unwrap() - days["refunded_vat"].as_i64().unwrap(), "the same VAT as on the receipt");
    assert_eq!(of("line_cost"), ["1950", "65", "-650"]);

    assert_eq!(export(&mut s, "sales", ("days", "2026-12-31", "2026-12-31")).0["rows"], 1, "only the refund");
    assert_eq!(export(&mut s, "sales", ("last_month", "", "")).0["name"], "PharmaSpot Sales all 2026-11-01 2026-11-30.xlsx");
    for (from, to) in [("2026-12-31", "2026-12-30"), ("", ""), ("31/12/2026", "2026-12-31"), ("0001-01-01", "2026-12-31")] {
        let input = json!({"what": "sales", "period": "days", "from": from, "to": to, "words": {}, "mirrored": false});
        assert_eq!(s.err("sheet_export", json!({"input": input})), "sheet_dates", "{from} {to}");
    }
}

#[test]
fn the_empty_template_brings_nothing_in() {
    let mut s = Shop::new();
    vat_on(&mut s);
    let (_, content) = export(&mut s, "template", ("month", "", ""));
    assert_eq!(s.err("sheet_read", json!({"file": BASE64_STANDARD.encode(content), "words": []})), "sheet_empty", "the examples are on another page");
}

#[test]
fn a_bad_file_is_refused() {
    let mut s = Shop::new();
    s.owner();
    let mut code = |file: &[u8]| s.err("sheet_read", json!({"file": BASE64_STANDARD.encode(file), "words": []}));
    assert_eq!(code(include_bytes!("fixtures/v1-backup.zip")), "sheet_broken");
    assert_eq!(code(&vec![b'a'; (10 << 20) + 1]), "sheet_too_large");
    assert_eq!(code("name,price\n".as_bytes()), "sheet_empty");
    assert_eq!(code("a,1\n".repeat(10_002).as_bytes()), "sheet_too_many");
    // Every way to cut or damage a real file ends in an answer, never in a crash.
    let real = include_bytes!("fixtures/excel.xlsx");
    for at in (4..real.len()).step_by(97) {
        s.owner();
        let mut damaged = real.to_vec();
        damaged[at] ^= 0xff;
        let _ = s.app.call("sheet_read", &json!({"file": BASE64_STANDARD.encode(&damaged), "words": []}));
        assert_eq!(s.err("sheet_read", json!({"file": BASE64_STANDARD.encode(&real[..at]), "words": []})), "sheet_broken");
    }
    assert_eq!(s.err("sheet_read", json!({"file": "!", "words": []})), "sheet_broken");
}

/// 1 KB that unpacks to hundreds of MB must not fill the memory.
#[test]
fn a_file_that_grows_is_refused() {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    zip.start_file("xl/sharedStrings.xml", zip::write::SimpleFileOptions::default()).unwrap();
    let block = vec![b' '; 1 << 20];
    for _ in 0..101 {
        zip.write_all(&block).unwrap();
    }
    let file = zip.finish().unwrap().into_inner();
    let mut s = Shop::new();
    s.owner();
    assert_eq!(s.err("sheet_read", json!({"file": BASE64_STANDARD.encode(file), "words": []})), "sheet_too_large");
}

#[test]
fn five_thousand_products_are_comfortable() {
    let mut s = Shop::new();
    let rows: String =
        (0..5000).map(|n| format!("Medicine {n},{n} mg,tablet,Brand {n},S{},{},100,10,900,20,strip,B{n},05/2028,650\n", n % 40, 1_000_000 + n)).collect();
    let mut times = vec![];
    let mut timed = |s: &mut Shop, what: &str| {
        let start = Instant::now();
        match what {
            "check" => assert_eq!(numbers(&check(s, &sheet(&rows))), [5000, 5000, 0, 0]),
            "import" => assert_eq!(numbers(&s.ok("sheet_import", json!({}))), [5000, 5000, 0, 0]),
            "again" => assert_eq!(numbers(&check(s, &sheet(&rows))), [0, 0, 5000, 0]),
            what => assert_eq!(export(s, what, ("month", "", "")).0["rows"], 5000),
        }
        times.push((what.to_string(), start.elapsed().as_millis()));
    };
    for what in ["check", "import", "again", "products", "stock"] {
        timed(&mut s, what);
    }
    println!("{times:?}");
    let most = if cfg!(debug_assertions) { 30_000 } else { 2_000 };
    assert!(times.iter().all(|(_, ms)| *ms < most), "{times:?}");
}

#[test]
fn history_says_what_came_in_and_went_out() {
    let mut s = Shop::new();
    check(&mut s, &sheet("Zinc,20 mg,tablet,,,,100,,,30,,Z1,05/2028,\n"));
    s.ok("sheet_import", json!({}));
    export(&mut s, "sales", ("days", "2026-12-01", "2026-12-31"));
    export(&mut s, "stock", ("", "", ""));
    s.owner();
    let changes = s.ok("past_changes", json!({"kind": "", "after": null}));
    let row = |i: usize| ["action", "amount", "reason", "note"].map(|k| changes["rows"][i][k].clone());
    assert_eq!(row(0), [json!("exported"), json!(0), json!("stock"), json!("")]);
    assert_eq!(row(1), [json!("exported"), json!(0), json!("sales"), json!("2026-12-01 – 2026-12-31")]);
    assert_eq!(row(2), [json!("products_imported"), json!(1), json!(""), json!("")]);
}

#[test]
fn a_sale_paid_in_two_ways_goes_out_once() {
    let mut s = Shop::new();
    let p = s.product("Paracetamol", "500 mg");
    s.receive(&p, "A", "05/2028", 2, 6500);
    let pay = json!({"method": "cash", "given": 5000, "reference": "", "part": {"method": "mobile", "amount": 1000, "reference": "MP24817735"}});
    let sold = s.ok("sale_complete", json!({"id": id(), "cart": cart(&[(&p, 1, 3)]), "pay": pay}));
    s.wait(DAY);
    s.owner();
    s.ok(
        "refund",
        json!({"input": {"sale_id": sold["id"], "reason": "changed_mind", "to_shelf": true, "lines": [{"line_id": sold["lines"][0]["id"], "qty": 3}]}}),
    );
    let (file, content) = export(&mut s, "sales", ("month", "", ""));
    assert_eq!(file["rows"], 2);
    let c = columns(&mut s, &content);
    let of = |name: &str| c.iter().find(|(h, _)| h == name).unwrap().1.clone();
    assert_eq!((of("paid"), of("method")), (vec!["3000".to_string(), "-3000".into()], vec!["cash + mobile".to_string(), "cash + mobile".into()]));
    assert_eq!(of("reference"), ["MP24817735"]);
}

#[test]
fn barcodes_are_checked_before_somebody_confirms() {
    let mut s = Shop::new();
    s.owner();
    s.ok(
        "save_product",
        json!({"input": {"id": null, "name": "Old", "strength": "", "form": "other", "brand": "", "shelf": "", "low": 0, "zero_rule": "warn",
        "barcodes": ["12345678905"], "units": [{"name": "Piece", "size": 1, "price": 5}]}}),
    );
    let file = "Medicine name,Form,Barcode,Price,Units in a strip,Price of a strip,Units in a box,Price of a box
A,tablet,0012345678905,10,,,,
B,tablet,8901234567 (Box),10,10,90,,
C,tablet,8901234568 (Box),10,10,90,100,
D,tablet,8901234569 (boxes); 8901234570; 8901234571 (tablets),10,10,90,100,800
E,tablet,(Box),10,,,,
F,tablet,AB (new),10,,,,
";
    let c = check(&mut s, file.as_bytes());
    assert_eq!(problems(&c), ["2 barcode_used Old", "3 size_needed Box", "4 price_needed Box"], "the same number with zeros in front");
    s.ok("sheet_import", json!({}));
    let mut unit = |code: &str| {
        let hit = s.ok("scan", json!({"code": code}));
        hit["product"]["units"][hit["unit"].as_u64().unwrap() as usize]["size"].as_i64().unwrap()
    };
    assert_eq!((unit("8901234569"), unit("8901234570"), unit("8901234571")), (100, 10, 1));
    assert_eq!(unit("AB (new)"), 1, "words that are no pack belong to the barcode");
}
