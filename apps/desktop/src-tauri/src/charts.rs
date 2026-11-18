//! Chord-chart commands: OCR import, CRUD, harmonic analysis and accompaniment playback.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use chrono::Utc;
use musiquinhas_audio::accomp::{self, ChordEvent, Options, Pattern};
use musiquinhas_audio::{midi, Song};
use musiquinhas_core::chord;
use musiquinhas_core::harmony::{self, Key};
use musiquinhas_core::{ChordChart, EntityMeta, Id, Origin, ReviewStatus};
use musiquinhas_import::chart;
use musiquinhas_import::ocr::crop_word_png;
use musiquinhas_storage::ChordChartRepository;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::SongInfo;
use crate::modules;
use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

pub const PPQ: u32 = 480;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---- Import ------------------------------------------------------------------------------

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct JobProgress {
    job: u64,
    stage: &'static str,
    progress: f32,
    detail: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct JobDone {
    job: u64,
    score_id: Option<Id>,
    chart_id: Option<Id>,
    duplicate: bool,
    error: Option<String>,
}

/// OCRs a chord-sheet PDF into a chord chart. Same events as `pdf_import`.
#[tauri::command]
pub fn chart_import(path: String, app: AppHandle, state: State<'_, AppState>) -> CmdResult<u64> {
    let tess = modules::tesseract(&state.data_dir)
        .ok_or("Instale (ou atualize) o módulo de reconhecimento para ler cifras")?;
    let lib = state
        .pdfium
        .clone()
        .ok_or("Biblioteca PDFium ausente. Rode `pnpm fetch:pdfium`.")?;
    let job = state.jobs.next_id();
    let cancel = state.jobs.register(job);

    std::thread::spawn(move || {
        let emit = |stage: &'static str, progress: f32| {
            let _ = app.emit(
                "import://progress",
                JobProgress {
                    job,
                    stage,
                    progress,
                    detail: None,
                },
            );
        };
        let state = app.state::<AppState>();
        let result = run_chart_import(&state, &lib, &tess, &path, &cancel, &emit);
        state.jobs.finish(job);
        let done = match result {
            Ok((id, duplicate)) => JobDone {
                job,
                score_id: None,
                chart_id: Some(id),
                duplicate,
                error: None,
            },
            Err(e) => JobDone {
                job,
                score_id: None,
                chart_id: None,
                duplicate: false,
                error: Some(e),
            },
        };
        let _ = app.emit("import://done", done);
    });
    Ok(job)
}

