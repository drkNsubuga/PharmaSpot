use serde::Serialize;
use ts_rs::TS;

pub type Result<T> = std::result::Result<T, Error>;

/// The user interface turns `code` into a sentence in the user's language.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Error {
    pub code: String,
    /// What the sentence is about: a product name, a date or a number.
    pub about: String,
}

impl Error {
    pub fn new(code: &str) -> Self {
        Self::about(code, "")
    }

    pub fn about(code: &str, about: impl ToString) -> Self {
        Self { code: code.into(), about: about.to_string() }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {}", self.code, self.about)
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::about("database", e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::about("bad_request", e)
    }
}
