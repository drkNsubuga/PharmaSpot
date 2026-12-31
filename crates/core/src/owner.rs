//! The owner's PIN. Selling never needs it; money, costs and corrections do.
use crate::{
    App, Error, Result, audit,
    settings::{get, put},
};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use rusqlite::Connection;

const TRIES: i64 = 5;
/// Minutes to wait after the fifth wrong try, the sixth, and so on. It never locks for good: any cashier could
/// then shut the owner out, and the paper with the recovery code can be lost.
const WAITS: [i64; 4] = [1, 5, 15, 60];
const MINUTE: i64 = 60_000;
/// The owner's pages lock themselves after this long without use.
const UNLOCKED_FOR_MS: i64 = 60_000;
/// No 0, 1, I, L, O or U: they are easy to misread on paper.
const CODE_LETTERS: &[u8] = b"23456789ABCDEFGHJKMNPQRSTVWXYZ";

fn hash(secret: &str) -> Result<String> {
    Argon2::default().hash_password(secret.as_bytes()).map(|h| h.to_string()).map_err(|e| Error::about("hash", e))
}

fn matches(secret: &str, stored: &str) -> bool {
    PasswordHash::new(stored).is_ok_and(|h| Argon2::default().verify_password(secret.as_bytes(), &h).is_ok())
}

/// Refuses PINs people guess first: 1111, 1234, 4321.
fn check_pin(pin: &str) -> Result<()> {
    let d = pin.as_bytes();
    if d.len() != 4 || !d.iter().all(u8::is_ascii_digit) {
        return Err(Error::new("pin_length"));
    }
    let steps: Vec<i16> = d.windows(2).map(|w| i16::from(w[1]) - i16::from(w[0])).collect();
    if [0, 1, -1].iter().any(|s| steps.iter().all(|x| x == s)) {
        return Err(Error::new("pin_easy"));
    }
    Ok(())
}

fn new_recovery_code(db: &Connection) -> Result<String> {
    let mut code = String::new();
    while code.len() < 12 {
        for (i, b) in uuid::Uuid::new_v4().into_bytes().into_iter().enumerate() {
            // Bytes 6 and 8 of a UUID are partly fixed. 240 is a multiple of 30, so no letter is favoured.
            if code.len() < 12 && i != 6 && i != 8 && b < 240 {
                code.push(CODE_LETTERS[usize::from(b) % CODE_LETTERS.len()] as char);
            }
        }
    }
    put(db, "recovery", &hash(&code)?)?;
    Ok(format!("{}-{}-{}", &code[..4], &code[4..8], &code[8..]))
}

pub fn set_first_pin(db: &Connection, pin: &str) -> Result<String> {
    check_pin(pin)?;
    put(db, "pin", &hash(pin)?)?;
    put(db, "pin_tries", "0")?;
    put(db, "pin_wait_until", "0")?;
    new_recovery_code(db)
}

impl App {
    pub fn owner_unlocked(&self) -> bool {
        self.now() < self.owner_until.get()
    }

    /// Every protected command calls this. Using the owner's pages keeps them open.
    pub(crate) fn require_owner(&mut self) -> Result<()> {
        if !self.owner_unlocked() {
            return Err(Error::new("owner_needed"));
        }
        self.owner_until.set(self.now() + UNLOCKED_FOR_MS);
        Ok(())
    }

    pub fn owner_lock(&mut self) {
        self.owner_until.set(0);
    }

    pub fn owner_unlock(&mut self, pin: &str) -> Result<()> {
        let number = |key: &str| -> Result<i64> { Ok(get(&self.db, key)?.and_then(|t| t.parse().ok()).unwrap_or(0)) };
        let (now, longest) = (self.now(), WAITS[WAITS.len() - 1] * MINUTE);
        let mut left = number("pin_wait_until")? - now;
        if left > longest {
            // The clock was ahead when the wait began. Nobody waits longer than the longest wait.
            left = longest;
            put(&self.db, "pin_wait_until", &(now + left).to_string())?;
        }
        if left > 0 {
            return Err(Error::about("pin_wait", (left + MINUTE - 1) / MINUTE));
        }
        // Counted before checking, so closing the app in between does not give a free try.
        let tries = number("pin_tries")? + 1;
        let wait = (tries >= TRIES).then(|| WAITS[usize::try_from(tries - TRIES).unwrap_or(0).min(WAITS.len() - 1)]);
        put(&self.db, "pin_tries", &tries.to_string())?;
        put(&self.db, "pin_wait_until", &wait.map_or(0, |w| now + w * MINUTE).to_string())?;
        if !matches(pin, &get(&self.db, "pin")?.ok_or_else(|| Error::new("not_set_up"))?) {
            audit(&self.db, now, "wrong_pin", &tries.to_string())?;
            return Err(match wait {
                Some(minutes) => Error::about("pin_wait", minutes),
                None => Error::about("pin_wrong", TRIES - tries),
            });
        }
        put(&self.db, "pin_tries", "0")?;
        put(&self.db, "pin_wait_until", "0")?;
        self.owner_until.set(self.now() + UNLOCKED_FOR_MS);
        Ok(())
    }

    /// The only way back in when the PIN is forgotten. It also works while the PIN has to wait. Returns a new recovery code.
    pub fn owner_recover(&mut self, code: &str, new_pin: &str) -> Result<String> {
        check_pin(new_pin)?;
        let clean: String = code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
        if !matches(&clean, &get(&self.db, "recovery")?.ok_or_else(|| Error::new("not_set_up"))?) {
            audit(&self.db, self.now(), "wrong_recovery", "")?;
            return Err(Error::new("recovery_wrong"));
        }
        let now = self.now();
        let tx = self.db.transaction()?;
        let code = set_first_pin(&tx, new_pin)?;
        audit(&tx, now, "pin_recovered", "")?;
        tx.commit()?;
        self.owner_until.set(now + UNLOCKED_FOR_MS);
        Ok(code)
    }

    /// For an owner who lost the paper. The old code stops working.
    pub fn owner_new_code(&mut self) -> Result<String> {
        self.require_owner()?;
        let now = self.now();
        let tx = self.db.transaction()?;
        let code = new_recovery_code(&tx)?;
        audit(&tx, now, "recovery_changed", "")?;
        tx.commit()?;
        Ok(code)
    }

    pub fn owner_change_pin(&mut self, new_pin: &str) -> Result<()> {
        self.require_owner()?;
        check_pin(new_pin)?;
        put(&self.db, "pin", &hash(new_pin)?)?;
        audit(&self.db, self.now(), "pin_changed", "")
    }
}
