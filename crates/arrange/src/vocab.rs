//! Candidate chords per key and style, precomputed as pitch-class roles so scoring a chord
//! against a profile is 12 multiply-adds.

use musiquinhas_core::harmony::{Function, Key, Relation};

use crate::harmonize::Style;
use crate::spell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Major,
    Minor,
    Diminished,
    Dom7,
    Maj7,
    Min7,
    HalfDim7,
    Dim7,
}

impl Kind {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Kind::Major => &[0, 4, 7],
            Kind::Minor => &[0, 3, 7],
            Kind::Diminished => &[0, 3, 6],
            Kind::Dom7 => &[0, 4, 7, 10],
            Kind::Maj7 => &[0, 4, 7, 11],
            Kind::Min7 => &[0, 3, 7, 10],
            Kind::HalfDim7 => &[0, 3, 6, 10],
            Kind::Dim7 => &[0, 3, 6, 9],
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Kind::Major => "",
            Kind::Minor => "m",
            Kind::Diminished => "°",
            Kind::Dom7 => "7",
            Kind::Maj7 => "7M",
            Kind::Min7 => "m7",
            Kind::HalfDim7 => "m7(b5)",
            Kind::Dim7 => "°7",
        }
    }
}

/// What a pitch class is in a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Root,
    Third,
    Fifth,
    Seventh,
    Tension,
    /// A slash-chord bass outside the chord (C/B).
    Bass,
}

impl Role {
    /// How well a melody note in this role supports the chord.
    pub fn support(self) -> f32 {
        match self {
            Role::Root | Role::Third => 1.0,
            Role::Fifth => 0.75,
            Role::Seventh => 0.7,
            Role::Tension => 0.45,
            Role::Bass => 0.6,
        }
    }
}

/// Roles of a chord given as semitone intervals from `root` (extensions above the octave
/// fold down; 9/11/13 become tensions, 6 too).
pub fn roles(root: u8, intervals: &[u8]) -> [Option<Role>; 12] {
    let mut r = [None; 12];
    for &i in intervals {
        let role = match i {
            0 => Role::Root,
            3 | 4 => Role::Third,
            6..=8 => Role::Fifth,
            10 | 11 => Role::Seventh,
            // A diminished seventh (9 over a diminished fifth) is the chord's seventh; a 6th
            // over a perfect fifth is a tension.
            9 if intervals.contains(&6) && !intervals.contains(&7) => Role::Seventh,
            _ => Role::Tension,
        };
        let pc = usize::from((root + i) % 12);
        // Do not let a tension overwrite a chord tone (b13 = #5 …).
        if r[pc].is_none() {
            r[pc] = Some(role);
        }
    }
    r
}

/// A chord the harmonizer may choose.
#[derive(Debug, Clone)]
pub struct Cand {
    pub key: Key,
    /// Absolute pitch class of the root.
    pub root: u8,
    /// Scale step of the root (0..6), for spelling.
    pub step: u8,
    pub kind: Kind,
    pub function: Function,
    pub relation: Relation,
    /// Roman numeral, e.g. `V7/ii`.
    pub degree: &'static str,
    pub roles: [Option<Role>; 12],
    /// Log-prior: how common the chord is in the style.
    pub prior: f32,
    /// Absolute root it should resolve to (dominants).
    pub resolves_to: Option<u8>,
    pub tonic: bool,
    /// The diatonic dominant (V/V7): cadences reward it.
    pub dominant: bool,
}

impl Cand {
    pub fn symbol(&self) -> String {
        format!(
            "{}{}",
            spell::degree_root(self.key, self.step, self.root),
            self.kind.suffix()
        )
    }

    pub fn same_chord(&self, o: &Cand) -> bool {
        self.root == o.root && self.kind == o.kind
    }
}

type Row = (
    u8,
    u8,
    Kind,
    Function,
    Relation,
    &'static str,
    f32,
    Option<u8>,
);

use Function::{Dominant as D, Subdominant as S, Tonic as T};
use Kind::*;
use Relation::{Borrowed as B, Diatonic as Di, SecondaryDominant as Sec};

const SIMPLE_MAJOR: &[Row] = &[
    (0, 0, Major, T, Di, "I", 0.5, None),
    (5, 3, Major, S, Di, "IV", 0.35, None),
    (7, 4, Major, D, Di, "V", 0.35, Some(0)),
    (9, 5, Minor, T, Di, "vi", 0.15, None),
];

const SIMPLE_MINOR: &[Row] = &[
    (0, 0, Minor, T, Di, "i", 0.5, None),
    (5, 3, Minor, S, Di, "iv", 0.35, None),
    (7, 4, Major, D, Di, "V", 0.35, Some(0)),
    (8, 5, Major, T, Di, "VI", 0.15, None),
];

