//! Everything StoryForge knows about a book. No window code, so all of it is tested directly.

pub mod book;
pub mod document;
pub mod export;
pub mod import;
pub mod sample;
pub mod text;

use serde::Serialize;

/// A failure the interface can translate: a message key and one detail.
#[derive(Debug, Clone, Serialize)]
pub struct Error {
    pub key: &'static str,
    pub detail: String,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn fail<T>(key: &'static str, detail: impl ToString) -> Result<T> {
    Err(Error { key, detail: detail.to_string() })
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.key, self.detail)
    }
}
impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::*;
        let key = match e.sqlite_error_code() {
            Some(DatabaseBusy | DatabaseLocked) => "bookInUse",
            Some(NotADatabase | DatabaseCorrupt) => "bookDamaged",
            Some(DiskFull) => "diskFull",
            Some(ReadOnly | CannotOpen | PermissionDenied) => "noAccess",
            _ => "storage",
        };
        Error { key, detail: e.to_string() }
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        let key = match e.kind() {
            std::io::ErrorKind::NotFound => "fileMissing",
            std::io::ErrorKind::PermissionDenied => "noAccess",
            _ => "file",
        };
        Error { key, detail: e.to_string() }
    }
}
impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        Error { key: "file", detail: e.to_string() }
    }
}
