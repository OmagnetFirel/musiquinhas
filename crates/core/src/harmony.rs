//! Functional harmony (classical): tonic, subdominant, dominant. Drives the three
//! function colors of the visual identity (ADR 0006). Never more than three functions.

use serde::{Deserialize, Serialize};

use crate::chord::{self, Chord, Quality, Seventh};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Function {
    Tonic,
    Subdominant,
    Dominant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// Belongs to the key.
    Diatonic,
    /// V/x: dashed outline in the UI.
    SecondaryDominant,
    /// Borrowed from the parallel mode: dotted outline in the UI.
    Borrowed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Analysis {
    pub function: Function,
    pub relation: Relation,
    /// Roman numeral, e.g. "V", "ii", "vii°", "V/vi", "iv".
    pub degree: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub tonic: u8,
    pub minor: bool,
}

impl Key {
    pub fn parse(symbol: &str) -> Option<Key> {
        let c = chord::parse(symbol)?;
        Some(Key {
            tonic: c.root,
            minor: c.quality == Quality::Minor,
        })
    }
}

const MAJOR_SCALE: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const ROMAN: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];

fn triad_kind(c: &Chord) -> Quality {
    match c.quality {
        Quality::Sus2 | Quality::Sus4 | Quality::Power => Quality::Major,
        Quality::HalfDiminished => Quality::Diminished,
        q => q,
    }
}

fn numeral(step: usize, q: Quality) -> String {
    let base = ROMAN[step];
    match q {
        Quality::Minor => base.to_lowercase(),
        Quality::Diminished => format!("{}°", base.to_lowercase()),
        Quality::Augmented => format!("{base}+"),
        _ => base.to_owned(),
    }
}

/// Expected triad quality on each degree of the major scale.
const MAJOR_QUALITIES: [Quality; 7] = [
    Quality::Major,
    Quality::Minor,
    Quality::Minor,
    Quality::Major,
    Quality::Major,
    Quality::Minor,
    Quality::Diminished,
];

fn function_of_step(step: usize) -> Function {
    match step {
        0 | 2 | 5 => Function::Tonic,
        1 | 3 => Function::Subdominant,
        _ => Function::Dominant,
    }
}

/// Analyses a chord in a key. `None` = no clear function (shown in neutral ink).
pub fn analyse(chord: &Chord, key: Key) -> Option<Analysis> {
    // Work in the relative major for minor keys, then relabel.
    let major_tonic = if key.minor {
        (key.tonic + 3) % 12
    } else {
        key.tonic
    };
    let rel = (chord.root + 12 - major_tonic) % 12;
    let q = triad_kind(chord);

    if let Some(step) = MAJOR_SCALE.iter().position(|&s| s == rel) {
        let expected = MAJOR_QUALITIES[step];
        if q == expected
            || (step == 4 && chord.seventh == Some(Seventh::Minor))
            || (expected == Quality::Diminished && q == Quality::Diminished)
        {
            return Some(if key.minor {
                minor_label(step, q)
            } else {
                Analysis {
                    function: function_of_step(step),
                    relation: Relation::Diatonic,
                    degree: numeral(step, q),
                }
            });
        }
    }

    // Harmonic-minor dominant (E/E7 in A minor).
    if key.minor && (chord.root + 12 - key.tonic) % 12 == 7 && q == Quality::Major {
        return Some(Analysis {
            function: Function::Dominant,
            relation: Relation::Diatonic,
            degree: "V".into(),
        });
    }

    // Secondary dominant: major (or dom7) chord a fifth above a diatonic degree ii..vi.
    if q == Quality::Major && chord.seventh != Some(Seventh::Major) {
        let target = (rel + 5) % 12; // the chord it resolves to (a fourth up)
        if let Some(step) = MAJOR_SCALE.iter().position(|&s| s == target) {
            if (1..=5).contains(&step) {
                let target_q = MAJOR_QUALITIES[step];
                return Some(Analysis {
                    function: Function::Dominant,
                    relation: Relation::SecondaryDominant,
                    degree: format!("V/{}", numeral(step, target_q)),
                });
            }
        }
    }

    // Diminished passing chords act as dominants (vii°/x), e.g. Eb° → Em in C.
    if q == Quality::Diminished {
        let target = (rel + 1) % 12;
        if let Some(step) = MAJOR_SCALE.iter().position(|&s| s == target) {
            return Some(Analysis {
                function: Function::Dominant,
                relation: Relation::SecondaryDominant,
                degree: format!("vii°/{}", numeral(step, MAJOR_QUALITIES[step])),
            });
        }
    }

    // Modal mixture from the parallel minor (major keys): iv, bVI, bVII, bIII, ii°.
    if !key.minor {
        let borrowed = match (rel, q) {
            (5, Quality::Minor) => Some((Function::Subdominant, "iv")),
            (8, Quality::Major) => Some((Function::Subdominant, "♭VI")),
            (10, Quality::Major) => Some((Function::Dominant, "♭VII")),
            (3, Quality::Major) => Some((Function::Tonic, "♭III")),
            (2, Quality::Diminished) => Some((Function::Subdominant, "ii°")),
            _ => None,
        };
        if let Some((function, degree)) = borrowed {
            return Some(Analysis {
                function,
                relation: Relation::Borrowed,
                degree: degree.into(),
            });
        }
    }
    None
}

