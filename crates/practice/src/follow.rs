//! Score following for practice: matches detected notes to the part the musician plays,
//! judges each one and steers the accompaniment's tempo.
//!
//! Positions are engine ticks (MIDI ticks of the score). The caller converts a detected
//! onset time into a tick using the engine position at that moment.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedNote {
    pub tick: u64,
    pub pitch: u8,
    /// Element id in the engraving (for coloring).
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Right pitch, in time.
    Hit,
    /// Right pitch, too early.
    Early,
    /// Right pitch, too late.
    Late,
    /// Wrong pitch where a note was expected.
    WrongPitch,
    /// Never played.
    Missed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Judgement {
    pub index: usize,
    pub verdict: Verdict,
    /// Detected MIDI pitch (none for missed notes).
    pub played: Option<f32>,
    /// Timing error in beats (positive = late).
    pub error_beats: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub total: usize,
    pub judged: usize,
    pub hits: usize,
    pub early: usize,
    pub late: usize,
    pub wrong: usize,
    pub missed: usize,
    /// Right pitch (in time or not) over judged notes, 0..1.
    pub accuracy: f32,
    /// In-time hits over judged notes, 0..1.
    pub timing: f32,
}

pub struct Follower {
    notes: Vec<ExpectedNote>,
    verdicts: Vec<Option<Verdict>>,
    ppq: u32,
    /// |error| ≤ this many beats counts as in time.
    pub tolerance_beats: f32,
    /// A detected note may match expected notes within this many beats.
    pub window_beats: f32,
    /// (time in seconds, expected tick) of recent right-pitch matches, for tempo.
    anchors: Vec<(f64, u64)>,
}

fn pitch_ok(played: f32, expected: u8) -> bool {
    let d = played - f32::from(expected);
    // Pitch detectors sometimes jump an octave; accept octave equivalents.
    [0.0, 12.0, -12.0].iter().any(|o| (d - o).abs() < 0.5)
}

impl Follower {
    /// `notes` may contain chords; only the highest note of each onset is kept (the
    /// detector is monophonic).
    pub fn new(mut notes: Vec<ExpectedNote>, ppq: u32) -> Self {
        notes.sort_by(|a, b| a.tick.cmp(&b.tick).then(b.pitch.cmp(&a.pitch)));
        notes.dedup_by(|b, a| a.tick == b.tick);
        Self {
            verdicts: vec![None; notes.len()],
            notes,
            ppq: ppq.max(1),
            tolerance_beats: 0.25,
            window_beats: 0.75,
            anchors: Vec::new(),
        }
    }

    pub fn notes(&self) -> &[ExpectedNote] {
        &self.notes
    }

    /// Verdict of each note of [`Self::notes`] (`None` while not judged).
    pub fn verdicts(&self) -> &[Option<Verdict>] {
        &self.verdicts
    }

    fn beat(&self) -> f64 {
        f64::from(self.ppq)
    }

    /// First note not yet judged.
    pub fn next_index(&self) -> Option<usize> {
        self.verdicts.iter().position(Option::is_none)
    }

    pub fn next_expected(&self) -> Option<&ExpectedNote> {
        self.next_index().map(|i| &self.notes[i])
    }

    pub fn finished(&self) -> bool {
        self.next_index().is_none()
    }

    /// Restarts judging from `tick` (after a seek/loop): later notes become unjudged.
    pub fn rewind(&mut self, tick: u64) {
        for (i, n) in self.notes.iter().enumerate() {
            if n.tick + 1 >= tick {
                self.verdicts[i] = None;
            }
        }
        self.anchors.clear();
    }

    /// Judges a detected note played at engine position `tick` (real time `time_s`).
    ///
    /// Musicians play in order, so the note is matched against the next few expected notes
    /// (first one with the right pitch); timing is measured against the accompaniment.
    pub fn on_onset(&mut self, tick: f64, midi: f32, time_s: f64) -> Vec<Judgement> {
        const LOOKAHEAD: usize = 4;
        let Some(start) = self.next_index() else {
            return Vec::new();
        };
        // Ignore stray sounds long before the next note is due.
        let window = f64::from(self.window_beats) * self.beat();
        if (self.notes[start].tick as f64) - tick > window * 2.0 {
            return Vec::new();
        }
        let end = (start + LOOKAHEAD).min(self.notes.len());
        let j = (start..end)
            .find(|&i| self.verdicts[i].is_none() && pitch_ok(midi, self.notes[i].pitch))
            .unwrap_or(start);

        let mut out = Vec::new();
        // Unjudged notes before the matched one were skipped.
        for (i, v) in self.verdicts.iter_mut().enumerate().take(j) {
            if v.is_none() {
                *v = Some(Verdict::Missed);
                out.push(Judgement {
                    index: i,
                    verdict: Verdict::Missed,
                    played: None,
                    error_beats: 0.0,
                });
            }
        }
        let err = ((tick - self.notes[j].tick as f64) / self.beat()) as f32;
        let verdict = if !pitch_ok(midi, self.notes[j].pitch) {
            Verdict::WrongPitch
        } else if err.abs() <= self.tolerance_beats {
            Verdict::Hit
        } else if err < 0.0 {
            Verdict::Early
        } else {
            Verdict::Late
        };
        if verdict != Verdict::WrongPitch {
            self.anchors.push((time_s, self.notes[j].tick));
            if self.anchors.len() > 8 {
                self.anchors.remove(0);
            }
        }
        self.verdicts[j] = Some(verdict);
        out.push(Judgement {
            index: j,
            verdict,
            played: Some(midi),
            error_beats: err,
        });
        out
    }

