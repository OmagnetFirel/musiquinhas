//! How to play each chord on an instrument.
//!
//! An [`Instrument`] lists the possible shapes of a chord, how hard each one is and how far
//! the hands travel between two shapes. [`plan`] picks the whole sequence with the same
//! Viterbi as the harmonizer (difficulty + movement), so consecutive shapes stay close —
//! voice leading for any instrument. The UI draws a [`Diagram`] by its `kind`; a new
//! instrument (guitar, ukulele…) adds an `Instrument` impl, a `Diagram` variant and a
//! drawing component, nothing else.

pub mod piano;

use musiquinhas_core::chord::Chord;
use serde::{Deserialize, Serialize};

use crate::spell;
use crate::viterbi::best_path;
use crate::vocab::{self, Role};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    Left,
    Right,
}

/// A key to press on a keyboard instrument.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyNote {
    pub midi: u8,
    pub hand: Hand,
    /// 1 = thumb … 5 = little finger.
    pub finger: u8,
    pub role: Role,
    pub name: String,
}

/// What the UI draws for one chord.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Diagram {
    Keyboard { notes: Vec<KeyNote> },
}

pub trait Instrument {
    type Shape: Clone;
    /// Every reasonable way to play the chord (empty if it cannot be played).
    fn candidates(&self, chord: &Chord) -> Vec<Self::Shape>;
    /// Difficulty of holding the shape (≥ 0).
    fn cost(&self, shape: &Self::Shape) -> f32;
    /// Effort of moving from one shape to the next (≥ 0).
    fn movement(&self, from: &Self::Shape, to: &Self::Shape) -> f32;
    fn diagram(&self, chord: &Chord, shape: &Self::Shape) -> Diagram;
}

/// The easiest connected sequence of shapes for `chords` (`None` where a chord has none).
pub fn plan<I: Instrument>(inst: &I, chords: &[Chord]) -> Vec<Option<Diagram>> {
    let cands: Vec<Vec<I::Shape>> = chords.iter().map(|c| inst.candidates(c)).collect();
    let idx: Vec<usize> = (0..chords.len())
        .filter(|&i| !cands[i].is_empty())
        .collect();
    let states: Vec<usize> = idx.iter().map(|&i| cands[i].len()).collect();
    let costs: Vec<Vec<f32>> = idx
        .iter()
        .map(|&i| cands[i].iter().map(|s| inst.cost(s)).collect())
        .collect();
    let path = best_path(
        &states,
        |t, j| -costs[t][j],
        |t, i, j| -inst.movement(&cands[idx[t - 1]][i], &cands[idx[t]][j]),
    );
    let mut out = vec![None; chords.len()];
    for (t, &j) in path.iter().enumerate() {
        let ci = idx[t];
        out[ci] = Some(inst.diagram(&chords[ci], &cands[ci][j]));
    }
    out
}

/// Options of the instruments the UI offers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InstrumentOptions {
    pub left: piano::LeftHand,
}

/// Instrument ids the UI may ask for.
pub const INSTRUMENTS: &[&str] = &["piano"];

/// Plans `chords` on the instrument `id` (`None` if unknown).
pub fn plan_for(
    id: &str,
    chords: &[Chord],
    options: InstrumentOptions,
) -> Option<Vec<Option<Diagram>>> {
    match id {
        "piano" => Some(plan(&piano::Piano { left: options.left }, chords)),
        _ => None,
    }
}

/// Role and spelled name of `pc` in `chord` (the bass of a slash chord may be outside it).
pub(crate) fn role_and_name(chord: &Chord, pc: u8) -> (Role, String) {
    let flats = chord.root_name.contains('b');
    if let Some((b, name)) = &chord.bass {
        if *b == pc % 12 {
            let roles = vocab::roles(chord.root, &chord.intervals());
            return (
                roles[usize::from(pc % 12)].unwrap_or(Role::Bass),
                name.clone(),
            );
        }
    }
    let roles = vocab::roles(chord.root, &chord.intervals());
    let role = roles[usize::from(pc % 12)].unwrap_or(Role::Tension);
    let interval = (pc + 12 - chord.root) % 12;
    let letter_step = match interval {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        5 => 3,
        6 if role == Role::Tension => 3, // #11
        6..=8 => 4,
        9 if role == Role::Seventh => 6, // diminished seventh (B♭♭ falls back to A)
        9 => 5,
        _ => 6,
    };
    let name = spell::with_letter(spell::letter_of(&chord.root_name) + letter_step, pc, flats);
    (role, name)
}
