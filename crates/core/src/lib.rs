//! Pure domain layer for Musiquinhas.
//!
//! This crate performs no I/O. Every entity carries an [`EntityMeta`]
//! (UUID + timestamps + soft delete), which is the seam for future cloud sync.

pub mod entity;
pub mod instrument;
pub mod practice;
pub mod score;

pub use entity::{EntityMeta, Id};
pub use instrument::Instrument;
pub use practice::{Milestone, MilestoneKind, PracticeSession};
pub use score::{ChordChart, Origin, ReviewStatus, Score, ScoreSource};
