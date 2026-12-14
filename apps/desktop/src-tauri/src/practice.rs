//! Practice mode: microphone (note detection) or MIDI instrument → score following →
//! judgements + tempo control of the accompaniment, and a `PracticeSession` record at the
//! end.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chrono::Utc;
use musiquinhas_audio::input::MicInput;
use musiquinhas_audio::midi_input::{self, MidiIn, MidiNoteOn};
use musiquinhas_audio::Command;
use musiquinhas_core::Id;
use musiquinhas_practice::detect::Detector;
use musiquinhas_practice::follow::{
    Action, Conductor, ExpectedNote, Follower, Judgement, Stats, Verdict,
};
use musiquinhas_practice::session::{measure_results, to_session, RunSummary};
use musiquinhas_storage::PracticeRepository;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDto {
    tick: u64,
    pitch: u8,
    id: String,
    /// Written measure number, for accuracy by passage.
    #[serde(default)]
    measure: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeOptions {
    score_id: Id,
    notes: Vec<NoteDto>,
    /// Engine tracks muted while practicing: the musician's part, or every track when
    /// the music should not play along.
    tracks: Vec<u8>,
    ppq: u32,
    follow_tempo: bool,
    wait_for_me: bool,
    count_in: bool,
    instrument: String,
    /// The score's written tempo (quarter-note BPM).
    written_bpm: Option<f64>,
    /// MIDI input name to play on; `None` listens to the microphone.
    #[serde(default)]
    midi_input: Option<String>,
}

/// Where the musician's notes come from.
enum Source {
    Mic {
        mic: MicInput,
        /// Samples fed to the detector.
        consumed: u64,
        buf: Vec<f32>,
    },
    Midi {
        midi: MidiIn,
        buf: Vec<MidiNoteOn>,
    },
}

impl Source {
    fn open(midi_input: Option<&str>) -> CmdResult<Self> {
        match midi_input {
            None => {
                let mic = MicInput::start().map_err(|e| format!("Microfone: {e}"))?;
                Ok(Self::Mic {
                    mic,
                    consumed: 0,
                    buf: Vec::with_capacity(8192),
                })
            }
            Some(name) => Ok(Self::Midi {
                midi: MidiIn::start(Some(name)).map_err(|e| format!("MIDI: {e}"))?,
                buf: Vec::new(),
            }),
        }
    }

    fn device(&self) -> String {
        match self {
            Self::Mic { mic, .. } => mic.device.clone(),
            Self::Midi { midi, .. } => midi.device.clone(),
        }
    }

    /// The microphone's note detector. It is not `Send`, so the practice thread makes it.
    fn detector(&self) -> Option<Detector> {
        match self {
            Self::Mic { mic, .. } => Some(Detector::new(mic.sample_rate)),
            Self::Midi { .. } => None,
        }
    }

    /// New note onsets as (seconds since the note started, MIDI pitch), waiting at most
    /// `tick`. A MIDI key press returns at once; the microphone is read every `tick`.
    fn poll(&mut self, detector: Option<&mut Detector>, out: &mut Vec<(f64, f32)>, tick: Duration) {
        out.clear();
        match self {
            Self::Mic { mic, consumed, buf } => {
                std::thread::sleep(tick);
                buf.clear();
                mic.read(buf);
                let Some(detector) = detector else { return };
                let onsets = detector.push(buf);
                *consumed += buf.len() as u64;
                let rate = f64::from(mic.sample_rate);
                for o in onsets {
                    // Including capture latency.
                    out.push(((*consumed as f64 / rate - o.time) + mic.latency_s(), o.midi));
                }
            }
            Self::Midi { midi, buf } => {
                buf.clear();
                midi.wait(tick, buf);
                for n in buf.iter() {
                    out.push((n.at.elapsed().as_secs_f64(), f32::from(n.key)));
                }
            }
        }
    }
}

/// MIDI inputs the OS exposes now (USB, or Bluetooth LE once paired in the system).
#[tauri::command]
pub fn midi_inputs() -> CmdResult<Vec<String>> {
    midi_input::list_inputs().map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct JudgementDto {
    index: usize,
    id: String,
    verdict: musiquinhas_practice::follow::Verdict,
    played: Option<f32>,
    expected: u8,
    error_beats: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Live {
    /// `None` with a MIDI instrument.
    level_db: Option<f32>,
    speed: f64,
    waiting: bool,
    pitch: Option<f32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeResult {
    session_id: Option<Id>,
    stats: Stats,
    duration_s: f64,
    bpm: f64,
}

pub struct Run {
    stop: Arc<AtomicBool>,
    restart: Arc<AtomicBool>,
    handle: Option<JoinHandle<PracticeResult>>,
}

#[derive(Default)]
pub struct PracticeState {
    run: Mutex<Option<Run>>,
}

#[tauri::command]
pub fn practice_start(
    opts: PracticeOptions,
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<String> {
    let mut slot = state.practice.run.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Err("Já existe uma prática em andamento".into());
    }
    let engine = state.audio()?;
    let source = Source::open(opts.midi_input.as_deref())?;
    let device = source.device();
    // Where "start over" goes back to.
    let start_tick = engine.shared().position().max(0.0);

    for &t in &opts.tracks {
        engine
            .send(Command::SetMute {
                track: t,
                muted: true,
            })
            .map_err(|e| e.to_string())?;
    }
    engine
        .send(Command::SetCountIn(opts.count_in))
        .map_err(|e| e.to_string())?;
    engine.send(Command::Play).map_err(|e| e.to_string())?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let restart = Arc::new(AtomicBool::new(false));
    let restart2 = restart.clone();
    let handle = std::thread::Builder::new()
        .name("practice".into())
        .spawn(move || run(app, source, opts, stop2, restart2, start_tick))
        .map_err(|e| e.to_string())?;
    *slot = Some(Run {
        stop,
        restart,
        handle: Some(handle),
    });
    Ok(device)
}

/// Starts the running practice over: back to where it began, every mark cleared.
#[tauri::command]
pub fn practice_restart(state: State<'_, AppState>) -> CmdResult<()> {
    let slot = state.practice.run.lock().map_err(|e| e.to_string())?;
    let run = slot.as_ref().ok_or("Nenhuma prática em andamento")?;
    run.restart.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub fn practice_stop(state: State<'_, AppState>) -> CmdResult<PracticeResult> {
    let run = state
        .practice
        .run
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or("Nenhuma prática em andamento")?;
    run.stop.store(true, Ordering::Relaxed);
    let mut run = run;
    run.handle
        .take()
        .ok_or("prática sem thread")?
        .join()
        .map_err(|_| "a prática terminou com erro".into())
}

fn run(
    app: AppHandle,
    mut source: Source,
    opts: PracticeOptions,
    stop: Arc<AtomicBool>,
    restart: Arc<AtomicBool>,
    start_tick: f64,
) -> PracticeResult {
    let state = app.state::<AppState>();
    let Ok(engine) = state.audio() else {
        return PracticeResult {
            session_id: None,
            stats: Stats::default(),
            duration_s: 0.0,
            bpm: 0.0,
        };
    };
    let shared = engine.shared();
    let notes = opts
        .notes
        .iter()
        .map(|n| ExpectedNote {
            tick: n.tick,
            pitch: n.pitch,
            id: n.id.clone(),
        })
        .collect();
    // A MIDI instrument gives exact notes, chords included.
    let mut follower = match source {
        Source::Mic { .. } => Follower::new(notes, opts.ppq),
        Source::Midi { .. } => Follower::polyphonic(notes, opts.ppq),
    };
    follower.early_is_hit = opts.wait_for_me;
    follower.strict = opts.wait_for_me;
    let expected: Vec<(String, u8)> = follower
        .notes()
        .iter()
        .map(|n| (n.id.clone(), n.pitch))
        .collect();
    let speed0 = 1.0;
    let mut conductor = Conductor::new(opts.follow_tempo, opts.wait_for_me, speed0);
    let started = Utc::now();
    let t0 = Instant::now();
    let mut onsets: Vec<(f64, f32)> = Vec::new();
    let mut detector = source.detector();
    let mut waiting = false;
    let mut last_live = Instant::now();
    let mut last_pitch: Option<f32> = None;
    let mut bpm_sum = 0.0;
    let mut bpm_n = 0u64;
    let ended_at_start = shared.ended_seq.load(Ordering::Relaxed);
    // A run-through starts at the first note, ends on its own and never waits.
    let from_start = follower
        .notes()
        .first()
        .is_none_or(|n| shared.position() <= n.tick as f64);
    let mut waits = 0u32;
    let mut reached_end = false;

    let emit = |j: &Judgement| {
        let (id, pitch) = expected.get(j.index).cloned().unwrap_or_default();
        let _ = app.emit(
            "practice://judgement",
            JudgementDto {
                index: j.index,
                id,
                verdict: j.verdict,
                played: j.played,
                expected: pitch,
                error_beats: j.error_beats,
            },
        );
    };

    while !stop.load(Ordering::Relaxed) {
        source.poll(detector.as_mut(), &mut onsets, Duration::from_millis(8));
        if restart.swap(false, Ordering::Relaxed) {
            // Notes played before the restart go away with the old marks.
            onsets.clear();
            follower.reset();
            conductor = Conductor::new(opts.follow_tempo, opts.wait_for_me, speed0);
            waiting = false;
            waits = 0;
            let _ = engine.send(Command::Pause);
            let _ = engine.send(Command::SetSpeed(speed0));
            let _ = engine.send(Command::Seek(start_tick));
            let _ = engine.send(Command::Play);
            let _ = app.emit("practice://restart", ());
            continue;
        }
        let now_s = t0.elapsed().as_secs_f64();
        let pos = shared.position();
        let bpm = shared.bpm().max(1.0); // already includes the speed
        let tps_now = bpm * f64::from(opts.ppq) / 60.0;
        let playing = shared.playing.load(Ordering::Relaxed);
        let counting = shared.counting_in.load(Ordering::Relaxed);
        if playing && !counting {
            bpm_sum += bpm;
            bpm_n += 1;
        }

        for &(age, pitch) in &onsets {
            last_pitch = Some(pitch);
            if counting {
                continue;
            }
            // `age`: how long ago the note started.
            let tick = if playing { pos - age * tps_now } else { pos };
            let judged = follower.on_onset(tick.max(0.0), pitch, now_s - age);
            for j in &judged {
                emit(j);
            }
            // Waiting for the musician: the music goes where they are, at once.
            let ahead = judged
                .iter()
                .filter(|j| !matches!(j.verdict, Verdict::WrongPitch | Verdict::Missed))
                .filter_map(|j| follower.notes().get(j.index))
                .map(|n| n.tick as f64)
                .fold(f64::NAN, f64::max);
            if opts.wait_for_me && ahead > pos {
                let _ = engine.send(Command::Seek(ahead));
            }
            // The awaited note (every note of a chord) is done: continue at once, without a
            // new count-in. A wrong note keeps the music waiting.
            let done = follower
                .next_expected()
                .is_none_or(|n| n.tick as f64 > ahead.max(pos));
            if waiting && done && !judged.is_empty() {
                waiting = false;
                let _ = engine.send(Command::Resume);
            }
        }

        if playing && !counting {
            for j in follower.expire(pos) {
                emit(&j);
            }
            let written_tps = tps_now / conductor.speed().max(0.01);
            match conductor.update(&follower, pos, now_s, written_tps) {
                Action::Speed(s) => {
                    let _ = engine.send(Command::SetSpeed(s));
                }
                Action::Wait(tick) if !waiting => {
                    waiting = true;
                    waits += 1;
                    let _ = engine.send(Command::Pause);
                    let _ = engine.send(Command::Seek(tick as f64));
                }
                Action::Wait(_) => {}
            }
        }

        if last_live.elapsed() >= Duration::from_millis(50) {
            last_live = Instant::now();
            let _ = app.emit(
                "practice://live",
                Live {
                    // The level meter is for the microphone only.
                    level_db: detector.as_ref().map(|d| d.level_db),
                    speed: conductor.speed(),
                    waiting,
                    pitch: last_pitch,
                },
            );
        }

        // Song finished on its own.
        if shared.ended_seq.load(Ordering::Relaxed) != ended_at_start {
            for j in follower.expire(f64::MAX) {
                emit(&j);
            }
            let _ = app.emit("practice://finished", ());
            reached_end = true;
            break;
        }
    }

    // Restore the musician's part and stop.
    let _ = engine.send(Command::Pause);
    let _ = engine.send(Command::SetSpeed(1.0));
    for &t in &opts.tracks {
        let _ = engine.send(Command::SetMute {
            track: t,
            muted: false,
        });
    }
    drop(source);

    let stats = follower.stats();
    let measure_of: std::collections::HashMap<&str, u32> = opts
        .notes
        .iter()
        .map(|n| (n.id.as_str(), n.measure))
        .collect();
    let measures = measure_results(follower.notes().iter().zip(follower.verdicts()).filter_map(
        |(n, v)| {
            let v = (*v)?;
            let right = !matches!(v, Verdict::WrongPitch | Verdict::Missed);
            Some((measure_of.get(n.id.as_str()).copied().unwrap_or(0), right))
        },
    ));
    let ended = Utc::now();
    let avg_bpm = if bpm_n > 0 {
        bpm_sum / bpm_n as f64
    } else {
        0.0
    };
    let duration_s = t0.elapsed().as_secs_f64();
    let mut session_id = None;
    // Very short runs (an accidental click) are not recorded.
    if duration_s >= 10.0 {
        let session = to_session(&RunSummary {
            score_id: opts.score_id,
            started_at: started,
            ended_at: ended,
            bpm: avg_bpm,
            instrument: opts.instrument.clone(),
            loops: Vec::new(),
            stats: Some(stats.clone()),
            target_bpm: opts.written_bpm,
            completed: from_start && reached_end && waits == 0 && stats.missed * 10 <= stats.total,
            measures,
        });
        if state.practice_sessions.insert(&session).is_ok() {
            session_id = Some(session.meta.id);
        }
    }
    PracticeResult {
        session_id,
        stats,
        duration_s,
        bpm: avg_bpm,
    }
}
