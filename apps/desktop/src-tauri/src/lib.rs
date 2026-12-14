//! Tauri shell: wires the domain crates to the webview through commands and events.
//! Business logic lives in `crates/*`; this crate only adapts and transports.

mod arrange;
mod charts;
mod commands;
mod events;
mod lessons;
mod metrics;
mod modules;
mod pdf_import;
mod practice;
mod state;

use std::path::PathBuf;

use tauri::path::BaseDirectory;
use tauri::Manager;

const SOUNDFONT: &str = "soundfonts/GeneralUser-GS.sf2";

fn find_pdfium(app: &tauri::App) -> Option<musiquinhas_import::pdf::PdfiumLib> {
    let bundled = app.path().resolve("pdfium", BaseDirectory::Resource).ok();
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("pdfium");
    bundled
        .into_iter()
        .chain([dev])
        .map(musiquinhas_import::pdf::PdfiumLib::new)
        .find(|l| l.is_available())
}

fn find_soundfont(app: &tauri::App) -> Option<PathBuf> {
    let bundled = app.path().resolve(SOUNDFONT, BaseDirectory::Resource).ok();
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join(SOUNDFONT);
    bundled.into_iter().chain([dev]).find(|p| p.is_file())
}

/// Process start, for the cold-start measurement (`app_ready`).
pub static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
/// End of the backend setup (database, resources), for the same measurement.
pub static SETUP_DONE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub fn run() {
    STARTED.get_or_init(std::time::Instant::now);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let state = state::AppState::open(&data_dir, find_soundfont(app), find_pdfium(app))?;
            app.manage(state);
            events::spawn_position_emitter(app.handle().clone());
            SETUP_DONE.get_or_init(std::time::Instant::now);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::app_licenses,
            commands::app_ready,
            commands::audio_warmup,
            commands::import_score,
            commands::list_scores,
            commands::get_score,
            commands::delete_score,
            commands::player_load,
            commands::player_play,
            commands::player_pause,
            commands::player_stop,
            commands::player_seek,
            commands::player_set_speed,
            commands::player_set_transpose,
            commands::player_set_program,
            commands::player_set_mute,
            commands::player_set_solo,
            commands::player_set_loop,
            commands::player_set_metronome,
            commands::player_set_count_in,
            commands::audio_status,
            pdf_import::pdf_inspect,
            pdf_import::pdf_page_image,
            pdf_import::score_original_image,
            pdf_import::omr_status,
            pdf_import::omr_install,
            pdf_import::omr_uninstall,
            pdf_import::pdf_import,
            pdf_import::import_cancel,
            pdf_import::score_save_review,
            charts::chart_import,
            charts::chart_list,
            charts::chart_get,
            charts::chart_save,
            charts::chart_delete,
            charts::chart_original_image,
            charts::harmony_analyse,
            charts::chart_play,
            charts::player_accompany,
            arrange::harmonize,
            arrange::chord_shapes,
            practice::practice_start,
            practice::practice_stop,
            practice::practice_restart,
            practice::midi_inputs,
            metrics::metrics_overview,
            metrics::metrics_score,
            metrics::metrics_seed,
            metrics::metrics_clear_simulated,
            lessons::lesson_play,
            lessons::lesson_play_midi,
            lessons::lesson_stop,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Musiquinhas");
}
