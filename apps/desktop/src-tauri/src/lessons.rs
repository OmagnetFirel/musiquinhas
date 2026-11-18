//! Theory lessons: short audible examples on the preview channel, without touching the
//! score loaded in the player (which only pauses).

use base64::Engine as _;
use musiquinhas_audio::midi;
use musiquinhas_audio::preview::{Preview, PreviewNote};
use musiquinhas_audio::{Command, Song};
use serde::Deserialize;
use tauri::State;

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDto {
    start_ms: u32,
    dur_ms: u32,
    key: u8,
    #[serde(default = "default_velocity")]
    velocity: u8,
}

fn default_velocity() -> u8 {
    96
}

fn play(preview: Preview, state: &AppState) -> CmdResult<u32> {
    let ms = preview.duration_ms();
    state
        .audio()?
        .send(Command::Preview(Box::new(preview)))
        .map_err(|e| e.to_string())?;
    Ok(ms)
}

/// Plays notes on the preview channel; returns the length in ms.
#[tauri::command]
pub fn lesson_play(notes: Vec<NoteDto>, program: u8, state: State<'_, AppState>) -> CmdResult<u32> {
    let notes: Vec<PreviewNote> = notes
        .iter()
        .map(|n| PreviewNote {
            start_ms: n.start_ms,
            dur_ms: n.dur_ms,
            key: n.key,
            velocity: n.velocity,
        })
        .collect();
    play(Preview::new(&notes, program), &state)
}

/// Plays a MIDI file (Verovio's rendering of a staff snippet) on the preview channel.
#[tauri::command]
pub fn lesson_play_midi(
    midi_base64: String,
    program: u8,
    state: State<'_, AppState>,
) -> CmdResult<u32> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(midi_base64.trim())
        .map_err(|e| format!("MIDI inválido: {e}"))?;
    let song = Song::from_midi(&midi::parse(&bytes).map_err(|e| format!("MIDI inválido: {e}"))?);
    play(Preview::from_song(&song, program), &state)
}

#[tauri::command]
pub fn lesson_stop(state: State<'_, AppState>) -> CmdResult<()> {
    state
        .audio()?
        .send(Command::StopPreview)
        .map_err(|e| e.to_string())
}
