//! The music as the harmonizer sees it: weighted notes on a bar grid, summarized per time
//! span as 12-bin pitch-class profiles.

use serde::{Deserialize, Serialize};

/// A sounding note. `weight` is 1 for the melody (top voice) and less for inner voices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    pub start: u64,
    pub end: u64,
    pub pitch: u8,
    pub weight: f32,
}

/// A measure of the playback timeline (repeats expanded).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub start: u64,
    pub end: u64,
    pub numerator: u8,
    pub denominator: u8,
}

impl Bar {
    fn compound(&self) -> bool {
        self.denominator == 8 && self.numerator % 3 == 0 && self.numerator > 3
    }

    /// Ticks of one beat (a dotted quarter in 6/8, 9/8, 12/8).
    pub fn beat(&self, ppq: u32) -> u64 {
        let unit = (u64::from(ppq) * 4 / u64::from(self.denominator.max(1))).max(1);
        if self.compound() {
            unit * 3
        } else {
            unit
        }
    }

    /// Whole beats in the bar (a pickup bar has fewer than the meter says).
    pub fn beats(&self, ppq: u32) -> u64 {
        ((self.end - self.start) / self.beat(ppq)).max(1)
    }

    fn subdivision(&self, ppq: u32) -> u64 {
        let b = self.beat(ppq);
        (if self.compound() { b / 3 } else { b / 2 }).max(1)
    }
}

/// How many chords a bar may get.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Bar,
    Half,
    Beat,
}

/// Pitch-class weights over a time span.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Profile {
    /// Duration × metric weight per pitch class.
    pub w: [f32; 12],
    /// The part of `w` attacked on strong beats (dissonance there is worse).
    pub strong: [f32; 12],
    pub total: f32,
}

/// A slot that gets one chord.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    pub bar: usize,
    pub bar_start: bool,
    pub profile: Profile,
    /// 0..1: how much this slot ends a phrase (cadences are rewarded there).
    pub cadence: f32,
}

/// Notes (sorted by start) on a bar grid.
#[derive(Debug, Clone)]
pub struct Texture {
    notes: Vec<Note>,
    max_len: u64,
    pub ppq: u32,
    pub bars: Vec<Bar>,
}

/// Weight of voices under the melody: they still shape the harmony (an existing left hand
/// should not clash with the generated chords) but never outvote the tune.
pub const INNER_WEIGHT: f32 = 0.35;

