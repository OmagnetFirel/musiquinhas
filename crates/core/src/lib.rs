//! Pure domain layer for Musiquinhas.
//!
//! This crate performs no I/O. Every entity carries an [`EntityMeta`]
//! (UUID + timestamps + soft delete), which is the seam for future cloud sync.

pub mod chord;
pub mod entity;
pub mod harmony;
pub mod instrument;
pub mod practice;
pub mod score;

pub use entity::{EntityMeta, Id};
pub use instrument::Instrument;
pub use practice::{MeasureResult, Milestone, MilestoneKind, PracticeSession};
pub use score::{
    ChordChart, ChordLine, ChordSection, Origin, PlacedChord, ReviewStatus, Score, ScoreSource,
};
