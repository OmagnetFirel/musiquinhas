//! Audio engine for Musiquinhas.
//!
//! - [`midi`]: Standard MIDI File reader (input comes from Verovio's `renderToMIDI`).
//! - [`song`]: pre-digested event list, tempo/meter maps and metronome clicks.
//! - [`player`]: real-time sequencer (no allocation, no locks on the audio thread).
//! - [`output`]: cpal output stream + rustysynth SoundFont synthesizer.

pub mod accomp;
pub mod input;
pub mod midi;
pub mod midi_input;
pub mod output;
pub mod player;
pub mod preview;
pub mod song;
pub mod timing;

pub use output::{AudioEngine, AudioError, AudioStatus};
pub use player::Command;
pub use song::Song;
