//! PDF → score pipeline commands: inspect/classify, thumbnails, OMR jobs, optional module.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use chrono::Utc;
use musiquinhas_core::{EntityMeta, Id, Origin, ReviewStatus, Score, ScoreSource};
use musiquinhas_import::classify::{classify, DocKind};
use musiquinhas_import::omr::OmrEvent;
use musiquinhas_import::pdf::{PdfiumLib, Region};
use musiquinhas_import::ImportError;
use musiquinhas_storage::ScoreRepository;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::modules;
use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

/// OMR input resolution (the prompt's 300 dpi; Audiveris' own default for PDFs).
const OMR_DPI: f32 = 300.0;

#[derive(Default)]
pub struct Jobs {
    next: AtomicU64,
    cancel: Mutex<HashMap<u64, Arc<AtomicBool>>>,
}

impl Jobs {
    pub fn next_id(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed) + 1
    }
    /// Registers a job and returns its cancel flag.
    pub fn register(&self, job: u64) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut m) = self.cancel.lock() {
            m.insert(job, flag.clone());
        }
        flag
    }
    pub fn finish(&self, job: u64) {
        if let Ok(mut m) = self.cancel.lock() {
            m.remove(&job);
        }
    }
}

fn pdfium(state: &AppState) -> CmdResult<&PdfiumLib> {
    state
        .pdfium
        .as_ref()
        .ok_or_else(|| "Biblioteca PDFium ausente. Rode `pnpm fetch:pdfium`.".into())
}

// ---- Inspect ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfInspection {
    page_count: usize,
    /// "score" | "chord_chart" | "book"
    kind: &'static str,
    confidence: f32,
    reasons: Vec<String>,
    raster: bool,
    /// Pages (0-based) where staves were found among the analysed ones.
    pages_with_staves: Vec<usize>,
    /// Notation program PDF with a SMuFL music font: read directly, no OMR module needed.
    vector: bool,
}

fn kind_str(k: DocKind) -> &'static str {
    match k {
        DocKind::Score => "score",
        DocKind::ChordChart => "chord_chart",
        DocKind::Book => "book",
    }
}