impl Texture {
    /// Builds the texture from raw `(start, end, pitch)` notes. The top sounding voice at
    /// each attack is the melody.
    pub fn new(raw: &[(u64, u64, u8)], bars: Vec<Bar>, ppq: u32) -> Texture {
        let mut sorted: Vec<(u64, u64, u8)> = raw.iter().copied().filter(|n| n.1 > n.0).collect();
        // Same start: highest first, so it is "active" when the lower ones are checked.
        sorted.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.2.cmp(&a.2)));
        let mut active: Vec<(u64, u8)> = Vec::new();
        let mut notes = Vec::with_capacity(sorted.len());
        let mut max_len = 0;
        for &(start, end, pitch) in &sorted {
            active.retain(|a| a.0 > start);
            let covered = active.iter().any(|a| a.1 > pitch);
            active.push((end, pitch));
            max_len = max_len.max(end - start);
            notes.push(Note {
                start,
                end,
                pitch,
                weight: if covered { INNER_WEIGHT } else { 1.0 },
            });
        }
        Texture {
            notes,
            max_len,
            ppq: ppq.max(1),
            bars,
        }
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn end(&self) -> u64 {
        self.bars
            .last()
            .map(|b| b.end)
            .or_else(|| self.notes.iter().map(|n| n.end).max())
            .unwrap_or(0)
    }

    /// Index of the bar containing `tick` (clamped).
    pub fn bar_at(&self, tick: u64) -> usize {
        self.bars
            .partition_point(|b| b.start <= tick)
            .saturating_sub(1)
            .min(self.bars.len().saturating_sub(1))
    }

    /// Beat length at `tick`.
    pub fn beat_at(&self, tick: u64) -> u64 {
        self.bars
            .get(self.bar_at(tick))
            .map_or(u64::from(self.ppq), |b| b.beat(self.ppq))
    }

    /// Metric weight of an attack at `tick`: 1 on the downbeat … 0.25 off the grid.
    pub fn metric_weight(&self, tick: u64) -> f32 {
        let Some(bar) = self.bars.get(self.bar_at(tick)) else {
            return 0.5;
        };
        let pos = tick.saturating_sub(bar.start);
        let beat = bar.beat(self.ppq);
        if pos == 0 {
            1.0
        } else if pos % beat == 0 {
            let beats = bar.beats(self.ppq);
            if beats % 2 == 0 && pos == beat * beats / 2 {
                0.8
            } else {
                0.65
            }
        } else if pos % bar.subdivision(self.ppq) == 0 {
            0.4
        } else {
            0.25
        }
    }

    /// Pitch-class profile of `[start, end)`.
    pub fn profile(&self, start: u64, end: u64) -> Profile {
        let mut p = Profile::default();
        if end <= start {
            return p;
        }
        let len = (end - start) as f32;
        let from = self
            .notes
            .partition_point(|n| n.start + self.max_len <= start);
        for n in &self.notes[from..] {
            if n.start >= end {
                break;
            }
            if n.end <= start {
                continue;
            }
            let overlap = (n.end.min(end) - n.start.max(start)) as f32 / len;
            let pc = usize::from(n.pitch % 12);
            let w = if n.start >= start {
                let m = self.metric_weight(n.start);
                if m >= 0.65 {
                    p.strong[pc] += n.weight * overlap * m;
                }
                n.weight * overlap * (0.5 + m)
            } else {
                n.weight * overlap * 0.35
            };
            p.w[pc] += w;
            p.total += w;
        }
        p
    }

    /// The chord slots of the whole piece.
    pub fn segments(&self, density: Density) -> Vec<Segment> {
        let ppq = self.ppq;
        // Phrases are counted from the first full bar (a pickup bar is bar "0").
        let pickup = match (self.bars.first(), self.bars.get(1)) {
            (Some(a), Some(b)) => a.end - a.start < b.end - b.start,
            _ => false,
        };
        let mut out = Vec::new();
        for (bi, bar) in self.bars.iter().enumerate() {
            let beat = bar.beat(ppq);
            let beats = bar.beats(ppq);
            let full = bar.end - bar.start
                >= beat * u64::from(bar.numerator.max(1)) / if bar.compound() { 3 } else { 1 };
            let cuts: Vec<u64> = match density {
                _ if !full || beats == 1 => vec![0],
                Density::Bar => vec![0],
                Density::Half => {
                    let half = if beats == 3 { 2 } else { beats.div_ceil(2) };
                    vec![0, half * beat]
                }
                Density::Beat => (0..beats).map(|b| b * beat).collect(),
            };
            for (k, &c) in cuts.iter().enumerate() {
                let start = bar.start + c;
                let end = cuts.get(k + 1).map_or(bar.end, |n| bar.start + n);
                if end <= start {
                    continue;
                }
                let last_of_bar = k + 1 == cuts.len();
                let cadence = if last_of_bar {
                    self.cadence(bi, pickup)
                } else {
                    0.0
                };
                out.push(Segment {
                    start,
                    end,
                    bar: bi,
                    bar_start: k == 0,
                    profile: self.profile(start, end),
                    cadence,
                });
            }
        }
        out
    }

    /// Phrase-end strength of bar `bi`.
    fn cadence(&self, bi: usize, pickup: bool) -> f32 {
        let n = self.bars.len();
        if bi + 1 == n {
            return 1.0;
        }
        let bar = self.bars[bi];
        let ordinal = if pickup { bi } else { bi + 1 };
        let mut c: f32 = 0.0;
        if ordinal > 0 && ordinal % 8 == 0 {
            c += 0.6;
        } else if ordinal > 0 && ordinal % 4 == 0 {
            c += 0.4;
        }
        // A long melody note held to the bar line, or a rest at the end, closes a phrase.
        let beat = bar.beat(self.ppq);
        let mid = bar.start + (bar.end - bar.start) / 2;
        let tail = bar.end.saturating_sub(beat);
        let mut sounding_at_tail = false;
        let mut held = false;
        let from = self
            .notes
            .partition_point(|x| x.start + self.max_len <= bar.start);
        for x in self.notes[from..].iter().filter(|n| n.weight >= 1.0) {
            if x.start >= bar.end {
                break;
            }
            if x.end > tail && x.start < bar.end {
                sounding_at_tail = true;
                if x.start <= mid && x.start >= bar.start && x.end >= bar.end - beat / 2 {
                    held = true;
                }
            }
        }
        if held {
            c += 0.4;
        } else if !sounding_at_tail {
            c += 0.3;
        }
        c.min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(n: usize, len: u64) -> Vec<Bar> {
        (0..n as u64)
            .map(|i| Bar {
                start: i * len,
                end: (i + 1) * len,
                numerator: 4,
                denominator: 4,
            })
            .collect()
    }

    #[test]
    fn top_voice_is_the_melody() {
        let t = Texture::new(
            &[(0, 480, 72), (0, 480, 60), (480, 960, 64)],
            bars(1, 1920),
            480,
        );
        let w: Vec<(u8, f32)> = t.notes().iter().map(|n| (n.pitch, n.weight)).collect();
        assert_eq!(w, vec![(72, 1.0), (60, INNER_WEIGHT), (64, 1.0)]);
    }

    #[test]
    fn downbeats_weigh_more() {
        let t = Texture::new(&[], bars(1, 1920), 480);
        assert_eq!(t.metric_weight(0), 1.0);
        assert_eq!(t.metric_weight(960), 0.8);
        assert_eq!(t.metric_weight(480), 0.65);
        assert_eq!(t.metric_weight(240), 0.4);
    }

    #[test]
    fn segments_follow_density() {
        let t = Texture::new(&[(0, 1920, 60)], bars(2, 1920), 480);
        assert_eq!(t.segments(Density::Bar).len(), 2);
        assert_eq!(t.segments(Density::Half).len(), 4);
        assert_eq!(t.segments(Density::Beat).len(), 8);
        let three = Texture::new(
            &[],
            vec![Bar {
                start: 0,
                end: 1440,
                numerator: 3,
                denominator: 4,
            }],
            480,
        );
        let s = three.segments(Density::Half);
        assert_eq!((s[0].end - s[0].start, s[1].end - s[1].start), (960, 480));
    }
}
