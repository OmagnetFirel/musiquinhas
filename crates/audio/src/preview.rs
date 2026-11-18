//! Short examples played on their own MIDI channel, independent of the loaded song (theory
//! lessons: a key on the keyboard, an interval, a chord progression, a staff snippet).
//! Starting a preview pauses the song; playing the song stops the preview.

use crate::song::{Song, SongEventKind};

/// MIDI channel reserved for previews (the 16th; GM songs rarely use it).
pub const PREVIEW_CHANNEL: u8 = 15;

/// One note of a preview, in milliseconds from its start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewNote {
    pub start_ms: u32,
    pub dur_ms: u32,
    pub key: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PreviewEvent {
    pub ms: u32,
    /// `false` = note off. Offs sort before ons at the same instant (repeated notes).
    pub on: bool,
    pub key: u8,
    pub velocity: u8,
}

/// A prepared preview: events sorted by time. Built off the audio thread.
#[derive(Debug, Clone)]
pub struct Preview {
    pub(crate) program: u8,
    pub(crate) events: Vec<PreviewEvent>,
}

impl Preview {
    pub fn new(notes: &[PreviewNote], program: u8) -> Self {
        let mut events = Vec::with_capacity(notes.len() * 2);
        for n in notes.iter().filter(|n| n.key < 128) {
            events.push(PreviewEvent {
                ms: n.start_ms,
                on: true,
                key: n.key,
                velocity: n.velocity.clamp(1, 127),
            });
            events.push(PreviewEvent {
                ms: n.start_ms.saturating_add(n.dur_ms.max(1)),
                on: false,
                key: n.key,
                velocity: 0,
            });
        }
        events.sort_by_key(|e| (e.ms, e.on));
        Self {
            program: program & 0x7F,
            events,
        }
    }

    /// Every note of a song (all tracks, its tempo map), e.g. Verovio's MIDI of a snippet.
    pub fn from_song(song: &Song, program: u8) -> Self {
        let mut open: Vec<(u8, u32, u8)> = Vec::new();
        let mut notes = Vec::new();
        for e in &song.events {
            let ms = song.tick_to_ms(e.tick).max(0.0) as u32;
            match e.kind {
                SongEventKind::NoteOn { key, velocity, .. } if velocity > 0 => {
                    open.push((key, ms, velocity));
                }
                SongEventKind::NoteOn { key, .. } | SongEventKind::NoteOff { key, .. } => {
                    if let Some(i) = open.iter().position(|o| o.0 == key) {
                        let (k, start, vel) = open.remove(i);
                        notes.push(PreviewNote {
                            start_ms: start,
                            dur_ms: ms.saturating_sub(start),
                            key: k,
                            velocity: vel,
                        });
                    }
                }
                _ => {}
            }
        }
        Self::new(&notes, program)
    }

    /// Length in milliseconds (last note off).
    pub fn duration_ms(&self) -> u32 {
        self.events.last().map_or(0, |e| e.ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_sorted_with_offs_first() {
        let p = Preview::new(
            &[
                PreviewNote {
                    start_ms: 500,
                    dur_ms: 500,
                    key: 60,
                    velocity: 90,
                },
                PreviewNote {
                    start_ms: 0,
                    dur_ms: 500,
                    key: 60,
                    velocity: 90,
                },
            ],
            0,
        );
        let seq: Vec<_> = p.events.iter().map(|e| (e.ms, e.on)).collect();
        assert_eq!(
            seq,
            vec![(0, true), (500, false), (500, true), (1000, false)]
        );
        assert_eq!(p.duration_ms(), 1000);
    }
}
