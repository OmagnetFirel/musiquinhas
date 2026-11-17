//! Tauri shell: wires the domain crates to the webview through commands and events.
//! Business logic lives in `crates/*`; this crate only adapts and transports.

mod commands;
mod events;
mod state;

use std::path::PathBuf;

use tauri::path::BaseDirectory;
use tauri::Manager;

const SOUNDFONT: &str = "soundfonts/GeneralUser-GS.sf2";

fn find_soundfont(app: &tauri::App) -> Option<PathBuf> {
    let bundled = app.path().resolve(SOUNDFONT, BaseDirectory::Resource).ok();
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join(SOUNDFONT);
    bundled.into_iter().chain([dev]).find(|p| p.is_file())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let state = state::AppState::open(&data_dir, find_soundfont(app))?;
            app.manage(state);
            events::spawn_position_emitter(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running Musiquinhas");
}
