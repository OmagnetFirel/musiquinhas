//! Piano: the right hand plays the chord in close position (every inversion), the left
//! hand the bass (alone, with the fifth, or doubled at the octave). Fingerings follow the
//! usual teaching rules; see docs/adr/0024.

use musiquinhas_core::chord::Chord;
use serde::{Deserialize, Serialize};

use super::{role_and_name, Diagram, Hand, Instrument, KeyNote};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeftHand {
    /// The bass note alone.
    #[default]
    Bass,
    /// Bass and fifth (5-1).
    BassFifth,
    /// Bass doubled at the octave (5-1).
    Octave,
}

pub struct Piano {
    pub left: LeftHand,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoShape {
    pub left: Vec<u8>,
    pub right: Vec<u8>,
}

/// Lowest note of the right hand: F3..G4 (C4 = 60 = middle C).
const RH_LOW: u8 = 53;
const RH_HIGH: u8 = 67;
/// Bass note range: E2..E3 (C2..B2 when doubled at the octave).
const BASS_LOW: u8 = 40;
const BASS_HIGH: u8 = 52;

fn black(m: u8) -> bool {
    matches!(m % 12, 1 | 3 | 6 | 8 | 10)
}

/// Right-hand fingers for ascending notes.
pub fn right_fingers(n: &[u8]) -> Vec<u8> {
    match n.len() {
        0 => vec![],
        1 => vec![1],
        2 => {
            let span = n[1] - n[0];
            vec![
                1,
                if span >= 5 {
                    5
                } else if span >= 3 {
                    3
                } else {
                    2
                },
            ]
        }
        3 => {
            // Root position and 2nd inversion 1-3-5; 1st inversion (4th on top) 1-2-5.
            if n[2] - n[1] >= 5 {
                vec![1, 2, 5]
            } else {
                vec![1, 3, 5]
            }
        }
        _ => {
            let (g2, g3) = (n[2] - n[1], n[3] - n[2]);
            let mut f = if g2 > g3 {
                vec![1, 2, 4, 5]
            } else {
                vec![1, 2, 3, 5]
            };
            f.truncate(n.len());
            f
        }
    }
}

/// Left-hand fingers for ascending notes (little finger on the bass).
pub fn left_fingers(n: &[u8]) -> Vec<u8> {
    match n.len() {
        0 => vec![],
        1 => vec![5],
        2 => vec![5, 1],
        _ => {
            if n[2] - n[1] >= 5 {
                vec![5, 2, 1]
            } else {
                vec![5, 3, 1]
            }
        }
    }
}

/// Pitch classes the right hand plays (at most 4): drop the fifth, then the root (the
/// left hand has it) when the chord is bigger.
fn right_pcs(chord: &Chord) -> Vec<u8> {
    let mut ints = chord.intervals();
    if ints.len() > 4 {
        ints.retain(|i| *i != 7);
    }
    if ints.len() > 4 {
        ints.retain(|i| *i != 0);
    }
    ints.truncate(4);
    let mut pcs: Vec<u8> = Vec::new();
    for i in ints {
        let pc = (chord.root + i) % 12;
        if !pcs.contains(&pc) {
            pcs.push(pc);
        }
    }
    pcs
}

fn fifth_interval(chord: &Chord) -> u8 {
    chord
        .intervals()
        .into_iter()
        .find(|i| matches!(i, 6..=8))
        .unwrap_or(7)
}

impl Instrument for Piano {
    type Shape = PianoShape;

