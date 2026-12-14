//! Automatic harmonization, reharmonization and instrument chord shapes (docs/adr/0024).
//!
//! Pure: the caller turns the loaded song into [`grid::Texture`] (notes + bars); this crate
//! finds the key ([`key`]), chooses chords with a Viterbi search over candidate chords
//! ([`harmonize`]), recolors existing chords with jazz substitutions ([`reharm`]) and plans
//! how to play each chord on an instrument ([`shapes`]).

pub mod grid;
pub mod harmonize;
pub mod key;
pub mod reharm;
pub mod shapes;
pub mod spell;
pub mod viterbi;
pub mod vocab;

pub use grid::{Bar, Density, Note, Texture};
pub use harmonize::{harmonize, Event, Harmonization, Motion, Options, Style, Support, Why};
pub use reharm::{reharmonize, Substitution};