#[tauri::command]
pub async fn pdf_inspect(path: String, state: State<'_, AppState>) -> CmdResult<PdfInspection> {
    let lib = pdfium(&state)?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let info = lib.inspect(Path::new(&path)).map_err(|e| e.to_string())?;
        let c = classify(info.page_count, &info.pages, &info.fonts);
        Ok(PdfInspection {
            page_count: info.page_count,
            kind: kind_str(c.kind),
            confidence: c.confidence,
            reasons: c.reasons,
            raster: c.raster,
            pages_with_staves: info
                .pages
                .iter()
                .filter(|p| p.staves > 0)
                .map(|p| p.index)
                .collect(),
            vector: !c.raster && musiquinhas_import::vector::has_smufl_font(&info.fonts),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

pub fn png_data_url(png: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    )
}

/// Renders one page as a PNG data URL (thumbnails, page picker, crop tool).
#[tauri::command]
pub async fn pdf_page_image(
    path: String,
    page: usize,
    width: u32,
    state: State<'_, AppState>,
) -> CmdResult<String> {
    let lib = pdfium(&state)?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        lib.page_png(Path::new(&path), page, width)
            .map(|png| png_data_url(&png))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Page image of the original document behind a score (review screen).
#[tauri::command]
pub async fn score_original_image(
    id: Id,
    page: usize,
    width: u32,
    state: State<'_, AppState>,
) -> CmdResult<String> {
    let score = state
        .scores
        .get(id)
        .map_err(|e| e.to_string())?
        .ok_or("Partitura não encontrada")?;
    let origin = score.origin.ok_or("Esta partitura não veio de um PDF")?;
    let file = state.data_dir.join("originals").join(&origin.file);
    let lib = pdfium(&state)?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        lib.page_png(&file, page, width)
            .map(|png| png_data_url(&png))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- Optional OMR module -----------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OmrStatus {
    installed: bool,
    version: &'static str,
    download_bytes: u64,
    ocr_ready: bool,
    installing: bool,
}

#[tauri::command]
pub fn omr_status(state: State<'_, AppState>) -> OmrStatus {
    OmrStatus {
        installed: modules::audiveris(&state.data_dir).is_some(),
        version: modules::AUDIVERIS_VERSION,
        download_bytes: modules::download_size(&state.data_dir),
        ocr_ready: modules::tesseract(&state.data_dir).is_some(),
        installing: state.installing.load(Ordering::Relaxed),
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModuleDone {
    ok: bool,
    error: Option<String>,
}

/// Starts the (user-initiated) download + install. Progress: `module://progress`.
#[tauri::command]
pub fn omr_install(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    if state.installing.swap(true, Ordering::SeqCst) {
        return Err("A instalação já está em andamento".into());
    }
    let data_dir = state.data_dir.clone();
    std::thread::spawn(move || {
        let app2 = app.clone();
        let result = modules::install(&data_dir, |p| {
            let _ = app2.emit("module://progress", p);
        });
        app.state::<AppState>()
            .installing
            .store(false, Ordering::SeqCst);
        let _ = app.emit(
            "module://done",
            ModuleDone {
                ok: result.is_ok(),
                error: result.err(),
            },
        );
    });
    Ok(())
}

#[tauri::command]
pub fn omr_uninstall(state: State<'_, AppState>) -> CmdResult<()> {
    modules::uninstall(&state.data_dir)
}

// ---- Import jobs -----------------------------------------------------------------------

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

/// Starts converting a PDF (whole document, one page, or a region of a page).
/// Returns a job id; listen to `import://progress` and `import://done`.
#[tauri::command]
pub fn pdf_import(
    path: String,
    page: Option<u32>,
    region: Option<[f32; 4]>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<u64> {
    // Optional: PDFs from notation programs are read without it (docs/adr/0023).
    let audiveris = modules::audiveris(&state.data_dir);
    let lib = pdfium(&state)?.clone();
    let job = state.jobs.next_id();
    let cancel = state.jobs.register(job);

    std::thread::spawn(move || {
        let emit = |stage: &'static str, progress: f32, detail: Option<String>| {
            let _ = app.emit(
                "import://progress",
                JobProgress {
                    job,
                    stage,
                    progress,
                    detail,
                },
            );
        };
        let state = app.state::<AppState>();
        let outcome = run_import(
            &state,
            &lib,
            audiveris.as_ref(),
            &path,
            page,
            region,
            cancel,
            &emit,
        );
        state.jobs.finish(job);
        let done = match outcome {
            Ok((id, duplicate)) => JobDone {
                job,
                score_id: Some(id),
                chart_id: None,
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

#[tauri::command]
pub fn import_cancel(job: u64, state: State<'_, AppState>) -> CmdResult<()> {
    if let Some(flag) = state
        .jobs
        .cancel
        .lock()
        .map_err(|e| e.to_string())?
        .get(&job)
    {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_import(
    state: &AppState,
    lib: &PdfiumLib,
    audiveris: Option<&musiquinhas_import::omr::Audiveris>,
    path: &str,
    page: Option<u32>,
    region: Option<[f32; 4]>,
    cancel: Arc<AtomicBool>,
    emit: &dyn Fn(&'static str, f32, Option<String>),
) -> Result<(Id, bool), String> {
    emit("prepare", 0.0, None);
    let src = PathBuf::from(path);
    let bytes = std::fs::read(&src).map_err(|e| format!("Não foi possível ler o arquivo: {e}"))?;
    let hash = musiquinhas_import::file_hash(&bytes);
    let key = Origin::dedup_key(&hash, page, region);
    if let Some(existing) = state.scores.find_by_hash(&key).map_err(|e| e.to_string())? {
        return Ok((existing.meta.id, true));
    }

    // Keep a private copy of the original for the side-by-side review.
    let originals = state.data_dir.join("originals");
    std::fs::create_dir_all(&originals).map_err(|e| e.to_string())?;
    let stored_name = format!("{hash}.pdf");
    let stored = originals.join(&stored_name);
    if !stored.exists() {
        std::fs::write(&stored, &bytes).map_err(|e| e.to_string())?;
    }
    let page_count = lib.page_count(&stored).map_err(|e| e.to_string())?;

    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "partitura".into());
    let r = region.map(|[x, y, w, h]| Region { x, y, w, h });

    // Notation program PDFs: read the symbols straight from the file (milliseconds, exact).
    // Image recognition stays for scans, old fonts, or when too few measures add up.
    emit("vector", 0.02, None);
    let vector = musiquinhas_import::vector::convert(lib, &stored, page.map(|p| p as usize), r);
    let musicxml = match vector {
        Ok(v) if v.report.quality() >= VECTOR_MIN_QUALITY || audiveris.is_none() => {
            v.musicxml.into_bytes()
        }
        other => {
            let Some(audiveris) = audiveris else {
                return Err(match other {
                    Err(e) => {
                        format!("Este PDF precisa do módulo de reconhecimento de partituras ({e}).")
                    }
                    Ok(_) => "Instale o módulo de reconhecimento de partituras primeiro".into(),
                });
            };
            omr_transcribe(
                state, lib, audiveris, &stored, &hash, &stem, page_count, page, r, cancel, emit,
            )?
        }
    };

    emit("save", 0.97, None);
    let mut doc = musiquinhas_import::musicxml::read(&musicxml).map_err(|e| e.to_string())?;
    // Systematic OMR mistakes (missed time signature, stray clef "8"): docs/adr/0022.
    // The vector reading already has both right; the repair only acts when <time> is missing.
    let (xml, repairs) = musiquinhas_import::repair::repair_omr(&doc.xml);
    if repairs.any() {
        doc.xml = xml;
    }
    // The title is the file name: text recognized on the page is often a subtitle or
    // garbled. It can be renamed in the review.
    let name = title_from_file_name(&stem);
    let title = match page {
        Some(p) => format!("{name} · pág. {}", p + 1),
        None => name,
    };
    let score = Score {
        meta: EntityMeta::new_at(Utc::now()),
        title,
        composer: doc.composer,
        source: ScoreSource::Pdf,
        file_hash: key,
        musicxml: doc.xml,
        mei: None,
        origin: Some(Origin {
            file: stored_name,
            page_count: page_count as u32,
            page,
            region,
        }),
        review_status: ReviewStatus::NeedsReview,
    };
    state.scores.insert(&score).map_err(|e| e.to_string())?;
    emit("done", 1.0, None);
    Ok((score.meta.id, false))
}

/// Share of measures that must add up for the vector reading to be kept over OMR.
const VECTOR_MIN_QUALITY: f32 = 0.8;

/// Image recognition with Audiveris (whole PDF, or one page / region rasterized).
#[allow(clippy::too_many_arguments)]
fn omr_transcribe(
    state: &AppState,
    lib: &PdfiumLib,
    audiveris: &musiquinhas_import::omr::Audiveris,
    stored: &Path,
    hash: &str,
    stem: &str,
    page_count: usize,
    page: Option<u32>,
    r: Option<Region>,
    cancel: Arc<AtomicBool>,
    emit: &dyn Fn(&'static str, f32, Option<String>),
) -> Result<Vec<u8>, String> {
    let work = state.data_dir.join("work").join(format!(
        "{}-{}",
        &hash[..12],
        Utc::now().timestamp_millis()
    ));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    // Whole document: Audiveris reads the PDF itself (multi-page → one score).
    // One page / region: rasterize with PDFium at 300 dpi and recognize that image.
    let (input, sheets) = match page {
        None => {
            let p = work.join(format!("{}.pdf", safe(stem)));
            std::fs::copy(stored, &p).map_err(|e| e.to_string())?;
            (p, page_count as u32)
        }
        Some(pg) => {
            emit("rasterize", 0.02, None);
            let png = lib
                .page_region_png(stored, pg as usize, r, OMR_DPI)
                .map_err(|e| e.to_string())?;
            let p = work.join(format!("{}-p{}.png", safe(stem), pg + 1));
            std::fs::write(&p, png).map_err(|e| e.to_string())?;
            (p, 1)
        }
    };

    emit("omr", 0.05, None);
    let mxl = audiveris
        .transcribe(&input, &work.join("out"), sheets, cancel, |ev| {
            if let OmrEvent::Step { progress, step, .. } = ev {
                emit("omr", 0.05 + progress * 0.9, Some(step));
            }
        })
        .map_err(|e| match e {
            ImportError::Cancelled => "Importação cancelada".to_owned(),
            other => other.to_string(),
        })?;

    let _ = std::fs::remove_dir_all(&work);
    Ok(mxl)
}

fn safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

// ---- Review ------------------------------------------------------------------------------

/// Saves the reviewed notation (MEI) and, optionally, marks the score as reviewed.
#[tauri::command]
pub fn score_save_review(
    id: Id,
    mei: String,
    reviewed: bool,
    title: Option<String>,
    state: State<'_, AppState>,
) -> CmdResult<()> {
    let mut s = state
        .scores
        .get(id)
        .map_err(|e| e.to_string())?
        .ok_or("Partitura não encontrada")?;
    s.mei = Some(mei);
    if reviewed {
        s.review_status = ReviewStatus::Reviewed;
    }
    if let Some(t) = title.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty()) {
        s.title = t;
    }
    s.meta.touch(Utc::now());
    state.scores.update(&s).map_err(|e| e.to_string())
}

/// "the-world-we-knew_lead sheet" → "The world we knew lead sheet".
fn title_from_file_name(stem: &str) -> String {
    let words: Vec<&str> = stem
        .split(|c: char| c == '-' || c == '_' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect();
    let joined = words.join(" ");
    let mut chars = joined.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "Partitura".to_owned(),
    }
}

#[cfg(test)]
mod title_tests {
    use super::title_from_file_name;

    #[test]
    fn titles_come_from_the_file_name() {
        assert_eq!(
            title_from_file_name("the-world-we-knew_lead  sheet"),
            "The world we knew lead sheet"
        );
        assert_eq!(title_from_file_name("Asa Branca"), "Asa Branca");
        assert_eq!(title_from_file_name("--"), "Partitura");
    }
}
