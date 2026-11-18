//! Monophonic note detector: turns microphone samples into note onsets with pitch.
//!
//! - **Pitch**: McLeod pitch method (`pitch-detection` crate) on a 2048-sample window,
//!   evaluated every hop (256 samples ≈ 5 ms at 48 kHz).
//! - **Onsets**: (a) energy attacks — the short-term level jumps ≥ 6 dB above its recent
//!   minimum; (b) legato pitch changes — a new stable pitch while the sound continues.
//!   An onset is reported once its pitch is stable for a few hops (≈ 15–25 ms later),
//!   timestamped at the attack itself.

use pitch_detection::detector::mcleod::McLeodDetector;
use pitch_detection::detector::PitchDetector;

pub const WINDOW: usize = 2048;
pub const HOP: usize = 256;
/// Below this level (dBFS) the input is considered silence.
const FLOOR_DB: f32 = -48.0;
const ATTACK_DB: f32 = 6.0;
const REFRACTORY_S: f64 = 0.06;
const STABLE_HOPS: usize = 3;
const MAX_WAIT_HOPS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteOnset {
    /// Seconds since the detector started (at the attack).
    pub time: f64,
    /// MIDI pitch (fractional; 69.0 = A4).
    pub midi: f32,
    pub clarity: f32,
    /// Level in dBFS at the onset.
    pub level_db: f32,
}

pub fn hz_to_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

struct Pending {
    time: f64,
    pitches: Vec<f32>,
    clarity: f32,
    level: f32,
    waited: usize,
}

pub struct Detector {
    sample_rate: f32,
    mcleod: McLeodDetector<f32>,
    window: Vec<f32>,
    /// Samples received but not yet a full hop.
    fill: Vec<f32>,
    processed: u64,
    /// Lowest level since the last attack (an attack needs a rise from here).
    min_since_onset: f32,
    last_onset: f64,
    pending: Option<Pending>,
    current_pitch: Option<f32>,
    pitch_run: Vec<f32>,
    pitch_run_start: f64,
    /// Latest input level (for a meter).
    pub level_db: f32,
}

