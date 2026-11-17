use musiquinhas_core::{Id, Score};

use crate::Result;

/// Data access for scores. UI/app code depends on this trait, never on SQLite.
pub trait ScoreRepository {
    fn insert(&self, score: &Score) -> Result<()>;
    fn update(&self, score: &Score) -> Result<()>;
    fn get(&self, id: Id) -> Result<Option<Score>>;
    /// Lists non-deleted scores, most recently updated first.
    fn list(&self) -> Result<Vec<Score>>;
    fn find_by_hash(&self, file_hash: &str) -> Result<Option<Score>>;
}