fn run_chart_import(
    state: &AppState,
    lib: &musiquinhas_import::pdf::PdfiumLib,
    tess: &musiquinhas_import::ocr::Tesseract,
    path: &str,
    cancel: &Arc<AtomicBool>,
    emit: &dyn Fn(&'static str, f32),
) -> Result<(Id, bool), String> {
    emit("prepare", 0.0);
    let src = Path::new(path);
    let bytes = std::fs::read(src).map_err(|e| format!("Não foi possível ler o arquivo: {e}"))?;
    let hash = musiquinhas_import::file_hash(&bytes);
    if let Some(existing) = state.charts.find_by_hash(&hash).map_err(err)? {
        return Ok((existing.meta.id, true));
    }
    let originals = state.data_dir.join("originals");
    std::fs::create_dir_all(&originals).map_err(err)?;
    let stored_name = format!("{hash}.pdf");
    let stored = originals.join(&stored_name);
    if !stored.exists() {
        std::fs::write(&stored, &bytes).map_err(err)?;
    }
    let pages = lib.page_count(&stored).map_err(err)?.clamp(1, 8);
    let work = std::env::temp_dir().join(format!("musiquinhas-ocr-{}", &hash[..12]));
    std::fs::create_dir_all(&work).map_err(err)?;

    let (num, den) = (4u8, 4u8);
    let beats = f32::from(num);
    let mut title = None;
    let mut composer = None;
    let mut sections = Vec::new();
    for page in 0..pages {
        if cancel.load(Ordering::Relaxed) {
            return Err("Importação cancelada".into());
        }
        emit("rasterize", 0.05 + 0.9 * page as f32 / pages as f32);
        let png = lib
            .page_region_png(&stored, page, None, 300.0)
            .map_err(err)?;
        let img_path = work.join(format!("page{page}.png"));
        std::fs::write(&img_path, &png).map_err(err)?;
        let img = image::load_from_memory(&png).map_err(err)?;
        emit("ocr", 0.1 + 0.9 * page as f32 / pages as f32);
        let words = tess.words(&img_path, 3).map_err(err)?;
        let mut n = 0;
        let draft = chart::build(&words, img.width(), beats, |w| {
            n += 1;
            let p = work.join(format!("tok{page}-{n}.png"));
            crop_word_png(&img, w, &p).ok()?;
            tess.chord_token(&p, w.width <= w.height * 3 / 2).ok()
        });
        if page == 0 {
            title = draft.title;
            composer = draft.composer;
        }
        sections.extend(draft.sections);
    }
    let _ = std::fs::remove_dir_all(&work);

    let parsed: Vec<_> = sections
        .iter()
        .flat_map(|s| s.lines.iter())
        .flat_map(|l| l.chords.iter())
        .filter_map(|c| chord::parse(&c.symbol))
        .collect();
    let key = harmony::guess_key(&parsed).map(key_symbol);

    let fallback = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Cifra".into());
    let chart = ChordChart {
        meta: EntityMeta::new_at(Utc::now()),
        title: title.unwrap_or(fallback),
        composer,
        key,
        bpm: 90,
        time_signature: (num, den),
        pattern: "block".into(),
        program: 0,
        file_hash: hash,
        origin: Some(Origin {
            file: stored_name,
            page_count: pages as u32,
            page: None,
            region: None,
        }),
        review_status: ReviewStatus::NeedsReview,
        sections,
    };
    state.charts.insert(&chart).map_err(err)?;
    emit("done", 1.0);
    Ok((chart.meta.id, false))
}

fn key_symbol(k: Key) -> String {
    const NAMES: [&str; 12] = [
        "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    format!(
        "{}{}",
        NAMES[k.tonic as usize],
        if k.minor { "m" } else { "" }
    )
}

// ---- CRUD --------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartSummary {
    id: Id,
    title: String,
    composer: Option<String>,
    review_status: ReviewStatus,
    updated_at: String,
}

#[tauri::command]
pub fn chart_list(state: State<'_, AppState>) -> CmdResult<Vec<ChartSummary>> {
    Ok(state
        .charts
        .list()
        .map_err(err)?
        .into_iter()
        .map(|c| ChartSummary {
            id: c.meta.id,
            title: c.title,
            composer: c.composer,
            review_status: c.review_status,
            updated_at: c.meta.updated_at.to_rfc3339(),
        })
        .collect())
}

#[tauri::command]
pub fn chart_get(id: Id, state: State<'_, AppState>) -> CmdResult<ChordChart> {
    state
        .charts
        .get(id)
        .map_err(err)?
        .filter(|c| !c.meta.is_deleted())
        .ok_or_else(|| "Cifra não encontrada".into())
}

#[tauri::command]
pub fn chart_save(chart: ChordChart, state: State<'_, AppState>) -> CmdResult<ChordChart> {
    let mut c = chart;
    // Re-normalize symbols the user typed.
    for s in &mut c.sections {
        for l in &mut s.lines {
            for ch in &mut l.chords {
                match chord::parse_lenient(&ch.symbol) {
                    Some(p) => {
                        ch.symbol = p.symbol();
                        ch.unknown = false;
                    }
                    None => ch.unknown = true,
                }
                ch.beats = ch.beats.clamp(0.25, 64.0);
            }
        }
    }
    c.bpm = c.bpm.clamp(20, 300);
    c.meta.touch(Utc::now());
    state.charts.update(&c).map_err(err)?;
    Ok(c)
}

#[tauri::command]
pub fn chart_delete(id: Id, state: State<'_, AppState>) -> CmdResult<()> {
    let mut c = state
        .charts
        .get(id)
        .map_err(err)?
        .ok_or("Cifra não encontrada")?;
    c.meta.soft_delete(Utc::now());
    state.charts.update(&c).map_err(err)
}

/// Page image of the chart's original document.
#[tauri::command]
pub async fn chart_original_image(
    id: Id,
    page: usize,
    width: u32,
    state: State<'_, AppState>,
) -> CmdResult<String> {
    let c = state
        .charts
        .get(id)
        .map_err(err)?
        .ok_or("Cifra não encontrada")?;
    let origin = c.origin.ok_or("Esta cifra não veio de um PDF")?;
    let file = state.data_dir.join("originals").join(origin.file);
    let lib = state.pdfium.clone().ok_or("PDFium ausente")?;
    tauri::async_runtime::spawn_blocking(move || {
        lib.page_png(&file, page, width)
            .map(|png| crate::pdf_import::png_data_url(&png))
            .map_err(err)
    })
    .await
    .map_err(err)?
}