    /// Marks as missed every note the engine has passed by more than the match window.
    pub fn expire(&mut self, engine_tick: f64) -> Vec<Judgement> {
        let window = f64::from(self.window_beats) * self.beat();
        let mut out = Vec::new();
        for i in 0..self.notes.len() {
            if self.verdicts[i].is_none() && (self.notes[i].tick as f64) + window < engine_tick {
                self.verdicts[i] = Some(Verdict::Missed);
                out.push(Judgement {
                    index: i,
                    verdict: Verdict::Missed,
                    played: None,
                    error_beats: 0.0,
                });
            }
        }
        out
    }

    /// The musician's tempo in ticks per second (least squares over recent matches).
    pub fn ticks_per_second(&self) -> Option<f64> {
        let a = &self.anchors;
        if a.len() < 3 {
            return None;
        }
        let n = a.len() as f64;
        let mt = a.iter().map(|x| x.0).sum::<f64>() / n;
        let mk = a.iter().map(|x| x.1 as f64).sum::<f64>() / n;
        let cov = a
            .iter()
            .map(|x| (x.0 - mt) * (x.1 as f64 - mk))
            .sum::<f64>();
        let var = a.iter().map(|x| (x.0 - mt).powi(2)).sum::<f64>();
        (var > 1e-6 && cov > 0.0).then(|| cov / var)
    }

    /// Where the musician is now (ticks), extrapolated from the last match.
    pub fn musician_tick(&self, now_s: f64) -> Option<f64> {
        let (t, k) = *self.anchors.last()?;
        let tps = self.ticks_per_second()?;
        Some(k as f64 + (now_s - t) * tps)
    }

    pub fn stats(&self) -> Stats {
        let mut s = Stats {
            total: self.notes.len(),
            ..Stats::default()
        };
        for v in self.verdicts.iter().flatten() {
            s.judged += 1;
            match v {
                Verdict::Hit => s.hits += 1,
                Verdict::Early => s.early += 1,
                Verdict::Late => s.late += 1,
                Verdict::WrongPitch => s.wrong += 1,
                Verdict::Missed => s.missed += 1,
            }
        }
        if s.judged > 0 {
            s.accuracy = (s.hits + s.early + s.late) as f32 / s.judged as f32;
            s.timing = s.hits as f32 / s.judged as f32;
        }
        s
    }
}

/// What the accompaniment should do, computed ~100×/s while practicing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Keep playing at this speed (1.0 = written tempo).
    Speed(f64),
    /// Stop at this tick and wait for the musician's next note.
    Wait(u64),
}

/// Tempo/phase controller ("follow me" and "wait for me").
pub struct Conductor {
    pub follow_tempo: bool,
    pub wait_for_me: bool,
    speed: f64,
    pub min_speed: f64,
    pub max_speed: f64,
}

