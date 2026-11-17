//! Minimal Standard MIDI File (SMF) reader — just what Verovio's `renderToMIDI` emits
//! (format 0/1, PPQ timing). Sysex and unknown meta events are skipped.

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MidiError {
    #[error("not a MIDI file")]
    NotMidi,
    #[error("unexpected end of data")]
    Truncated,
    #[error("SMPTE timing is not supported")]
    SmpteTiming,
    #[error("running status without a previous status byte")]
    BadRunningStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEvent {
    NoteOn {
        channel: u8,
        key: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        key: u8,
    },
    Program {
        channel: u8,
        program: u8,
    },
    Control {
        channel: u8,
        controller: u8,
        value: u8,
    },
    PitchBend {
        channel: u8,
        value: u16,
    },
    /// Microseconds per quarter note.
    Tempo(u32),
    /// Numerator and denominator (e.g. 6/8 → (6, 8)).
    TimeSignature(u8, u8),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    pub name: Option<String>,
    /// (absolute tick, event)
    pub events: Vec<(u64, MidiEvent)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiFile {
    pub ppq: u16,
    pub tracks: Vec<Track>,
}

struct Bytes<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Bytes<'a> {
    fn u8(&mut self) -> Result<u8, MidiError> {
        let b = *self.data.get(self.pos).ok_or(MidiError::Truncated)?;
        self.pos += 1;
        Ok(b)
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], MidiError> {
        let end = self.pos.checked_add(n).ok_or(MidiError::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(MidiError::Truncated)?;
        self.pos = end;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, MidiError> {
        let s = self.take(4)?;
        Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn varlen(&mut self) -> Result<u32, MidiError> {
        let mut v: u32 = 0;
        for _ in 0..4 {
            let b = self.u8()?;
            v = (v << 7) | u32::from(b & 0x7F);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(MidiError::Truncated)
    }
}

pub fn parse(data: &[u8]) -> Result<MidiFile, MidiError> {
    let mut b = Bytes { data, pos: 0 };
    if b.take(4).map_err(|_| MidiError::NotMidi)? != b"MThd" {
        return Err(MidiError::NotMidi);
    }
    let header_len = b.u32()? as usize;
    let header = b.take(header_len)?;
    if header.len() < 6 {
        return Err(MidiError::Truncated);
    }
    let ntracks = u16::from_be_bytes([header[2], header[3]]);
    let division = u16::from_be_bytes([header[4], header[5]]);
    if division & 0x8000 != 0 {
        return Err(MidiError::SmpteTiming);
    }

    let mut tracks = Vec::with_capacity(usize::from(ntracks));
    while tracks.len() < usize::from(ntracks) && b.pos < data.len() {
        let id = b.take(4)?;
        let len = b.u32()? as usize;
        let chunk = b.take(len)?;
        if id == b"MTrk" {
            tracks.push(parse_track(chunk)?);
        }
    }
    Ok(MidiFile {
        ppq: division.max(1),
        tracks,
    })
}

fn parse_track(data: &[u8]) -> Result<Track, MidiError> {
    let mut b = Bytes { data, pos: 0 };
    let mut track = Track::default();
    let mut tick: u64 = 0;
    let mut running: Option<u8> = None;

    while b.pos < data.len() {
        tick += u64::from(b.varlen()?);
        let first = b.u8()?;
        let (status, first_data) = if first & 0x80 != 0 {
            (first, None)
        } else {
            (running.ok_or(MidiError::BadRunningStatus)?, Some(first))
        };

        match status {
            0xFF => {
                running = None;
                let kind = b.u8()?;
                let len = b.varlen()? as usize;
                let payload = b.take(len)?;
                match kind {
                    0x03 if track.name.is_none() => {
                        track.name = Some(String::from_utf8_lossy(payload).into_owned());
                    }
                    0x51 if len == 3 => {
                        let us = u32::from_be_bytes([0, payload[0], payload[1], payload[2]]);
                        track.events.push((tick, MidiEvent::Tempo(us)));
                    }
                    0x58 if len >= 2 => {
                        let den = 1u8.checked_shl(u32::from(payload[1])).unwrap_or(4);
                        track
                            .events
                            .push((tick, MidiEvent::TimeSignature(payload[0], den)));
                    }
                    0x2F => break,
                    _ => {}
                }
            }
            0xF0 | 0xF7 => {
                running = None;
                let len = b.varlen()? as usize;
                b.take(len)?;
            }
            _ => {
                running = Some(status);
                let channel = status & 0x0F;
                let d = |b: &mut Bytes<'_>, used: &mut Option<u8>| -> Result<u8, MidiError> {
                    match used.take() {
                        Some(v) => Ok(v),
                        None => b.u8(),
                    }
                };
                let mut pending = first_data;
                let ev = match status & 0xF0 {
                    0x80 => {
                        let key = d(&mut b, &mut pending)?;
                        d(&mut b, &mut pending)?;
                        Some(MidiEvent::NoteOff { channel, key })
                    }
                    0x90 => {
                        let key = d(&mut b, &mut pending)?;
                        let velocity = d(&mut b, &mut pending)?;
                        Some(if velocity == 0 {
                            MidiEvent::NoteOff { channel, key }
                        } else {
                            MidiEvent::NoteOn {
                                channel,
                                key,
                                velocity,
                            }
                        })
                    }
                    0xA0 => {
                        d(&mut b, &mut pending)?;
                        d(&mut b, &mut pending)?;
                        None
                    }
                    0xB0 => {
                        let controller = d(&mut b, &mut pending)?;
                        let value = d(&mut b, &mut pending)?;
                        Some(MidiEvent::Control {
                            channel,
                            controller,
                            value,
                        })
                    }
                    0xC0 => Some(MidiEvent::Program {
                        channel,
                        program: d(&mut b, &mut pending)?,
                    }),
                    0xD0 => {
                        d(&mut b, &mut pending)?;
                        None
                    }
                    0xE0 => {
                        let lsb = d(&mut b, &mut pending)?;
                        let msb = d(&mut b, &mut pending)?;
                        Some(MidiEvent::PitchBend {
                            channel,
                            value: u16::from(lsb) | (u16::from(msb) << 7),
                        })
                    }
                    _ => return Err(MidiError::BadRunningStatus),
                };
                if let Some(ev) = ev {
                    track.events.push((tick, ev));
                }
            }
        }
    }
    Ok(track)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a tiny format-1 file: conductor track + one note track.
    pub(crate) fn sample_smf() -> Vec<u8> {
        let mut conductor = vec![
            0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, // tempo 500000 us = 120 bpm
            0x00, 0xFF, 0x58, 0x04, 0x03, 0x02, 0x18, 0x08, // 3/4
        ];
        conductor.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
        let mut notes = vec![0x00, 0xFF, 0x03, 0x05];
        notes.extend_from_slice(b"Piano");
        notes.extend_from_slice(&[
            0x00, 0xC0, 0x00, // program 0 ch0
            0x00, 0x90, 60, 100, // C4 on
            0x60, 60, 0, // running status: C4 off (vel 0) after 96 ticks
            0x00, 64, 90, // running status: E4 on
            0x81, 0x40, 0x80, 64, 0, // after 192 ticks: E4 off
            0x00, 0xFF, 0x2F, 0x00,
        ]);
        let mut out = b"MThd".to_vec();
        out.extend_from_slice(&6u32.to_be_bytes());
        out.extend_from_slice(&[0, 1, 0, 2, 0, 96]);
        for t in [conductor, notes] {
            out.extend_from_slice(b"MTrk");
            out.extend_from_slice(&(t.len() as u32).to_be_bytes());
            out.extend_from_slice(&t);
        }
        out
    }

    #[test]
    fn parses_header_meta_and_running_status() {
        let f = parse(&sample_smf()).unwrap();
        assert_eq!(f.ppq, 96);
        assert_eq!(f.tracks.len(), 2);
        assert_eq!(
            f.tracks[0].events,
            vec![
                (0, MidiEvent::Tempo(500_000)),
                (0, MidiEvent::TimeSignature(3, 4))
            ]
        );
        let t = &f.tracks[1];
        assert_eq!(t.name.as_deref(), Some("Piano"));
        assert_eq!(
            t.events,
            vec![
                (
                    0,
                    MidiEvent::Program {
                        channel: 0,
                        program: 0
                    }
                ),
                (
                    0,
                    MidiEvent::NoteOn {
                        channel: 0,
                        key: 60,
                        velocity: 100
                    }
                ),
                (
                    96,
                    MidiEvent::NoteOff {
                        channel: 0,
                        key: 60
                    }
                ),
                (
                    96,
                    MidiEvent::NoteOn {
                        channel: 0,
                        key: 64,
                        velocity: 90
                    }
                ),
                (
                    288,
                    MidiEvent::NoteOff {
                        channel: 0,
                        key: 64
                    }
                ),
            ]
        );
    }

    #[test]
    fn rejects_garbage_and_truncation() {
        assert_eq!(parse(b"RIFF....").unwrap_err(), MidiError::NotMidi);
        let mut s = sample_smf();
        s.truncate(s.len() - 6);
        assert_eq!(parse(&s).unwrap_err(), MidiError::Truncated);
    }
}