    fn candidates(&self, chord: &Chord) -> Vec<PianoShape> {
        let pcs = right_pcs(chord);
        if pcs.is_empty() {
            return Vec::new();
        }
        let mut sorted = pcs.clone();
        sorted.sort_unstable();
        // Close-position voicings: start on each chord tone, stack the next ones above.
        let mut rights: Vec<Vec<u8>> = Vec::new();
        for r in 0..sorted.len() {
            for low in RH_LOW..=RH_HIGH {
                if low % 12 != sorted[r] {
                    continue;
                }
                let mut notes = vec![low];
                for k in 1..sorted.len() {
                    let pc = sorted[(r + k) % sorted.len()];
                    let prev = *notes.last().unwrap_or(&low);
                    let up = (pc + 12 - prev % 12) % 12;
                    notes.push(prev + if up == 0 { 12 } else { up });
                }
                if notes.last().is_some_and(|t| t - low <= 12) {
                    rights.push(notes);
                }
            }
        }
        let bass_pc = chord.bass.as_ref().map_or(chord.root, |b| b.0);
        let (lo, hi) = match self.left {
            LeftHand::Octave => (BASS_LOW - 4, BASS_HIGH - 5),
            _ => (BASS_LOW, BASS_HIGH),
        };
        let fifth = fifth_interval(chord);
        let lefts: Vec<Vec<u8>> = (lo..=hi)
            .filter(|m| m % 12 == bass_pc)
            .map(|b| match self.left {
                LeftHand::Bass => vec![b],
                LeftHand::BassFifth => vec![b, b + fifth],
                LeftHand::Octave => vec![b, b + 12],
            })
            .collect();
        let mut out = Vec::new();
        for l in &lefts {
            for r in &rights {
                if l.last() < r.first() {
                    out.push(PianoShape {
                        left: l.clone(),
                        right: r.clone(),
                    });
                }
            }
        }
        out
    }

    fn cost(&self, s: &PianoShape) -> f32 {
        let mut c = 0.0;
        let rf = right_fingers(&s.right);
        for (n, f) in s.right.iter().zip(&rf) {
            if black(*n) && *f == 1 {
                c += 0.5;
            }
            if black(*n) && *f == 5 {
                c += 0.15;
            }
        }
        let span = s
            .right
            .last()
            .zip(s.right.first())
            .map_or(0, |(a, b)| a - b);
        c += f32::from(span) * 0.03;
        let mean = s.right.iter().map(|n| f32::from(*n)).sum::<f32>() / s.right.len().max(1) as f32;
        c += (mean - 64.0).abs() * 0.03;
        if let Some(b) = s.left.first() {
            c += (f32::from(*b) - 46.0).abs() * 0.02;
            if s.left.len() > 1 && black(*b) {
                c += 0.1;
            }
        }
        c
    }

    fn movement(&self, a: &PianoShape, b: &PianoShape) -> f32 {
        let rh = if a.right.len() == b.right.len() {
            a.right
                .iter()
                .zip(&b.right)
                .map(|(x, y)| f32::from(x.abs_diff(*y)))
                .sum::<f32>()
        } else {
            let mean =
                |v: &[u8]| v.iter().map(|n| f32::from(*n)).sum::<f32>() / v.len().max(1) as f32;
            (mean(&a.right) - mean(&b.right)).abs() * b.right.len() as f32 + 2.0
        };
        let lh = match (a.left.first(), b.left.first()) {
            (Some(x), Some(y)) => f32::from(x.abs_diff(*y)),
            _ => 0.0,
        };
        rh * 0.08 + lh * 0.05
    }

