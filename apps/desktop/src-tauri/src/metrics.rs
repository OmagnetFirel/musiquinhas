//! Metrics screen: aggregates of the practice sessions, and the development seed of
//! simulated sessions (only offered by the UI in development builds).

use chrono::Utc;
use musiquinhas_core::Id;
use musiquinhas_import::analyze::summarize;
use musiquinhas_practice::metrics::{overview, score_metrics, Overview, ScoreMetrics};
use musiquinhas_practice::seed::{simulated_sessions, SeedScore};
use musiquinhas_storage::{PracticeRepository, ScoreRepository};
use tauri::State;

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

/// `offset_min`: the local UTC offset in minutes (east positive), so days are local days.
#[tauri::command]
pub fn metrics_overview(offset_min: i32, state: State<'_, AppState>) -> CmdResult<Overview> {
    let sessions = state
        .practice_sessions
        .list(None)
        .map_err(|e| e.to_string())?;
    Ok(overview(&sessions, Utc::now(), offset_min))
}

#[tauri::command]
pub fn metrics_score(
    score_id: Id,
    offset_min: i32,
    state: State<'_, AppState>,
) -> CmdResult<ScoreMetrics> {
    let sessions = state
        .practice_sessions
        .list(Some(score_id))
        .map_err(|e| e.to_string())?;
    Ok(score_metrics(&sessions, score_id, offset_min))
}

/// Replaces the simulated history with a fresh one over the library's first scores.
/// Returns the number of sessions created.
#[tauri::command]
pub fn metrics_seed(offset_min: i32, state: State<'_, AppState>) -> CmdResult<usize> {
    let scores = state.scores.list().map_err(|e| e.to_string())?;
    let seed: Vec<SeedScore> = scores
        .iter()
        .take(4)
        .map(|s| {
            let summary = summarize(&s.musicxml).unwrap_or_default();
            SeedScore {
                id: s.meta.id,
                title: s.title.clone(),
                target_bpm: summary
                    .tempos
                    .first()
                    .map_or(100, |t| t.round().clamp(30.0, 300.0) as u16),
                measures: (summary.measures as u32).clamp(4, 400),
            }
        })
        .collect();
    if seed.is_empty() {
        return Err("Importe ao menos uma partitura antes de simular sessões".into());
    }
    let sessions = simulated_sessions(&seed, Utc::now(), offset_min, 42);
    state
        .practice_sessions
        .delete_simulated()
        .map_err(|e| e.to_string())?;
    state
        .practice_sessions
        .insert_many(&sessions)
        .map_err(|e| e.to_string())?;
    Ok(sessions.len())
}

#[tauri::command]
pub fn metrics_clear_simulated(state: State<'_, AppState>) -> CmdResult<usize> {
    state
        .practice_sessions
        .delete_simulated()
        .map_err(|e| e.to_string())
}
