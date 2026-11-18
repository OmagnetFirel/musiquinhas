//! Tauri commands. Thin adapters: validate input, call the domain crates, map errors to
//! user-facing PT-BR strings.

use base64::Engine as _;
use chrono::Utc;
use musiquinhas_audio::{midi, Command, Song};
use musiquinhas_core::{EntityMeta, Id, ReviewStatus, Score, ScoreSource};
use musiquinhas_storage::ScoreRepository;
use serde::Serialize;
use tauri::State;

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---- App ---------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    schema_version: u32,
    score_count: usize,
    data_dir: String,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> CmdResult<AppInfo> {
    let score_count = state.scores.list().map_err(err)?.len();
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        schema_version: state.schema_version,
        score_count,
        data_dir: state.data_dir.display().to_string(),
    })
}

// ---- Library -----------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreSummary {
    id: Id,
    title: String,
    composer: Option<String>,
    source: ScoreSource,
    review_status: ReviewStatus,
    updated_at: String,
}

impl From<&Score> for ScoreSummary {
    fn from(s: &Score) -> Self {
        Self {
            id: s.meta.id,
            title: s.title.clone(),
            composer: s.composer.clone(),
            source: s.source,
            review_status: s.review_status,
            updated_at: s.meta.updated_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOutcome {
    score: ScoreSummary,
    /// True when the same file was already in the library.
    duplicate: bool,
}

#[tauri::command]
pub fn import_score(path: String, state: State<'_, AppState>) -> CmdResult<ImportOutcome> {
    let bytes = std::fs::read(&path).map_err(|e| format!("Não foi possível ler o arquivo: {e}"))?;
    let hash = musiquinhas_import::file_hash(&bytes);
    if let Some(existing) = state.scores.find_by_hash(&hash).map_err(err)? {
        return Ok(ImportOutcome {
            score: (&existing).into(),
            duplicate: true,
        });
    }
    let doc = musiquinhas_import::musicxml::read(&bytes).map_err(err)?;
    let fallback_title = std::path::Path::new(&path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Sem título".into());
    let score = Score {
        meta: EntityMeta::new_at(Utc::now()),
        title: doc.title.unwrap_or(fallback_title),
        composer: doc.composer,
        source: ScoreSource::MusicXml,
        file_hash: hash,
        musicxml: doc.xml,
        mei: None,
        origin: None,
        // MusicXML is a faithful source: nothing to review (unlike OMR output).
        review_status: ReviewStatus::Reviewed,
    };
    state.scores.insert(&score).map_err(err)?;
    Ok(ImportOutcome {
        score: (&score).into(),
        duplicate: false,
    })
}

#[tauri::command]
pub fn list_scores(state: State<'_, AppState>) -> CmdResult<Vec<ScoreSummary>> {
    Ok(state
        .scores
        .list()
        .map_err(err)?
        .iter()
        .map(Into::into)
        .collect())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreDetail {
    #[serde(flatten)]
    summary: ScoreSummary,
    musicxml: String,
    mei: Option<String>,
    origin: Option<musiquinhas_core::Origin>,
}

#[tauri::command]
pub fn get_score(id: Id, state: State<'_, AppState>) -> CmdResult<ScoreDetail> {
    let s = state
        .scores
        .get(id)
        .map_err(err)?
        .filter(|s| !s.meta.is_deleted())
        .ok_or("Partitura não encontrada")?;
    Ok(ScoreDetail {
        summary: (&s).into(),
        musicxml: s.musicxml,
        mei: s.mei,
        origin: s.origin,
    })
}

#[tauri::command]
pub fn delete_score(id: Id, state: State<'_, AppState>) -> CmdResult<()> {
    let mut s = state
        .scores
        .get(id)
        .map_err(err)?
        .ok_or("Partitura não encontrada")?;
    s.meta.soft_delete(Utc::now());
    state.scores.update(&s).map_err(err)
}

// ---- Player ------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackDto {
    index: u8,
    name: String,
    channel: u8,
    program: u8,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongInfo {
    ppq: u32,
    end_tick: u64,
    duration_ms: f64,
    bpm: f64,
    meter: (u8, u8),
    tracks: Vec<TrackDto>,
}

impl SongInfo {
    pub fn of(song: &Song) -> Self {
        let meter = song.meters[0];
        Self {
            ppq: song.ppq,
            end_tick: song.end_tick,
            duration_ms: song.tick_to_ms(song.end_tick),
            bpm: song.bpm_at(0.0),
            meter: (meter.numerator, meter.denominator),
            tracks: song
                .tracks
                .iter()
                .enumerate()
                .map(|(i, t)| TrackDto {
                    index: i as u8,
                    name: t.name.clone(),
                    channel: t.channel,
                    program: t.program,
                })
                .collect(),
        }
    }
}

/// Loads Verovio's MIDI (base64) into the engine.
#[tauri::command]
pub fn player_load(midi_base64: String, state: State<'_, AppState>) -> CmdResult<SongInfo> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(midi_base64.trim())
        .map_err(|e| format!("MIDI inválido: {e}"))?;
    let file = midi::parse(&bytes).map_err(|e| format!("MIDI inválido: {e}"))?;
    let song = Song::from_midi(&file);
    let info = SongInfo::of(&song);
    *state.last_midi.lock().map_err(err)? = Some(bytes);
    state.audio()?.load(song).map_err(err)?;
    Ok(info)
}

fn send(
    state: &State<'_, AppState>,
    cmd: Command<musiquinhas_audio::output::Synth>,
) -> CmdResult<()> {
    state.audio()?.send(cmd).map_err(err)
}

#[tauri::command]
pub fn player_play(state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::Play)
}

#[tauri::command]
pub fn player_pause(state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::Pause)
}

#[tauri::command]
pub fn player_stop(state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::Stop)
}

#[tauri::command]
pub fn player_seek(tick: f64, state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::Seek(tick.max(0.0)))
}

#[tauri::command]
pub fn player_set_speed(speed: f64, state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::SetSpeed(speed))
}