    fn diagram(&self, chord: &Chord, s: &PianoShape) -> Diagram {
        let mut notes = Vec::with_capacity(s.left.len() + s.right.len());
        for (hand, keys, fingers) in [
            (Hand::Left, &s.left, left_fingers(&s.left)),
            (Hand::Right, &s.right, right_fingers(&s.right)),
        ] {
            for (m, f) in keys.iter().zip(fingers) {
                let (role, name) = role_and_name(chord, m % 12);
                notes.push(KeyNote {
                    midi: *m,
                    hand,
                    finger: f,
                    role,
                    name,
                });
            }
        }
        notes.sort_by_key(|n| n.midi);
        Diagram::Keyboard { notes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::plan;
    use musiquinhas_core::chord::parse;

    fn keys(d: &Diagram) -> Vec<(u8, Hand, u8)> {
        let Diagram::Keyboard { notes } = d;
        notes.iter().map(|n| (n.midi, n.hand, n.finger)).collect()
    }

    #[test]
    fn fingers_follow_the_textbook() {
        assert_eq!(right_fingers(&[60, 64, 67]), vec![1, 3, 5]); // C E G
        assert_eq!(right_fingers(&[64, 67, 72]), vec![1, 2, 5]); // E G C
        assert_eq!(right_fingers(&[67, 72, 76]), vec![1, 3, 5]); // G C E
        assert_eq!(right_fingers(&[60, 64, 67, 71]), vec![1, 2, 3, 5]);
        assert_eq!(left_fingers(&[48, 55]), vec![5, 1]);
    }

    #[test]
    fn voice_leading_keeps_the_hand_still() {
        let chords: Vec<Chord> = ["C", "F", "G", "C"]
            .iter()
            .map(|s| parse(s).unwrap())
            .collect();
        let plan = plan(
            &Piano {
                left: LeftHand::Bass,
            },
            &chords,
        );
        let rh: Vec<Vec<u8>> = plan
            .iter()
            .map(|d| {
                keys(d.as_ref().unwrap())
                    .into_iter()
                    .filter(|k| k.1 == Hand::Right)
                    .map(|k| k.0)
                    .collect()
            })
            .collect();
        // The textbook I–IV–V–I: C-E-G, C-F-A, B-D-G, C-E-G (common tones kept).
        assert_eq!(
            rh,
            vec![
                vec![60, 64, 67],
                vec![60, 65, 69],
                vec![59, 62, 67],
                vec![60, 64, 67]
            ]
        );
        for w in rh.windows(2) {
            let moved: u32 = w[0]
                .iter()
                .zip(&w[1])
                .map(|(a, b)| u32::from(a.abs_diff(*b)))
                .sum();
            assert!(moved <= 6, "{rh:?}");
        }
        // The left hand plays each root once, little finger.
        let lh: Vec<(u8, u8)> = plan
            .iter()
            .map(|d| {
                let k = keys(d.as_ref().unwrap());
                let l: Vec<_> = k.into_iter().filter(|k| k.1 == Hand::Left).collect();
                assert_eq!(l.len(), 1);
                (l[0].0 % 12, l[0].2)
            })
            .collect();
        assert_eq!(lh, vec![(0, 5), (5, 5), (7, 5), (0, 5)]);
    }

    #[test]
    fn slash_bass_and_tensions() {
        let d = plan(
            &Piano {
                left: LeftHand::BassFifth,
            },
            &[parse("G7(9)/B").unwrap()],
        );
        let Some(Diagram::Keyboard { notes }) = &d[0] else {
            panic!()
        };
        let left: Vec<&KeyNote> = notes.iter().filter(|n| n.hand == Hand::Left).collect();
        assert_eq!(left[0].midi % 12, 11);
        assert_eq!(left[0].name, "B");
        let right: Vec<&KeyNote> = notes.iter().filter(|n| n.hand == Hand::Right).collect();
        assert!(right.len() <= 4);
        assert!(right
            .iter()
            .any(|n| n.name == "A" && n.role == crate::vocab::Role::Tension));
        assert!(right
            .iter()
            .any(|n| n.name == "F" && n.role == crate::vocab::Role::Seventh));
    }

    #[test]
    fn plans_long_sequences_fast() {
        let syms = ["C7M", "Am7", "Dm7", "G7(9)", "Em7", "A7", "Dm7", "Db7"];
        let chords: Vec<Chord> = (0..2000)
            .map(|i| parse(syms[i % syms.len()]).unwrap())
            .collect();
        let t = std::time::Instant::now();
        let p = plan(
            &Piano {
                left: LeftHand::Octave,
            },
            &chords,
        );
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(p.iter().all(Option::is_some));
        assert!(ms < 500.0, "{ms} ms");
        eprintln!("piano plan 2000 chords: {ms:.2} ms");
    }
}