impl Detector {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate as f32,
            mcleod: McLeodDetector::new(WINDOW, WINDOW / 2),
            window: vec![0.0; WINDOW],
            fill: Vec::with_capacity(HOP),
            processed: 0,
            min_since_onset: -120.0,
            last_onset: -1.0,
            pending: None,
            current_pitch: None,
            pitch_run: Vec::new(),
            pitch_run_start: 0.0,
            level_db: -120.0,
        }
    }

    fn now(&self) -> f64 {
        self.processed as f64 / f64::from(self.sample_rate)
    }

    /// Feeds mono samples; returns the onsets confirmed by them.
    pub fn push(&mut self, samples: &[f32]) -> Vec<NoteOnset> {
        let mut out = Vec::new();
        for &s in samples {
            self.fill.push(s);
            if self.fill.len() == HOP {
                self.window.drain(..HOP);
                self.window.extend_from_slice(&self.fill);
                self.fill.clear();
                self.processed += HOP as u64;
                if let Some(o) = self.hop() {
                    out.push(o);
                }
            }
        }
        out
    }

    fn hop(&mut self) -> Option<NoteOnset> {
        let now = self.now();
        // Short-term level over the last two hops.
        let tail = &self.window[WINDOW - 2 * HOP..];
        let rms = (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt();
        let db = 20.0 * rms.max(1e-9).log10();
        self.level_db = db;
        let recent_min = self.min_since_onset;
        self.min_since_onset = self.min_since_onset.min(db);

        let pitch = if db > FLOOR_DB {
            self.mcleod
                .get_pitch(&self.window, self.sample_rate as usize, 0.5, 0.75)
                .filter(|p| (50.0..2000.0).contains(&p.frequency))
                .map(|p| (hz_to_midi(p.frequency), p.clarity))
        } else {
            None
        };

        // Silence ends the current note.
        if db <= FLOOR_DB {
            self.current_pitch = None;
            self.pitch_run.clear();
        }

        // (a) Energy attack.
        let attack = db > FLOOR_DB
            && recent_min.is_finite()
            && db - recent_min >= ATTACK_DB
            && now - self.last_onset > REFRACTORY_S;
        if attack && self.pending.is_none() {
            // Timestamp at the start of the louder hop.
            self.pending = Some(Pending {
                time: now - HOP as f64 / f64::from(self.sample_rate),
                pitches: Vec::new(),
                clarity: 0.0,
                level: db,
                waited: 0,
            });
            self.last_onset = now;
            self.min_since_onset = db;
        }
        // Keep tracking the peak of the attack so a later dip is measured from the note.
        if self.pending.is_some() {
            self.min_since_onset = self.min_since_onset.max(db);
        }

        if let Some(p) = &mut self.pending {
            p.waited += 1;
            if let Some((m, c)) = pitch {
                p.pitches.push(m);
                p.clarity = p.clarity.max(c);
                p.level = p.level.max(db);
            }
            if p.pitches.len() >= STABLE_HOPS {
                let mut v = p.pitches.clone();
                v.sort_by(f32::total_cmp);
                let midi = v[v.len() / 2];
                let onset = NoteOnset {
                    time: p.time,
                    midi,
                    clarity: p.clarity,
                    level_db: p.level,
                };
                self.pending = None;
                self.current_pitch = Some(midi);
                self.pitch_run.clear();
                return Some(onset);
            }
            if p.waited >= MAX_WAIT_HOPS {
                // A noise burst without pitch (e.g. a click): drop it.
                self.pending = None;
            }
            return None;
        }

        // (b) Legato pitch change while the sound continues.
        if let (Some((m, c)), Some(cur)) = (pitch, self.current_pitch) {
            if (m - cur).abs() >= 0.75 {
                if self.pitch_run.is_empty() || (m - self.pitch_run[0]).abs() > 0.5 {
                    self.pitch_run.clear();
                    self.pitch_run_start = now - HOP as f64 / f64::from(self.sample_rate);
                }
                self.pitch_run.push(m);
                if self.pitch_run.len() >= STABLE_HOPS && now - self.last_onset > REFRACTORY_S {
                    let mut v = self.pitch_run.clone();
                    v.sort_by(f32::total_cmp);
                    let midi = v[v.len() / 2];
                    self.current_pitch = Some(midi);
                    self.pitch_run.clear();
                    self.last_onset = now;
                    return Some(NoteOnset {
                        time: self.pitch_run_start,
                        midi,
                        clarity: c,
                        level_db: db,
                    });
                }
            } else {
                self.pitch_run.clear();
            }
        } else if let (Some((m, _)), None) = (pitch, self.current_pitch) {
            // Sound that started softly (no clear attack): adopt its pitch silently.
            self.current_pitch = Some(m);
        }
        None
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Synthesizes notes (midi, start s, duration s) with harmonics, a short attack and
    /// release, like a plucked or blown instrument.
    pub(crate) fn synth(notes: &[(f32, f64, f64)], sr: u32, total: f64) -> Vec<f32> {
        let n = (total * f64::from(sr)) as usize;
        let mut out = vec![0.0f32; n];
        for &(midi, start, dur) in notes {
            let f = 440.0 * 2f32.powf((midi - 69.0) / 12.0);
            let s0 = (start * f64::from(sr)) as usize;
            let len = (dur * f64::from(sr)) as usize;
            for i in 0..len.min(n.saturating_sub(s0)) {
                let t = i as f32 / sr as f32;
                let env =
                    (t / 0.005).min(1.0) * ((len - i) as f32 / (0.02 * sr as f32)).min(1.0) * 0.3;
                let w = 2.0 * std::f32::consts::PI * f * t;
                out[s0 + i] += env * (w.sin() + 0.5 * (2.0 * w).sin() + 0.25 * (3.0 * w).sin());
            }
        }
        // A little noise, like a real room.
        let mut seed = 12345u32;
        for x in &mut out {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            *x += ((seed >> 16) as f32 / 65536.0 - 0.5) * 0.002;
        }
        out
    }

    fn detect(samples: &[f32], sr: u32) -> Vec<NoteOnset> {
        let mut d = Detector::new(sr);
        // Feed in irregular chunks like an audio callback.
        samples.chunks(441).flat_map(|c| d.push(c)).collect()
    }

    #[test]
    fn detects_separate_notes_with_accurate_pitch_and_time() {
        let sr = 48_000;
        let notes = [
            (64.0, 0.20, 0.35),
            (69.0, 0.60, 0.35),
            (71.0, 1.00, 0.20),
            (72.0, 1.25, 0.5),
        ];
        let found = detect(&synth(&notes, sr, 2.0), sr);
        assert_eq!(found.len(), notes.len(), "{found:?}");
        for (f, n) in found.iter().zip(&notes) {
            assert!((f.midi - n.0).abs() < 0.3, "pitch {} vs {}", f.midi, n.0);
            assert!((f.time - n.1).abs() < 0.025, "time {} vs {}", f.time, n.1);
        }
    }

    #[test]
    fn repeated_notes_and_legato_changes() {
        let sr = 48_000;
        // Two repeated E4 (short gap), then a legato change to G4 inside one sound.
        let mut s = synth(&[(64.0, 0.1, 0.25), (64.0, 0.4, 0.25)], sr, 1.6);
        let legato = synth(&[(67.0, 0.0, 0.4)], sr, 0.4);
        let tail = synth(&[(64.0, 0.0, 0.4)], sr, 0.4);
        let at = (0.8 * f64::from(sr)) as usize;
        for (i, x) in tail.iter().enumerate() {
            s[at + i] += x;
        }
        // Crossfade into G4 at 1.2 s without a new attack (amplitude kept constant).
        let at2 = (1.2 * f64::from(sr)) as usize;
        for (i, x) in legato.iter().enumerate().take(s.len() - at2) {
            s[at2 + i] = *x;
        }
        let found = detect(&s, sr);
        let pitches: Vec<i32> = found.iter().map(|o| o.midi.round() as i32).collect();
        assert_eq!(pitches, vec![64, 64, 64, 67], "{found:?}");
    }

    #[test]
    fn silence_and_noise_produce_nothing() {
        let sr = 44_100;
        assert!(detect(&vec![0.0; sr as usize], sr).is_empty());
        let mut seed = 7u32;
        let noise: Vec<f32> = (0..sr)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                ((seed >> 16) as f32 / 65536.0 - 0.5) * 0.004
            })
            .collect();
        assert!(detect(&noise, sr).is_empty());
    }
}
