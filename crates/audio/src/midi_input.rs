//! MIDI instrument input (USB or Bluetooth LE, through the OS MIDI stack): note-on
//! messages are stamped on arrival and queued for the practice thread.
//!
//! On Windows the WinRT backend (Windows.Devices.Midi) is used: unlike WinMM it also lists
//! paired Bluetooth LE MIDI instruments.

use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use midir::{Ignore, MidiInput, MidiInputConnection};

use crate::output::AudioError;

const CLIENT: &str = "Musiquinhas";

/// A key pressed on the instrument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteOn {
    /// When the message arrived.
    pub at: Instant,
    pub key: u8,
    pub velocity: u8,
}

/// Names of the MIDI inputs the OS currently exposes.
pub fn list_inputs() -> Result<Vec<String>, AudioError> {
    let midi = MidiInput::new(CLIENT).map_err(|e| AudioError::Config(e.to_string()))?;
    Ok(midi
        .ports()
        .iter()
        .filter_map(|p| midi.port_name(p).ok())
        .collect())
}

/// Note-on of a raw MIDI message (any channel); note-on with velocity 0 is a note-off.
pub fn parse_note_on(msg: &[u8]) -> Option<(u8, u8)> {
    match msg {
        [status, key, vel, ..] if status & 0xF0 == 0x90 && *vel > 0 => Some((*key & 0x7F, *vel)),
        _ => None,
    }
}

pub struct MidiIn {
    pub device: String,
    rx: Mutex<mpsc::Receiver<MidiNoteOn>>,
    _conn: MidiInputConnection<()>,
}

impl MidiIn {
    /// Connects to the input named `name` (or the first one when `None`).
    pub fn start(name: Option<&str>) -> Result<Self, AudioError> {
        let mut midi = MidiInput::new(CLIENT).map_err(|e| AudioError::Config(e.to_string()))?;
        midi.ignore(Ignore::All);
        let ports = midi.ports();
        let port = ports
            .iter()
            .find(|p| name.is_none_or(|n| midi.port_name(p).is_ok_and(|x| x == n)))
            .ok_or(AudioError::NoMidiDevice)?
            .clone();
        let device = midi.port_name(&port).unwrap_or_default();
        let (tx, rx) = mpsc::channel();
        let conn = midi
            .connect(
                &port,
                "musiquinhas-practice",
                move |_, msg, ()| {
                    let at = Instant::now();
                    if let Some((key, velocity)) = parse_note_on(msg) {
                        let _ = tx.send(MidiNoteOn { at, key, velocity });
                    }
                },
                (),
            )
            .map_err(|e| AudioError::Config(e.to_string()))?;
        Ok(Self {
            device,
            rx: Mutex::new(rx),
            _conn: conn,
        })
    }

    /// Moves every note received so far into `out` (appends).
    pub fn read(&self, out: &mut Vec<MidiNoteOn>) {
        let rx = self.rx.lock().unwrap_or_else(|p| p.into_inner());
        out.extend(rx.try_iter());
    }

    /// Like [`Self::read`], but waits up to `timeout` for the first note: the caller wakes
    /// up the moment a key is pressed instead of on its next poll.
    pub fn wait(&self, timeout: Duration, out: &mut Vec<MidiNoteOn>) {
        let rx = self.rx.lock().unwrap_or_else(|p| p.into_inner());
        if let Ok(n) = rx.recv_timeout(timeout) {
            out.push(n);
            out.extend(rx.try_iter());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_note_on_only() {
        assert_eq!(parse_note_on(&[0x90, 60, 100]), Some((60, 100)));
        assert_eq!(parse_note_on(&[0x9A, 72, 1]), Some((72, 1))); // channel 11
        assert_eq!(parse_note_on(&[0x90, 60, 0]), None); // note-off spelling
        assert_eq!(parse_note_on(&[0x80, 60, 64]), None);
        assert_eq!(parse_note_on(&[0xB0, 64, 127]), None); // sustain pedal
        assert_eq!(parse_note_on(&[0xFE]), None); // active sensing
    }
}
