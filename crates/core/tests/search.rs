//! Decides how search behaves, by measuring it on a realistic shop.
mod common;
use common::Shop;
use serde_json::json;
use std::time::Instant;

/// Common medicines and their strengths, with many pairs that look alike.
const MEDICINES: &[(&str, &str)] = &[
    ("Paracetamol", "500 mg,120 mg/5 ml,1 g"),
    ("Ibuprofen", "200 mg,400 mg,100 mg/5 ml"),
    ("Diclofenac", "50 mg,75 mg,100 mg"),
    ("Aspirin", "75 mg,300 mg"),
    ("Tramadol", "50 mg,100 mg"),
    ("Amoxicillin", "250 mg,500 mg,125 mg/5 ml"),
    ("Amoxicillin + clavulanic acid", "375 mg,625 mg,1 g"),
    ("Ampicillin + cloxacillin", "500 mg"),
    ("Azithromycin", "250 mg,500 mg"),
    ("Erythromycin", "250 mg,500 mg"),
    ("Ciprofloxacin", "250 mg,500 mg"),
    ("Levofloxacin", "250 mg,500 mg"),
    ("Cefixime", "200 mg,400 mg"),
    ("Cefuroxime", "250 mg,500 mg"),
    ("Cephalexin", "250 mg,500 mg"),
    ("Ceftriaxone", "250 mg,1 g"),
    ("Doxycycline", "100 mg"),
    ("Metronidazole", "200 mg,400 mg"),
    ("Metformin", "500 mg,850 mg,1 g"),
    ("Metoclopramide", "10 mg"),
    ("Methyldopa", "250 mg"),
    ("Metoprolol", "50 mg,100 mg"),
    ("Methotrexate", "2.5 mg"),
    ("Glibenclamide", "5 mg"),
    ("Gliclazide", "80 mg"),
    ("Glimepiride", "2 mg,4 mg"),
    ("Amlodipine", "5 mg,10 mg"),
    ("Amitriptyline", "10 mg,25 mg"),
    ("Aminophylline", "100 mg"),
    ("Atenolol", "50 mg,100 mg"),
    ("Atorvastatin", "10 mg,20 mg,40 mg"),
    ("Losartan", "50 mg,100 mg"),
    ("Lisinopril", "5 mg,10 mg"),
    ("Enalapril", "5 mg,10 mg"),
    ("Hydrochlorothiazide", "25 mg"),
    ("Hydrocortisone", "1%,100 mg"),
    ("Hydralazine", "25 mg"),
    ("Hydroxyzine", "25 mg"),
    ("Furosemide", "40 mg"),
    ("Spironolactone", "25 mg"),
    ("Nifedipine", "20 mg"),
    ("Prednisolone", "5 mg"),
    ("Prednisone", "5 mg"),
    ("Dexamethasone", "0.5 mg,4 mg"),
    ("Cetirizine", "10 mg,5 mg/5 ml"),
    ("Loratadine", "10 mg"),
    ("Lorazepam", "1 mg"),
    ("Chlorphenamine", "4 mg"),
    ("Chlorpromazine", "25 mg,100 mg"),
    ("Chlorpropamide", "250 mg"),
    ("Promethazine", "25 mg"),
    ("Promazine", "25 mg"),
    ("Omeprazole", "20 mg"),
    ("Esomeprazole", "20 mg,40 mg"),
    ("Pantoprazole", "40 mg"),
    ("Ranitidine", "150 mg"),
    ("Loperamide", "2 mg"),
    ("Oral rehydration salts", "20.5 g"),
    ("Zinc sulphate", "20 mg"),
    ("Albendazole", "400 mg"),
    ("Mebendazole", "100 mg,500 mg"),
    ("Praziquantel", "600 mg"),
    ("Artemether + lumefantrine", "20/120 mg,80/480 mg"),
    ("Artesunate", "60 mg"),
    ("Quinine", "300 mg"),
    ("Quinidine", "200 mg"),
    ("Sulfadoxine + pyrimethamine", "500/25 mg"),
    ("Sulfamethoxazole + trimethoprim", "480 mg,960 mg"),
    ("Sulfasalazine", "500 mg"),
    ("Sulfadiazine", "500 mg"),
    ("Fluconazole", "150 mg,200 mg"),
    ("Fluoxetine", "20 mg"),
    ("Flucloxacillin", "250 mg,500 mg"),
    ("Clotrimazole", "1%,500 mg"),
    ("Co-trimoxazole", "480 mg"),
    ("Nystatin", "100000 IU"),
    ("Griseofulvin", "500 mg"),
    ("Acyclovir", "200 mg,400 mg"),
    ("Salbutamol", "4 mg,100 mcg"),
    ("Carbamazepine", "200 mg"),
    ("Carbimazole", "5 mg"),
    ("Carvedilol", "6.25 mg"),
    ("Phenytoin", "100 mg"),
    ("Phenobarbital", "30 mg"),
    ("Diazepam", "5 mg"),
    ("Digoxin", "0.25 mg"),
    ("Ferrous sulphate + folic acid", "200 mg"),
    ("Folic acid", "5 mg"),
    ("Vitamin B complex", ""),
    ("Ascorbic acid", "500 mg"),
    ("Multivitamin", ""),
    ("Levonorgestrel", "1.5 mg"),
    ("Levothyroxine", "50 mcg,100 mcg"),
    ("Bisacodyl", "5 mg"),
    ("Hyoscine", "10 mg"),
    ("Warfarin", "5 mg"),
    ("Clopidogrel", "75 mg"),
];