impl Conductor {
    pub fn new(follow_tempo: bool, wait_for_me: bool, initial_speed: f64) -> Self {
        Self {
            follow_tempo,
            wait_for_me,
            speed: initial_speed,
            min_speed: 0.4,
            max_speed: 1.6,
        }
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// `written_tps`: ticks per second at speed 1.0 at the current position.
    pub fn update(
        &mut self,
        f: &Follower,
        engine_tick: f64,
        now_s: f64,
        written_tps: f64,
    ) -> Action {
        let beat = f64::from(f.ppq);
        if self.wait_for_me {
            if let Some(next) = f.next_expected() {
                // The accompaniment got half a beat past a note nobody played yet.
                if engine_tick > next.tick as f64 + beat * 0.5 {
                    return Action::Wait(next.tick);
                }
            }
        }
        if self.follow_tempo {
            if let (Some(tps), Some(pos)) = (f.ticks_per_second(), f.musician_tick(now_s)) {
                let tempo = (tps / written_tps.max(1e-6)).clamp(self.min_speed, self.max_speed);
                // Phase correction: catch up (or hold back) within about two beats.
                let lag_beats = (pos - engine_tick) / beat;
                let target = (tempo * (1.0 + 0.15 * lag_beats.clamp(-2.0, 2.0)))
                    .clamp(self.min_speed, self.max_speed);
                // Smooth to avoid audible wobble.
                self.speed += (target - self.speed) * 0.08;
            }
        }
        Action::Speed(self.speed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PPQ: u32 = 120;

    fn melody(pitches: &[u8]) -> Vec<ExpectedNote> {
        pitches
            .iter()
            .enumerate()
            .map(|(i, p)| ExpectedNote {
                tick: i as u64 * u64::from(PPQ),
                pitch: *p,
                id: format!("n{i}"),
            })
            .collect()
    }

    #[test]
    fn judges_hits_errors_and_timing() {
        let mut f = Follower::new(melody(&[64, 65, 67, 69, 71]), PPQ);
        let v = |j: Vec<Judgement>| j.iter().map(|x| (x.index, x.verdict)).collect::<Vec<_>>();
        assert_eq!(v(f.on_onset(5.0, 64.1, 0.0)), vec![(0, Verdict::Hit)]);
        assert_eq!(
            v(f.on_onset(120.0, 66.0, 0.5)),
            vec![(1, Verdict::WrongPitch)]
        );
        assert_eq!(
            v(f.on_onset(240.0 + 60.0, 67.0, 1.1)),
            vec![(2, Verdict::Late)]
        );
        // Skipping note 3 and playing note 4 marks 3 as missed.
        assert_eq!(
            v(f.on_onset(480.0 - 50.0, 71.0, 2.0)),
            vec![(3, Verdict::Missed), (4, Verdict::Early)]
        );
        let s = f.stats();
        assert_eq!(
            (s.hits, s.wrong, s.late, s.early, s.missed),
            (1, 1, 1, 1, 1)
        );
        assert!((s.accuracy - 0.6).abs() < 1e-6);
        assert!(f.finished());
    }

    #[test]
    fn octave_errors_count_and_chords_reduce_to_top_note() {
        let mut notes = melody(&[60, 62]);
        notes.push(ExpectedNote {
            tick: 0,
            pitch: 67,
            id: "c".into(),
        });
        let mut f = Follower::new(notes, PPQ);
        assert_eq!(f.notes().len(), 2);
        assert_eq!(f.notes()[0].pitch, 67);
        assert_eq!(f.on_onset(0.0, 55.0, 0.0)[0].verdict, Verdict::Hit); // octave below
    }

    #[test]
    fn expires_passed_notes() {
        let mut f = Follower::new(melody(&[60, 62, 64]), PPQ);
        let j = f.expire(120.0 * 1.5);
        assert_eq!(j.iter().map(|x| x.index).collect::<Vec<_>>(), vec![0]);
        assert_eq!(f.next_expected().unwrap().pitch, 62);
    }

    #[test]
    fn estimates_tempo_and_follows_it() {
        // Written: 120 bpm → 240 ticks/s at ppq 120. Musician plays at 90 bpm (0.75×).
        let mut f = Follower::new(melody(&[60; 16]), PPQ);
        let mut c = Conductor::new(true, false, 1.0);
        let written_tps = 240.0;
        let mut engine = 0.0;
        let mut t = 0.0;
        let dt = 0.01;
        let mut next_note = 0;
        while t < 8.0 {
            // The musician's notes every 1/1.5 s (90 bpm).
            if next_note < 16 && t >= next_note as f64 / 1.5 {
                f.on_onset(engine, 60.0, t);
                next_note += 1;
            }
            if let Action::Speed(s) = c.update(&f, engine, t, written_tps) {
                engine += written_tps * s * dt;
            }
            t += dt;
        }
        let tempo = f.ticks_per_second().unwrap() / written_tps;
        assert!((tempo - 0.75).abs() < 0.02, "estimated {tempo}");
        assert!((c.speed() - 0.75).abs() < 0.1, "speed {}", c.speed());
    }

    #[test]
    fn waits_for_the_musician() {
        let mut f = Follower::new(melody(&[60, 62]), PPQ);
        let mut c = Conductor::new(false, true, 1.0);
        f.on_onset(0.0, 60.0, 0.0);
        assert_eq!(c.update(&f, 150.0, 0.6, 240.0), Action::Speed(1.0));
        assert_eq!(c.update(&f, 200.0, 0.8, 240.0), Action::Wait(120));
    }
}