// ---- Harmony -----------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChordAnalysis {
    symbol: Option<String>,
    function: Option<harmony::Function>,
    relation: Option<harmony::Relation>,
    degree: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarmonyResult {
    key: Option<String>,
    items: Vec<ChordAnalysis>,
}

/// Functional analysis of a list of chord symbols (in a given key, or a guessed one).
#[tauri::command]
pub fn harmony_analyse(symbols: Vec<String>, key: Option<String>) -> HarmonyResult {
    let parsed: Vec<_> = symbols.iter().map(|s| chord::parse_lenient(s)).collect();
    let key = key
        .as_deref()
        .and_then(Key::parse)
        .or_else(|| harmony::guess_key(&parsed.iter().flatten().cloned().collect::<Vec<_>>()));
    let items = parsed
        .iter()
        .map(|c| {
            let a = c
                .as_ref()
                .zip(key)
                .and_then(|(c, k)| harmony::analyse(c, k));
            ChordAnalysis {
                symbol: c.as_ref().map(|c| c.symbol()),
                function: a.as_ref().map(|a| a.function),
                relation: a.as_ref().map(|a| a.relation),
                degree: a.map(|a| a.degree),
            }
        })
        .collect();
    HarmonyResult {
        key: key.map(key_symbol),
        items,
    }
}

// ---- Playback ----------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChordEventDto {
    tick: u64,
    ticks: u64,
    symbol: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccompanimentDto {
    events: Vec<ChordEventDto>,
    pattern: String,
    program: u8,
}

fn events(dtos: &[ChordEventDto]) -> Vec<ChordEvent> {
    dtos.iter()
        .filter_map(|e| {
            chord::parse_lenient(&e.symbol).map(|c| ChordEvent {
                tick: e.tick,
                ticks: e.ticks.max(1),
                chord: c,
            })
        })
        .collect()
}

fn options(
    a: &AccompanimentDto,
    ppq: u32,
    meter: (u8, u8),
    channels: (u8, u8),
    level: f32,
) -> Options {
    Options {
        pattern: Pattern::parse(&a.pattern),
        program: a.program & 0x7F,
        ppq,
        meter,
        chord_channel: channels.0,
        bass_channel: channels.1,
        level,
    }
}

/// Loads a chord chart's accompaniment into the engine. Ticks are at [`PPQ`].
#[tauri::command]
pub fn chart_play(
    accompaniment: AccompanimentDto,
    bpm: f64,
    meter: (u8, u8),
    state: State<'_, AppState>,
) -> CmdResult<SongInfo> {
    let ev = events(&accompaniment.events);
    if ev.is_empty() {
        return Err("Nenhum acorde reconhecível para tocar".into());
    }
    let song = accomp::chart_song(&ev, &options(&accompaniment, PPQ, meter, (0, 1), 0.9), bpm);
    *state.last_midi.lock().map_err(err)? = None;
    let info = SongInfo::of(&song);
    state.audio()?.load(song).map_err(err)?;
    Ok(info)
}

/// Adds (or removes, with `None`) a generated accompaniment to the loaded score
/// (lead sheets: chords from the score's chord symbols). Keeps the playback position.
#[tauri::command]
pub fn player_accompany(
    accompaniment: Option<AccompanimentDto>,
    state: State<'_, AppState>,
) -> CmdResult<SongInfo> {
    let midi_bytes = state
        .last_midi
        .lock()
        .map_err(err)?
        .clone()
        .ok_or("Nenhuma partitura carregada")?;
    let base = Song::from_midi(&midi::parse(&midi_bytes).map_err(err)?);
    let song = match &accompaniment {
        Some(a) => {
            let meter = (base.meters[0].numerator, base.meters[0].denominator);
            // Channels 10/11 stay clear of the score's parts and of GM drums (9).
            accomp::with_accompaniment(
                &base,
                &events(&a.events),
                &options(a, base.ppq, meter, (10, 11), 0.7),
            )
        }
        None => base,
    };
    let engine = state.audio()?;
    let pos = engine.shared().position();
    let info = SongInfo::of(&song);
    engine.load(song).map_err(err)?;
    engine
        .send(musiquinhas_audio::Command::Seek(pos))
        .map_err(err)?;
    Ok(info)
}
