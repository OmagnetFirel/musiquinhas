use std::path::{Path, PathBuf};

use musiquinhas_storage::{migrations, SqliteScoreRepository};

/// Process-wide state shared by commands.
pub struct AppState {
    pub data_dir: PathBuf,
    pub schema_version: u32,
    pub scores: SqliteScoreRepository,
}

impl AppState {
    pub fn open(data_dir: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        std::fs::create_dir_all(data_dir)?;
        let conn = musiquinhas_storage::open(&data_dir.join("musiquinhas.db"))?;
        let schema_version = migrations::current_version(&conn)?;
        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            schema_version,
            scores: SqliteScoreRepository::new(conn),
        })
    }
}