#[tauri::command]
pub fn player_set_transpose(semitones: i8, state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::SetTranspose(semitones))
}

#[tauri::command]
pub fn player_set_program(track: u8, program: u8, state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::SetProgram { track, program })
}

#[tauri::command]
pub fn player_set_mute(track: u8, muted: bool, state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::SetMute { track, muted })
}

#[tauri::command]
pub fn player_set_solo(track: u8, solo: bool, state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::SetSolo { track, solo })
}

#[tauri::command]
pub fn player_set_loop(
    start: Option<u64>,
    end: Option<u64>,
    state: State<'_, AppState>,
) -> CmdResult<()> {
    let region = match (start, end) {
        (Some(a), Some(b)) if b > a => Some((a, b)),
        _ => None,
    };
    send(&state, Command::SetLoop(region))
}

#[tauri::command]
pub fn player_set_metronome(on: bool, state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::SetMetronome(on))
}

#[tauri::command]
pub fn player_set_count_in(on: bool, state: State<'_, AppState>) -> CmdResult<()> {
    send(&state, Command::SetCountIn(on))
}

// ---- Settings ----------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioStatusDto {
    available: bool,
    error: Option<String>,
    device: Option<String>,
    sample_rate: Option<u32>,
    buffer_frames: Option<u32>,
    latency_ms: Option<f32>,
    synth_ready: bool,
    soundfont: Option<String>,
}

#[tauri::command]
pub fn audio_status(state: State<'_, AppState>) -> CmdResult<AudioStatusDto> {
    let soundfont = state
        .soundfont
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    let sf_error = state.soundfont_error.lock().map_err(err)?.clone();
    Ok(match state.audio() {
        Ok(engine) => {
            let s = engine.status();
            AudioStatusDto {
                available: true,
                error: sf_error,
                device: Some(s.device),
                sample_rate: Some(s.sample_rate),
                buffer_frames: s.buffer_frames,
                latency_ms: s.latency_ms,
                synth_ready: s.synth_ready,
                soundfont,
            }
        }
        Err(e) => AudioStatusDto {
            available: false,
            error: Some(e),
            device: None,
            sample_rate: None,
            buffer_frames: None,
            latency_ms: None,
            synth_ready: false,
            soundfont,
        },
    })
}
