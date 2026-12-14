//! Harmonization commands: create chords from the loaded score's melody, reharmonize
//! existing chords, and plan how to play them on an instrument (docs/adr/0024).

use std::time::Instant;

use musiquinhas_arrange::harmonize::{bar_keys, key_changes, KeyAt};
use musiquinhas_arrange::reharm::{self, Input};
use musiquinhas_arrange::shapes::{self, Diagram, InstrumentOptions};
use musiquinhas_arrange::{Bar, Density, Event, Options, Style, Texture};
use musiquinhas_audio::song::{SongEventKind, DRUM_CHANNEL};
use musiquinhas_audio::{midi, Song};
use musiquinhas_core::chord;
use musiquinhas_core::harmony::Key;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// New chords from the melody.
    Create,
    /// Jazz substitutions over the given chords.
    Reharm,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChordIn {
    tick: u64,
    ticks: u64,
    symbol: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarmonizeRequest {
    mode: Mode,
    style: Style,
    density: Density,
    /// Forced key ("C", "F#m"…); `None` = found from the notes.
    key: Option<String>,
    /// Measure start ticks of the playback timeline (Verovio's timemap, repeats expanded).
    bars: Vec<u64>,
    /// The chords to reharmonize (mode `reharm`).
    #[serde(default)]
    chords: Vec<ChordIn>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarmonyEvent {
    tick: u64,
    ticks: u64,
    symbol: String,
    why: musiquinhas_arrange::Why,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarmonizeResponse {
    keys: Vec<KeyAt>,
    suggestions: Vec<Vec<HarmonyEvent>>,
    /// Time spent in the algorithm (µs), shown in the UI next to the result.
    micros: u64,
}

fn to_dto(events: Vec<Event>) -> Vec<HarmonyEvent> {
    events
        .into_iter()
        .map(|e| HarmonyEvent {
            tick: e.start,
            ticks: e.end - e.start,
            symbol: e.symbol,
            why: e.why,
        })
        .collect()
}

/// Notes of the song as `(start, end, pitch)`, drums excluded.
fn notes_of(song: &Song) -> Vec<(u64, u64, u8)> {
    let mut open: Vec<(u8, u8, u8, u64)> = Vec::new(); // track, channel, key, start
    let mut out = Vec::new();
    for e in &song.events {
        if e.channel == DRUM_CHANNEL {
            continue;
        }
        let (key, on) = match e.kind {
            SongEventKind::NoteOn { key, velocity } => (key, velocity > 0),
            SongEventKind::NoteOff { key } => (key, false),
            _ => continue,
        };
        if let Some(i) = open
            .iter()
            .position(|o| o.0 == e.track && o.1 == e.channel && o.2 == key)
        {
            let o = open.swap_remove(i);
            if e.tick > o.3 {
                out.push((o.3, e.tick, key));
            }
        }
        if on {
            open.push((e.track, e.channel, key, e.tick));
        }
    }
    out
}

/// Bars of the timeline: the given starts, or the song's meter grid.
fn bars_of(song: &Song, starts: &[u64]) -> Vec<Bar> {
    let end = song.end_tick.max(1);
    let mut starts: Vec<u64> = starts.iter().copied().filter(|t| *t < end).collect();
    starts.sort_unstable();
    starts.dedup();
    if starts.is_empty() {
        let mut t = 0;
        while t < end {
            starts.push(t);
            let m = song.meter_at(t as f64);
            t += (u64::from(song.ppq) * 4 / u64::from(m.denominator.max(1)))
                * u64::from(m.numerator.max(1));
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let m = song.meter_at(s as f64);
            Bar {
                start: s,
                end: starts.get(i + 1).copied().unwrap_or(end),
                numerator: m.numerator,
                denominator: m.denominator,
            }
        })
        .collect()
}

fn parse_key(s: &str) -> Option<Key> {
    Key::parse(s)
}

fn loaded_song(state: &AppState) -> CmdResult<Song> {
    let bytes = state
        .last_midi
        .lock()
        .map_err(err)?
        .clone()
        .ok_or("Nenhuma partitura carregada")?;
    Ok(Song::from_midi(&midi::parse(&bytes).map_err(err)?))
}

/// Harmonizes (or reharmonizes) the loaded score. Ticks are the engine's.
#[tauri::command]
pub fn harmonize(
    request: HarmonizeRequest,
    state: State<'_, AppState>,
) -> CmdResult<HarmonizeResponse> {
    let song = loaded_song(&state)?;
    let t0 = Instant::now();
    let tex = Texture::new(&notes_of(&song), bars_of(&song, &request.bars), song.ppq);
    let forced = request.key.as_deref().and_then(parse_key);
    let (keys, suggestions) = match request.mode {
        Mode::Create => {
            let h = musiquinhas_arrange::harmonize(
                &tex,
                &Options {
                    style: request.style,
                    density: request.density,
                    key: forced,
                    suggestions: 3,
                },
            );
            (h.keys, h.suggestions)
        }
        Mode::Reharm => {
            let input: Vec<Input> = request
                .chords
                .iter()
                .filter_map(|c| {
                    chord::parse_lenient(&c.symbol).map(|chord| Input {
                        start: c.tick,
                        end: c.tick + c.ticks.max(1),
                        chord,
                    })
                })
                .collect();
            if input.is_empty() {
                return Err("Nenhuma cifra para rearmonizar".into());
            }
            let keys = bar_keys(&tex, forced);
            let mut out: Vec<Vec<Event>> = Vec::new();
            for level in 0..3 {
                let e = reharm::reharmonize(&tex, &input, &keys, level);
                let same = |o: &Vec<Event>| {
                    o.len() == e.len() && o.iter().zip(&e).all(|(a, b)| a.symbol == b.symbol)
                };
                if !out.iter().any(same) {
                    out.push(e);
                }
            }
            (key_changes(&tex, &keys), out)
        }
    };
    Ok(HarmonizeResponse {
        keys,
        suggestions: suggestions.into_iter().map(to_dto).collect(),
        micros: t0.elapsed().as_micros() as u64,
    })
}

/// How to play each chord on an instrument (voice-led as a sequence). `None` entries are
/// chords that could not be read or played.
#[tauri::command]
pub fn chord_shapes(
    symbols: Vec<String>,
    instrument: String,
    options: Option<InstrumentOptions>,
) -> CmdResult<Vec<Option<Diagram>>> {
    let parsed: Vec<Option<chord::Chord>> =
        symbols.iter().map(|s| chord::parse_lenient(s)).collect();
    let known: Vec<chord::Chord> = parsed.iter().flatten().cloned().collect();
    let planned = shapes::plan_for(&instrument, &known, options.unwrap_or_default())
        .ok_or_else(|| format!("Instrumento desconhecido: {instrument}"))?;
    let mut it = planned.into_iter();
    Ok(parsed
        .iter()
        .map(|p| p.as_ref().and_then(|_| it.next().flatten()))
        .collect())
}
