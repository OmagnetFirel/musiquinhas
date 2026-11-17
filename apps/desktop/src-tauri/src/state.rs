use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use musiquinhas_audio::AudioEngine;
use musiquinhas_storage::{migrations, SqliteScoreRepository};

/// Process-wide state shared by commands.
pub struct AppState {
    pub data_dir: PathBuf,
    pub schema_version: u32,
    pub scores: SqliteScoreRepository,
    /// Opened on a background thread (device init can take ~0.5 s) so the window
    /// appears immediately. Empty while starting.
    pub audio: OnceLock<Result<AudioEngine, String>>,
    pub soundfont: Option<PathBuf>,
    /// Last SoundFont load error, if any (shown in Settings).
    pub soundfont_error: Mutex<Option<String>>,
}

impl AppState {
    pub fn open(
        data_dir: &Path,
        soundfont: Option<PathBuf>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        std::fs::create_dir_all(data_dir)?;
        let conn = musiquinhas_storage::open(&data_dir.join("musiquinhas.db"))?;
        let schema_version = migrations::current_version(&conn)?;
        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            schema_version,
            scores: SqliteScoreRepository::new(conn),
            audio: OnceLock::new(),
            soundfont,
            soundfont_error: Mutex::new(None),
        })
    }

    /// Starts the audio engine. Call once, off the main thread.
    pub fn start_audio(&self) {
        let audio = match &self.soundfont {
            Some(sf) => AudioEngine::start(sf).map_err(|e| e.to_string()),
            None => Err("SoundFont padrão não encontrado. Rode `pnpm fetch:soundfont`.".into()),
        };
        if let Err(e) = &audio {
            eprintln!("audio disabled: {e}");
        }
        let _ = self.audio.set(audio);
    }

    pub fn audio(&self) -> Result<&AudioEngine, String> {
        match self.audio.get() {
            Some(r) => r.as_ref().map_err(Clone::clone),
            None => Err("O áudio ainda está iniciando, tente de novo em instantes".into()),
        }
    }
}
