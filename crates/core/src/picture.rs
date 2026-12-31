//! Pictures of products. The screen makes them small; this only accepts small, real pictures.
use crate::{App, Error, Result};
use base64::{Engine, prelude::BASE64_STANDARD};
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashMap;

const LARGEST: usize = 200_000;

/// The first bytes tell what a file is. Its name does not.
fn kind(content: &[u8]) -> Option<&'static str> {
    match content {
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

fn read(picture: &str) -> Result<(&'static str, Vec<u8>)> {
    let content = BASE64_STANDARD.decode(picture).ok().filter(|c| c.len() <= LARGEST);
    content.and_then(|c| kind(&c).map(|k| (k, c))).ok_or_else(|| Error::new("not_a_picture"))
}

/// Checks a picture in base64 and makes it ready for an `<img>`.
pub fn data_address(picture: &str) -> Result<String> {
    let (kind, content) = read(picture)?;
    Ok(format!("data:{kind};base64,{}", BASE64_STANDARD.encode(content)))
}

/// `picture` is base64. Empty removes the picture.
pub fn save(db: &Connection, product: &str, picture: &str, at: i64) -> Result<()> {
    if picture.is_empty() {
        db.execute("DELETE FROM product_picture WHERE product_id = ?1", [product])?;
        return Ok(());
    }
    let (kind, content) = read(picture)?;
    let before: i64 = db.query_row("SELECT at FROM product_picture WHERE product_id = ?1", [product], |r| r.get(0)).optional()?.unwrap_or(0);
    db.execute(
        "INSERT INTO product_picture VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (product_id) DO UPDATE SET kind = excluded.kind, content = excluded.content, at = excluded.at",
        (product, kind, content, at.max(before + 1)),
    )?;
    Ok(())
}

impl App {
    /// Ready for an `<img>`, by product. Products without a picture are left out.
    pub fn pictures(&self, ids: Vec<String>) -> Result<HashMap<String, String>> {
        let mut found = HashMap::new();
        let mut one = self.db.prepare_cached("SELECT kind, content FROM product_picture WHERE product_id = ?1")?;
        for id in ids.into_iter().take(100) {
            let row: Option<(String, Vec<u8>)> = one.query_row([&id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            if let Some((kind, content)) = row {
                found.insert(id, format!("data:{kind};base64,{}", BASE64_STANDARD.encode(content)));
            }
        }
        Ok(found)
    }
}