fn shelf(shop: &mut Shop) -> Vec<(String, String)> {
    let mut all = vec![];
    for (name, strengths) in MEDICINES {
        for strength in strengths.split(',') {
            all.push((shop.product(name, strength), format!("{name} {strength}")));
        }
    }
    all
}

fn find(shop: &mut Shop, query: &str) -> Vec<(String, String)> {
    let text = |v: &serde_json::Value| v.as_str().unwrap().to_string();
    let found = shop.ok("search", json!({"query": query, "limit": 60}));
    found.as_array().unwrap().iter().map(|p| (text(&p["id"]), text(&p["name"]))).collect()
}

#[test]
fn enter_must_not_take_the_first_match() {
    let mut shop = Shop::new();
    let all = shelf(&mut shop);
    for letters in [3, 4, 5, 6] {
        let (mut wrong, mut single) = (0, 0);
        for (id, full) in &all {
            let typed: String = full.chars().take(letters).collect();
            let found = find(&mut shop, &typed);
            assert!(found.iter().any(|f| &f.0 == id), "{typed} must find {full}");
            wrong += usize::from(&found[0].0 != id);
            single += usize::from(found.len() == 1);
        }
        println!("{letters} letters: the first match is the wrong product {}%, only one match {}%", wrong * 100 / all.len(), single * 100 / all.len());
        assert!(wrong * 100 / all.len() > 20, "if this ever fails, Enter could take the first match");
    }
}

#[test]
fn a_correct_word_never_brings_lookalikes() {
    let mut shop = Shop::new();
    shelf(&mut shop);
    for (name, _) in MEDICINES {
        for letters in 5..=name.split(' ').next().unwrap().chars().count() {
            let typed: String = name.chars().take(letters).collect();
            let found = find(&mut shop, &typed);
            let odd: Vec<_> = found
                .iter()
                .filter(|f| {
                    !f.1.to_lowercase().split([' ', '-']).any(|w| w.starts_with(&typed.to_lowercase()))
                        && !f.1.to_lowercase().starts_with(&typed.to_lowercase())
                })
                .collect();
            assert!(odd.is_empty(), "typing {typed} also shows {odd:?}");
        }
    }
}

#[test]
fn one_typing_mistake_still_finds_the_medicine() {
    let mut shop = Shop::new();
    let (mut tried, mut found, mut missed) = (0, 0, vec![]);
    shelf(&mut shop);
    for (name, _) in MEDICINES {
        let word: Vec<char> = name.split([' ', '-']).next().unwrap().to_lowercase().chars().collect();
        for i in 1..word.len().min(8) {
            let (mut gone, mut twice, mut swapped) = (word.clone(), word.clone(), word.clone());
            gone.remove(i);
            twice.insert(i, word[i]);
            if i + 1 < word.len() {
                swapped.swap(i, i + 1);
            }
            for typo in [gone, twice, swapped].iter().filter(|t| t.len() >= 6) {
                let typo: String = typo.iter().collect();
                tried += 1;
                if find(&mut shop, &typo).iter().any(|f| f.1 == *name) { found += 1 } else { missed.push(typo) }
            }
        }
    }
    println!("{found} of {tried} mistyped words find the medicine; missed {missed:?}");
    assert!(found * 100 / tried >= 98);
}

/// Run with `--release` to see the speed that a shop gets.
#[test]
fn ten_thousand_products_stay_fast() {
    let mut shop = Shop::new();
    let names: Vec<_> = shelf(&mut shop).into_iter().map(|p| p.1).collect();
    for n in 0..10_000 - names.len() {
        let id = shop.product_with(&format!("{} Maker{n}", names[n % names.len()]), "", "warn");
        if n % 50 == 0 {
            shop.receive(&id, &format!("B{n}"), "2028-06", 5, 5000);
        }
    }
    let mut times: Vec<u128> = ["", "p", "am", "met", "amox 500", "paracetmol", "maker77", "nothing at all"]
        .iter()
        .flat_map(|q| (0..5).map(move |_| q))
        .map(|q| {
            let t = Instant::now();
            find(&mut shop, q);
            t.elapsed().as_millis()
        })
        .collect();
    times.sort();
    let slowest = *times.last().unwrap();
    println!("10,000 products: middle {} ms, slowest {slowest} ms", times[times.len() / 2]);
    assert!(slowest < if cfg!(debug_assertions) { 1500 } else { 100 }, "slowest {slowest} ms");
}
