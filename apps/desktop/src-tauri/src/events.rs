//! Background thread that reports playback position to the UI at ~60 Hz and services the
//! audio engine (SoundFont delivery, garbage collection).

use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

pub const POSITION: &str = "player://position";
pub const ENDED: &str = "player://ended";
pub const AUDIO_READY: &str = "audio://ready";
pub const AUDIO_ERROR: &str = "audio://error";

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Position {
    tick: f64,
    playing: bool,
    counting_in: bool,
    bpm: f64,
}

pub fn spawn_position_emitter(app: AppHandle) {
    thread::Builder::new()
        .name("position-emitter".into())
        .spawn(move || {
            let mut last: Option<Position> = None;
            let mut last_ended = 0;
            let mut reported_error = false;
            loop {
                thread::sleep(Duration::from_micros(16_667));
                let state = app.state::<AppState>();
                // The engine starts lazily (first use or `audio_warmup`); until then there is
                // nothing to report.
                let engine = match state.audio_if_started() {
                    Some(Ok(engine)) => engine,
                    Some(Err(e)) => {
                        if !std::mem::replace(&mut reported_error, true) {
                            let _ = app.emit(AUDIO_ERROR, e.clone());
                        }
                        thread::sleep(Duration::from_millis(500));
                        continue;
                    }
                    None => {
                        thread::sleep(Duration::from_millis(50));
                        continue;
                    }
                };

                match engine.pump() {
                    Some(Ok(())) => {
                        let _ = app.emit(AUDIO_READY, ());
                    }
                    Some(Err(e)) => {
                        let msg = e.to_string();
                        if let Ok(mut slot) = state.soundfont_error.lock() {
                            *slot = Some(msg.clone());
                        }
                        let _ = app.emit(AUDIO_ERROR, msg);
                    }
                    None => {}
                }

                let shared = engine.shared();
                let now = Position {
                    tick: shared.position(),
                    playing: shared.playing.load(Ordering::Relaxed),
                    counting_in: shared.counting_in.load(Ordering::Relaxed),
                    bpm: shared.bpm(),
                };
                if last != Some(now) {
                    let _ = app.emit(POSITION, now);
                    last = Some(now);
                }
                let ended = shared.ended_seq.load(Ordering::Relaxed);
                if ended != last_ended {
                    last_ended = ended;
                    let _ = app.emit(ENDED, ());
                }
            }
        })
        .expect("spawn position emitter");
}