const POPULAR_MAJOR: &[Row] = &[
    (0, 0, Major, T, Di, "I", 0.5, None),
    (0, 0, Maj7, T, Di, "I7M", 0.1, None),
    (2, 1, Minor, S, Di, "ii", 0.2, None),
    (2, 1, Min7, S, Di, "ii7", 0.25, None),
    (4, 2, Minor, T, Di, "iii", -0.05, None),
    (4, 2, Min7, T, Di, "iii7", -0.05, None),
    (5, 3, Major, S, Di, "IV", 0.35, None),
    (5, 3, Maj7, S, Di, "IV7M", 0.05, None),
    (7, 4, Major, D, Di, "V", 0.3, Some(0)),
    (7, 4, Dom7, D, Di, "V7", 0.45, Some(0)),
    (9, 5, Minor, T, Di, "vi", 0.2, None),
    (9, 5, Min7, T, Di, "vi7", 0.1, None),
    (11, 6, HalfDim7, D, Di, "viiø7", -0.35, Some(0)),
    (9, 5, Dom7, D, Sec, "V7/ii", -0.25, Some(2)),
    (11, 6, Dom7, D, Sec, "V7/iii", -0.35, Some(4)),
    (0, 0, Dom7, D, Sec, "V7/IV", -0.25, Some(5)),
    (2, 1, Dom7, D, Sec, "V7/V", -0.2, Some(7)),
    (4, 2, Dom7, D, Sec, "V7/vi", -0.2, Some(9)),
    (5, 3, Minor, S, B, "iv", -0.2, None),
    (8, 5, Major, S, B, "♭VI", -0.3, None),
    (10, 6, Major, D, B, "♭VII", -0.3, None),
];

const POPULAR_MINOR: &[Row] = &[
    (0, 0, Minor, T, Di, "i", 0.5, None),
    (0, 0, Min7, T, Di, "i7", 0.0, None),
    (2, 1, Diminished, S, Di, "ii°", -0.25, None),
    (2, 1, HalfDim7, S, Di, "iiø7", 0.0, None),
    (3, 2, Major, T, Di, "III", 0.1, None),
    (3, 2, Maj7, T, Di, "III7M", -0.05, None),
    (5, 3, Minor, S, Di, "iv", 0.3, None),
    (5, 3, Min7, S, Di, "iv7", 0.05, None),
    (7, 4, Major, D, Di, "V", 0.3, Some(0)),
    (7, 4, Dom7, D, Di, "V7", 0.4, Some(0)),
    (8, 5, Major, T, Di, "VI", 0.15, None),
    (8, 5, Maj7, T, Di, "VI7M", 0.0, None),
    (10, 6, Major, D, Di, "VII", 0.0, Some(3)),
    (11, 6, Dim7, D, Di, "vii°7", -0.25, Some(0)),
    (0, 0, Dom7, D, Sec, "V7/iv", -0.25, Some(5)),
    (10, 6, Dom7, D, Sec, "V7/III", -0.25, Some(3)),
    (3, 2, Dom7, D, Sec, "V7/VI", -0.3, Some(8)),
    (2, 1, Dom7, D, Sec, "V7/V", -0.35, Some(7)),
    (5, 3, Major, S, B, "IV", -0.2, None),
    (0, 0, Major, T, B, "I", -0.5, None),
];

/// The candidate chords of a key for a style.
pub fn vocabulary(key: Key, style: Style) -> Vec<Cand> {
    let rows = match (style, key.minor) {
        (Style::Simple, false) => SIMPLE_MAJOR,
        (Style::Simple, true) => SIMPLE_MINOR,
        (_, false) => POPULAR_MAJOR,
        (_, true) => POPULAR_MINOR,
    };
    rows.iter()
        .map(
            |&(off, step, kind, function, relation, degree, prior, res)| {
                let root = (key.tonic + off) % 12;
                Cand {
                    key,
                    root,
                    step,
                    kind,
                    function,
                    relation,
                    degree,
                    roles: roles(root, kind.intervals()),
                    prior,
                    resolves_to: res.map(|r| (key.tonic + r) % 12),
                    tonic: off == 0 && function == Function::Tonic,
                    dominant: off == 7 && relation == Relation::Diatonic,
                }
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_candidates() {
        let c = Key {
            tonic: 0,
            minor: false,
        };
        let names: Vec<String> = vocabulary(c, Style::Popular)
            .iter()
            .map(Cand::symbol)
            .collect();
        for want in ["C", "Dm7", "G7", "A7", "Fm", "Ab", "Bb", "Bm7(b5)"] {
            assert!(names.iter().any(|n| n == want), "{want} in {names:?}");
        }
        let am = Key {
            tonic: 9,
            minor: true,
        };
        let names: Vec<String> = vocabulary(am, Style::Popular)
            .iter()
            .map(Cand::symbol)
            .collect();
        for want in ["Am", "E7", "G#°7", "F7M", "Bm7(b5)", "D"] {
            assert!(names.iter().any(|n| n == want), "{want} in {names:?}");
        }
    }
}
