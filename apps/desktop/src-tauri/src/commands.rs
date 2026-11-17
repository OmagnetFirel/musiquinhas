use musiquinhas_storage::ScoreRepository;
use serde::Serialize;
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    schema_version: u32,
    score_count: usize,
    data_dir: String,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    let score_count = state.scores.list().map_err(|e| e.to_string())?.len();
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        schema_version: state.schema_version,
        score_count,
        data_dir: state.data_dir.display().to_string(),
    })
}