fn minor_label(major_step: usize, q: Quality) -> Analysis {
    // Major-scale step s of the relative major is step (s + 2) % 7 in the minor key.
    let step = (major_step + 2) % 7;
    let function = match step {
        0 | 2 | 5 => Function::Tonic,   // i, III, VI
        1 | 3 => Function::Subdominant, // ii°, iv
        _ => Function::Dominant,        // v/V, VII
    };
    Analysis {
        function,
        relation: Relation::Diatonic,
        degree: numeral(step, q),
    }
}

/// Guesses the key of a progression: the tonic that makes most chords diatonic, with a
/// bonus when the first or last chord is that tonic.
pub fn guess_key(chords: &[Chord]) -> Option<Key> {
    if chords.is_empty() {
        return None;
    }
    let mut best: Option<(i32, Key)> = None;
    for tonic in 0..12u8 {
        for minor in [false, true] {
            let key = Key { tonic, minor };
            let mut score = 0i32;
            for c in chords {
                match analyse(c, key) {
                    Some(a) if a.relation == Relation::Diatonic => score += 3,
                    Some(_) => score += 1,
                    None => score -= 2,
                }
            }
            let is_tonic = |c: &Chord| c.root == tonic && (c.quality == Quality::Minor) == minor;
            if chords.first().is_some_and(is_tonic) {
                score += 4;
            }
            if chords.last().is_some_and(is_tonic) {
                score += 4;
            }
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, key));
            }
        }
    }
    best.map(|(_, k)| k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(sym: &str, key: &str) -> Option<(Function, Relation, String)> {
        analyse(&chord::parse(sym).unwrap(), Key::parse(key).unwrap())
            .map(|x| (x.function, x.relation, x.degree))
    }

    #[test]
    fn major_key_functions() {
        use Function::*;
        use Relation::*;
        assert_eq!(a("C", "C"), Some((Tonic, Diatonic, "I".into())));
        assert_eq!(a("Dm", "C"), Some((Subdominant, Diatonic, "ii".into())));
        assert_eq!(a("Em", "C"), Some((Tonic, Diatonic, "iii".into())));
        assert_eq!(a("F", "C"), Some((Subdominant, Diatonic, "IV".into())));
        assert_eq!(a("G7", "C"), Some((Dominant, Diatonic, "V".into())));
        assert_eq!(a("Am", "C"), Some((Tonic, Diatonic, "vi".into())));
        assert_eq!(a("B°", "C"), Some((Dominant, Diatonic, "vii°".into())));
    }

    #[test]
    fn secondary_dominants_and_borrowed_chords() {
        use Function::*;
        use Relation::*;
        assert_eq!(
            a("E7", "C"),
            Some((Dominant, SecondaryDominant, "V/vi".into()))
        );
        assert_eq!(
            a("D", "C"),
            Some((Dominant, SecondaryDominant, "V/V".into()))
        );
        assert_eq!(
            a("Eb°", "C"),
            Some((Dominant, SecondaryDominant, "vii°/iii".into()))
        );
        assert_eq!(a("Fm", "C"), Some((Subdominant, Borrowed, "iv".into())));
        assert_eq!(a("Bb", "C"), Some((Dominant, Borrowed, "♭VII".into())));
        assert_eq!(a("F#", "C"), None);
    }

    #[test]
    fn minor_key_functions() {
        use Function::*;
        assert_eq!(a("Am", "Am").map(|x| x.0), Some(Tonic));
        assert_eq!(
            a("Dm", "Am").map(|x| (x.0, x.2)),
            Some((Subdominant, "iv".into()))
        );
        assert_eq!(
            a("E", "Am").map(|x| (x.0, x.2)),
            Some((Dominant, "V".into()))
        );
        assert_eq!(a("F", "Am").map(|x| x.0), Some(Tonic));
    }

    #[test]
    fn guesses_keys() {
        let p = |s: &[&str]| {
            s.iter()
                .map(|c| chord::parse(c).unwrap())
                .collect::<Vec<_>>()
        };
        let asa = guess_key(&p(&["C", "F", "C", "G", "C", "C", "F", "G", "C"])).unwrap();
        assert_eq!((asa.tonic, asa.minor), (0, false));
        let bella = guess_key(&p(&["Am", "G", "F", "E", "Dm", "Am", "E", "Am"])).unwrap();
        assert_eq!((bella.tonic, bella.minor), (9, true));
        let como = guess_key(&p(&["Dm", "G", "C", "Em", "Eb°", "Dm", "G", "C"])).unwrap();
        assert_eq!((como.tonic, como.minor), (0, false));
    }
}
