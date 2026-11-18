//! Acceptance (phase 4): "playing the Bella Ciao melody, the app accompanies and marks hits
//! and errors per note" — simulated end to end without a microphone:
//!
//! score MIDI (Verovio) → expected notes → synthesized performance at 85% tempo with timing
//! jitter and one wrong note → note detector → score follower → tempo conductor driving a
//! simulated accompaniment clock.

use musiquinhas_audio::midi;
use musiquinhas_audio::song::{Song, SongEventKind};
use musiquinhas_practice::detect::Detector;
use musiquinhas_practice::follow::{Action, Conductor, ExpectedNote, Follower, Verdict};

const SR: u32 = 48_000;

fn synth_note(out: &mut [f32], midi: f32, start: f64, dur: f64) {
    let f = 440.0 * 2f32.powf((midi - 69.0) / 12.0);
    let s0 = (start * f64::from(SR)) as usize;
    let len = (dur * f64::from(SR)) as usize;
    for i in 0..len.min(out.len().saturating_sub(s0)) {
        let t = i as f32 / SR as f32;
        // Flute-ish: quick attack, steady tone, short release.
        let env = (t / 0.01).min(1.0) * ((len - i) as f32 / (0.02 * SR as f32)).min(1.0) * 0.25;
        let w = 2.0 * std::f32::consts::PI * f * t;
        out[s0 + i] += env * (w.sin() + 0.3 * (2.0 * w).sin() + 0.1 * (3.0 * w).sin());
    }
}

#[test]
fn bella_ciao_is_followed_and_judged_note_by_note() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/musicxml/bella-ciao.mid"
    ))
    .unwrap();
    let song = Song::from_midi(&midi::parse(&data).unwrap());
    let ppq = song.ppq;
    let notes: Vec<ExpectedNote> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            SongEventKind::NoteOn { key, .. } => Some(ExpectedNote {
                tick: e.tick,
                pitch: key,
                id: format!("n{}", e.tick),
            }),
            _ => None,
        })
        .collect();
    assert_eq!(notes.len(), 80, "Bella Ciao with its repeat");
    let written_bpm = song.bpm_at(0.0);
    let written_tps = written_bpm * f64::from(ppq) / 60.0;

    // The musician: 85% of the written tempo, ±15 ms jitter, note 20 played a semitone sharp.
    let factor = 0.85;
    let wrong = 20;
    let sec = |tick: u64| tick as f64 / (written_tps * factor);
    let total = sec(song.end_tick) + 1.0;
    let mut audio = vec![0.0f32; (total * f64::from(SR)) as usize];
    for (i, n) in notes.iter().enumerate() {
        let jitter = ((i * 7919) % 31) as f64 / 1000.0 - 0.015;
        let start = sec(n.tick) + jitter;
        let next = notes.get(i + 1).map_or(sec(song.end_tick), |m| sec(m.tick));
        let dur = (next - sec(n.tick) - 0.045).max(0.06);
        let pitch = f32::from(n.pitch) + if i == wrong { 1.0 } else { 0.0 };
        synth_note(&mut audio, pitch, start.max(0.0), dur);
    }

    // Live loop at 10 ms steps: detector → follower → conductor → accompaniment clock.
    let mut det = Detector::new(SR);
    let mut follower = Follower::new(notes.clone(), ppq);
    let mut conductor = Conductor::new(true, false, 1.0);
    let mut engine = 0.0f64;
    let step = (SR / 100) as usize;
    let mut fed = 0usize;
    let mut judgements = Vec::new();
    while fed < audio.len() {
        let end = (fed + step).min(audio.len());
        let onsets = det.push(&audio[fed..end]);
        fed = end;
        let now = fed as f64 / f64::from(SR);
        let tps_now = written_tps * conductor.speed();
        for o in onsets {
            let age = now - o.time;
            let tick = (engine - age * tps_now).max(0.0);
            judgements.extend(follower.on_onset(tick, o.midi, o.time));
        }
        judgements.extend(follower.expire(engine));
        if let Action::Speed(s) = conductor.update(&follower, engine, now, written_tps) {
            engine += written_tps * s * 0.01;
        }
    }
    judgements.extend(follower.expire(f64::MAX));

    let stats = follower.stats();
    let verdict_of = |i: usize| judgements.iter().find(|j| j.index == i).map(|j| j.verdict);
    println!("{stats:?}, speed {:.3}", conductor.speed());
    assert_eq!(stats.judged, 80, "every note judged");
    assert_eq!(
        verdict_of(wrong),
        Some(Verdict::WrongPitch),
        "the wrong note is flagged"
    );
    assert_eq!(stats.wrong, 1, "only the wrong note has a wrong pitch");
    assert!(stats.missed <= 1, "{stats:?}");
    assert!(
        stats.timing >= 0.85,
        "most notes in time once the tempo is followed: {stats:?}"
    );
    let tempo = follower.ticks_per_second().unwrap() / written_tps;
    assert!(
        (tempo - factor).abs() < 0.04,
        "musician tempo estimated as {tempo:.3}"
    );
    assert!(
        (conductor.speed() - factor).abs() < 0.08,
        "accompaniment follows: {:.3}",
        conductor.speed()
    );
}
