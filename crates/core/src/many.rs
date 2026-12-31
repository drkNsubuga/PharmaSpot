//! Changing many products at once: their shelf, and a strength that still stands inside the name, as it did in 1.x.
use crate::{
    App, Error, Result, audit,
    catalog::{text, twin},
    strength,
};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

/// A product without a strength, and how its name could be split.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct StrengthIdea {
    pub id: String,
    /// The name as it is now.
    pub was: String,
    pub name: String,
    /// "": not sure. A person has to read it from the box.
    pub strength: String,
    /// Another product that would then be the same medicine, or "".
    pub same: String,
}

/// What the owner confirmed for one product.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct StrengthInput {
    pub id: String,
    /// The name the owner saw. If it is another one by now, nothing is saved.
    pub was: String,
    pub name: String,
    pub strength: String,
}

/// One product as `catalog::twin` compares it.
fn key(name: &str, strength: &str, form: &str, brand: &str) -> [String; 4] {
    [name.to_lowercase(), strength.replace(' ', "").to_lowercase(), form.to_lowercase(), brand.to_lowercase()]
}

impl App {
    /// Puts many products on one shelf, or none when one of them is wrong. Returns how many changed.
    pub fn products_shelf(&mut self, ids: Vec<String>, shelf: &str) -> Result<usize> {
        self.require_owner()?;
        let (now, shelf) = (self.now(), text(shelf));
        if shelf.is_empty() {
            return Err(Error::new("shelf_needed"));
        }
        let tx = self.db.transaction()?;
        let mut changed = 0;
        for id in &ids {
            let old: Option<String> = tx.prepare_cached("SELECT shelf FROM product WHERE id = ?1")?.query_row([id], |r| r.get(0)).optional()?;
            if old.ok_or_else(|| Error::new("no_product"))? != shelf {
                changed += tx.prepare_cached("UPDATE product SET shelf = ?2 WHERE id = ?1")?.execute((id, &shelf))?;
            }
        }
        if changed > 0 {
            audit(&tx, now, "products_shelf", &format!("{changed} {shelf}"))?;
        }
        tx.commit()?;
        Ok(changed)
    }

    /// Every product without a strength, by name. This only suggests: `products_strength` saves what the owner confirmed.
    pub fn strengths(&mut self) -> Result<Vec<StrengthIdea>> {
        self.require_owner()?;
        let all: Vec<[String; 5]> = self
            .db
            .prepare("SELECT id, name, strength, form, brand FROM product WHERE archived = 0 ORDER BY lower(name), id")?
            .query_map([], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]))?
            .collect::<rusqlite::Result<_>>()?;
        let mut ideas = vec![];
        let mut same: HashMap<[String; 4], Vec<(String, String)>> = HashMap::new();
        for [id, was, strength, form, brand] in all {
            let idea = if strength.is_empty() { strength::split(&was) } else { None };
            let (name, new) = idea.unwrap_or_else(|| (was.clone(), strength.clone()));
            let key = key(&name, &new, &form, &brand);
            same.entry(key.clone()).or_default().push((id.clone(), format!("{was} {strength}").trim().to_string()));
            if strength.is_empty() {
                ideas.push((key, StrengthIdea { id, was, name, strength: new, same: String::new() }));
            }
        }
        let other = |key: &[String; 4], id: &str| same.get(key).and_then(|all| all.iter().find(|(other, _)| other != id)).map(|(_, name)| name.clone());
        Ok(ideas
            .into_iter()
            .map(|(key, idea)| StrengthIdea { same: if idea.strength.is_empty() { None } else { other(&key, &idea.id) }.unwrap_or_default(), ..idea })
            .collect())
    }

    /// Saves names and strengths that the owner confirmed: all of them or none. Returns how many.
    pub fn products_strength(&mut self, list: Vec<StrengthInput>) -> Result<usize> {
        self.require_owner()?;
        let now = self.now();
        let tx = self.db.transaction()?;
        for p in &list {
            let (name, strength) = (text(&p.name), text(&p.strength));
            if name.is_empty() {
                return Err(Error::new("name_needed"));
            }
            if strength.is_empty() {
                return Err(Error::about("strength_needed", name));
            }
            // Only a product that still is what the owner saw.
            let done = tx
                .prepare_cached("UPDATE product SET name = ?2, strength = ?3 WHERE id = ?1 AND name = ?4 AND strength = '' AND archived = 0")?
                .execute((&p.id, &name, &strength, &p.was))?;
            if done == 0 {
                return Err(Error::about("product_changed", &p.was));
            }
            audit(&tx, now, "product_strength", &format!("{} → {name}, {strength}", p.was))?;
        }
        // Only now everybody has the new name.
        for p in &list {
            let (form, brand): (String, String) =
                tx.prepare_cached("SELECT form, brand FROM product WHERE id = ?1")?.query_row([&p.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if let Some(twin) = twin(&tx, &p.id, &text(&p.name), &text(&p.strength), &form, &brand)? {
                return Err(Error::about("would_be_same", twin));
            }
        }
        tx.commit()?;
        self.search_index.take();
        Ok(list.len())
    }
}
