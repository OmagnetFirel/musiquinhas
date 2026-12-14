use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};

use musiquinhas_audio::AudioEngine;
use musiquinhas_import::pdf::PdfiumLib;
use musiquinhas_storage::{
    migrations, SqliteChordChartRepository, SqlitePracticeRepository, SqliteScoreRepository,
};

/// Process-wide state shared by commands.
pub struct AppState {
    pub data_dir: PathBuf,
    pub schema_version: u32,
    pub scores: SqliteScoreRepository,
    pub charts: SqliteChordChartRepository,
    pub practice_sessions: SqlitePracticeRepository,
    pub practice: crate::practice::PracticeState,
    /// MIDI of the loaded score, to rebuild it with an accompaniment.
    pub last_midi: Mutex<Option<Vec<u8>>>,
    /// Opened on a background thread (device init can take ~0.5 s) so the window
    /// appears immediately. Empty while starting.
    pub audio: OnceLock<Result<AudioEngine, String>>,
    pub soundfont: Option<PathBuf>,
    /// Last SoundFont load error, if any (shown in Settings).
    pub soundfont_error: Mutex<Option<String>>,
    /// PDFium library location (bundled resource); `None` if missing.
    pub pdfium: Option<PdfiumLib>,
    pub jobs: crate::pdf_import::Jobs,
    /// True while the optional OMR module is being installed.
    pub installing: AtomicBool,
}

impl AppState {
    pub fn open(
        data_dir: &Path,
        soundfont: Option<PathBuf>,
        pdfium: Option<PdfiumLib>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        std::fs::create_dir_all(data_dir)?;
        let db = data_dir.join("musiquinhas.db");
        let conn = musiquinhas_storage::open(&db)?;
        let charts = SqliteChordChartRepository::new(musiquinhas_storage::open(&db)?);
        let practice_sessions = SqlitePracticeRepository::new(musiquinhas_storage::open(&db)?);
        let schema_version = migrations::current_version(&conn)?;
        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            schema_version,
            scores: SqliteScoreRepository::new(conn),
            charts,
            practice_sessions,
            practice: Default::default(),
            last_midi: Mutex::new(None),
            audio: OnceLock::new(),
            soundfont,
            soundfont_error: Mutex::new(None),
            pdfium,
            jobs: Default::default(),
            installing: AtomicBool::new(false),
        })
    }

    /// Opens the output stream and starts loading the SoundFont (~0.5 s, the samples are
    /// ~32 MB). Not done at launch: idle memory stays low, and the UI warms it up as soon as
    /// a screen that plays something opens (`audio_warmup`).
    fn open_audio(&self) -> Result<AudioEngine, String> {
        let audio = match &self.soundfont {
            Some(sf) => AudioEngine::start(sf).map_err(|e| e.to_string()),
            None => Err("SoundFont padrão não encontrado. Rode `pnpm fetch:soundfont`.".into()),
        };
        if let Err(e) = &audio {
            eprintln!("audio disabled: {e}");
        }
        audio
    }

    /// The engine if it was already started (never starts it).
    pub fn audio_if_started(&self) -> Option<Result<&AudioEngine, &String>> {
        self.audio.get().map(Result::as_ref)
    }

    /// The engine, starting it on first use (concurrent callers wait for the same start).
    pub fn audio(&self) -> Result<&AudioEngine, String> {
        self.audio
            .get_or_init(|| self.open_audio())
            .as_ref()
            .map_err(Clone::clone)
    }
}
