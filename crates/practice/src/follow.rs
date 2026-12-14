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
    /// MIDI input: every note of a chord is judged and the pitch must be exact.
    polyphonic: bool,
    /// "Wait for me": the accompaniment follows the musician, so playing ahead of it is
    /// not an error (an early right note counts as a hit).
    pub early_is_hit: bool,
    /// "Wait for me": only the next note (or chord) can be played, and a wrong note does
    /// not move on; the musician tries again until it is right.
    pub strict: bool,
    /// Wrong notes played in strict mode (each counts as an error in [`Self::stats`]).
    wrong_attempts: usize,
}

impl Follower {
    fn pitch_ok(&self, played: f32, expected: u8) -> bool {
        let d = played - f32::from(expected);
        if self.polyphonic {
            return d.abs() < 0.5;
        }
        // Pitch detectors sometimes jump an octave; accept octave equivalents.
        [0.0, 12.0, -12.0].iter().any(|o| (d - o).abs() < 0.5)
    }
}

impl Follower {
    /// `notes` may contain chords; only the highest note of each onset is kept (the
    /// detector is monophonic).
    pub fn new(mut notes: Vec<ExpectedNote>, ppq: u32) -> Self {
        notes.sort_by(|a, b| a.tick.cmp(&b.tick).then(b.pitch.cmp(&a.pitch)));
        notes.dedup_by(|b, a| a.tick == b.tick);
        Self::build(notes, ppq, false)
    }

    /// For exact note input (MIDI): chords keep all their notes, each judged on its own,
    /// and octave equivalents are not accepted.
    pub fn polyphonic(mut notes: Vec<ExpectedNote>, ppq: u32) -> Self {
        notes.sort_by(|a, b| a.tick.cmp(&b.tick).then(b.pitch.cmp(&a.pitch)));
        notes.dedup_by(|b, a| a.tick == b.tick && a.pitch == b.pitch);
        Self::build(notes, ppq, true)
    }

