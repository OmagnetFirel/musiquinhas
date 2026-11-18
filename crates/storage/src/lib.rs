//! SQLite persistence for Musiquinhas.
//!
//! Callers depend on the repository traits in [`repo`]; the SQLite
//! implementations live in [`sqlite`].

pub mod charts;
pub mod migrations;
pub mod practice;
pub mod repo;
pub mod sqlite;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("invalid stored value in column `{column}`: {value}")]
    InvalidValue { column: &'static str, value: String },
}

pub type Result<T> = std::result::Result<T, StorageError>;

pub use charts::{ChordChartRepository, SqliteChordChartRepository};
pub use practice::{PracticeRepository, SqlitePracticeRepository};
pub use repo::ScoreRepository;
pub use sqlite::{open, open_in_memory, SqliteScoreRepository};
