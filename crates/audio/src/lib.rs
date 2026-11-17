//! Audio engine for Musiquinhas.
//!
//! Phase 0 only holds the timing math shared by the sequencer and metronome.
//! The real-time engine (cpal + rustysynth, lock-free callback) lands in phase 1.

pub mod timing;