    fn build(notes: Vec<ExpectedNote>, ppq: u32, polyphonic: bool) -> Self {
        Self {
            verdicts: vec![None; notes.len()],
            notes,
            ppq: ppq.max(1),
            tolerance_beats: 0.25,
            window_beats: 0.75,
            anchors: Vec::new(),
            polyphonic,
            early_is_hit: false,
            strict: false,
            wrong_attempts: 0,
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

    /// Forgets every judgement: practice starts over.
    pub fn reset(&mut self) {
        self.verdicts.fill(None);
        self.anchors.clear();
        self.wrong_attempts = 0;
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
        /// Onsets (single notes or whole chords) a played note may jump ahead to.
        const LOOKAHEAD: usize = 4;
        let Some(start) = self.next_index() else {
            return Vec::new();
        };
        // Ignore stray sounds long before the next note is due. A MIDI key press is always
        // meant, however far ahead of the accompaniment.
        let window = f64::from(self.window_beats) * self.beat();
        if !self.polyphonic && (self.notes[start].tick as f64) - tick > window * 2.0 {
            return Vec::new();
        }
        if self.strict {
            let first = self.notes[start].tick;
            let right = (start..self.notes.len())
                .take_while(|&i| self.notes[i].tick == first)
                .any(|i| self.verdicts[i].is_none() && self.pitch_ok(midi, self.notes[i].pitch));
            if !right {
                // Shown as wrong, but the note stays the one to play.
                self.wrong_attempts += 1;
                return vec![Judgement {
                    index: start,
                    verdict: Verdict::WrongPitch,
                    played: Some(midi),
                    error_beats: 0.0,
                }];
            }
        }
        let mut onsets = 0;
        let mut end = start;
        while end < self.notes.len() {
            if end == start || self.notes[end].tick != self.notes[end - 1].tick {
                onsets += 1;
                if onsets > LOOKAHEAD {
                    break;
                }
            }
            end += 1;
        }
        let j = (start..end)
            .find(|&i| self.verdicts[i].is_none() && self.pitch_ok(midi, self.notes[i].pitch))
            .unwrap_or(start);

        let mut out = Vec::new();
        // Unjudged notes of earlier onsets were skipped (notes of the same chord wait).
        let matched_tick = self.notes[j].tick;
        for (i, v) in self.verdicts.iter_mut().enumerate() {
            if self.notes[i].tick >= matched_tick {
                break;
            }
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
        let verdict = if !self.pitch_ok(midi, self.notes[j].pitch) {
            Verdict::WrongPitch
        } else if err.abs() <= self.tolerance_beats || (err < 0.0 && self.early_is_hit) {
            Verdict::Hit
        } else if err < 0.0 {
            Verdict::Early
        } else {
            Verdict::Late
        };
        // One tempo anchor per onset (the first note of a chord).
        let new_onset = self.anchors.last().is_none_or(|a| a.1 != matched_tick);
        if verdict != Verdict::WrongPitch && new_onset {
            self.anchors.push((time_s, matched_tick));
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
            judged: self.wrong_attempts,
            wrong: self.wrong_attempts,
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
                // Strict: the music stops on the note itself, so the cursor never runs past
                // it and jumps back. Otherwise it allows half a beat for a late note.
                let grace = if f.strict { 0.0 } else { beat * 0.5 };
                if engine_tick >= next.tick as f64 + grace {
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
    fn polyphonic_judges_every_chord_note() {
        // C major chord, then E, then a G7 dyad.
        let n = |tick: u64, pitch: u8, id: &str| ExpectedNote {
            tick,
            pitch,
            id: id.into(),
        };
        let notes = vec![
            n(0, 60, "c"),
            n(0, 64, "e"),
            n(0, 67, "g"),
            n(120, 64, "e2"),
            n(240, 65, "f"),
            n(240, 71, "b"),
        ];
        let mut f = Follower::polyphonic(notes, PPQ);
        assert_eq!(f.notes().len(), 6);
        let v = |j: Vec<Judgement>| {
            j.iter()
                .map(|x| (f_id(x.index), x.verdict))
                .collect::<Vec<_>>()
        };
        fn f_id(i: usize) -> &'static str {
            ["g", "e", "c", "e2", "b", "f"][i]
        }
        // Chord notes in any order, a few ms apart.
        assert_eq!(v(f.on_onset(2.0, 64.0, 0.0)), vec![("e", Verdict::Hit)]);
        assert_eq!(v(f.on_onset(3.0, 60.0, 0.0)), vec![("c", Verdict::Hit)]);
        // No octave tolerance with exact input: G an octave down is wrong.
        assert_eq!(
            v(f.on_onset(4.0, 55.0, 0.0)),
            vec![("g", Verdict::WrongPitch)]
        );
        // Skipping the E and playing the dyad marks E as missed; the F still waits.
        assert_eq!(
            v(f.on_onset(241.0, 71.0, 1.0)),
            vec![("e2", Verdict::Missed), ("b", Verdict::Hit)]
        );
        assert_eq!(f.next_expected().unwrap().pitch, 65);
        assert_eq!(v(f.on_onset(243.0, 65.0, 1.0)), vec![("f", Verdict::Hit)]);
        let s = f.stats();
        assert_eq!((s.hits, s.wrong, s.missed), (4, 1, 1));
        // One anchor per onset, not per chord note.
        assert_eq!(f.anchors.len(), 2);
    }

    #[test]
    fn midi_notes_far_ahead_count_when_waiting_for_the_musician() {
        let mut f = Follower::polyphonic(melody(&[60, 62, 64, 65]), PPQ);
        f.early_is_hit = true;
        // The accompaniment is still at the start; the musician already plays the 3rd note.
        f.on_onset(0.0, 60.0, 0.0);
        f.on_onset(0.0, 62.0, 0.1);
        let j = f.on_onset(0.0, 64.0, 0.2);
        assert_eq!(j[0].verdict, Verdict::Hit);
        assert_eq!(f.next_expected().unwrap().pitch, 65);
    }

    #[test]
    fn strict_mode_moves_on_only_after_the_right_note() {
        let mut f = Follower::polyphonic(melody(&[60, 62, 64]), PPQ);
        f.strict = true;
        f.early_is_hit = true;
        let v = |j: Vec<Judgement>| j.iter().map(|x| (x.index, x.verdict)).collect::<Vec<_>>();
        assert_eq!(v(f.on_onset(0.0, 60.0, 0.0)), vec![(0, Verdict::Hit)]);
        // A wrong note, then the note after next: neither moves on.
        assert_eq!(
            v(f.on_onset(0.0, 61.0, 0.1)),
            vec![(1, Verdict::WrongPitch)]
        );
        assert_eq!(
            v(f.on_onset(0.0, 64.0, 0.2)),
            vec![(1, Verdict::WrongPitch)]
        );
        assert_eq!(f.next_expected().unwrap().pitch, 62);
        assert_eq!(v(f.on_onset(0.0, 62.0, 0.3)), vec![(1, Verdict::Hit)]);
        let s = f.stats();
        assert_eq!((s.hits, s.wrong, s.judged), (2, 2, 4));
        f.reset();
        assert_eq!(f.next_index(), Some(0));
        assert_eq!(f.stats().judged, 0);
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
    fn strict_wait_stops_on_the_note() {
        let mut f = Follower::polyphonic(melody(&[60, 62]), PPQ);
        f.strict = true;
        let mut c = Conductor::new(false, true, 1.0);
        f.on_onset(0.0, 60.0, 0.0);
        assert_eq!(c.update(&f, 119.0, 0.5, 240.0), Action::Speed(1.0));
        assert_eq!(c.update(&f, 120.0, 0.5, 240.0), Action::Wait(120));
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
