//! A playable, pre-digested song: one sorted event list plus tempo and meter maps.
//! Built on a control thread (allocates); consumed read-only by the audio thread.

use crate::midi::{MidiEvent, MidiFile};

/// Percussion channel in General MIDI (0-based).
pub const DRUM_CHANNEL: u8 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongEventKind {
    NoteOn { key: u8, velocity: u8 },
    NoteOff { key: u8 },
    Program(u8),
    Control { controller: u8, value: u8 },
    PitchBend(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SongEvent {
    pub tick: u64,
    /// Index into [`Song::tracks`].
    pub track: u8,
    pub channel: u8,
    pub kind: SongEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackInfo {
    pub name: String,
    pub channel: u8,
    /// Initial GM program found in the file (0 if none).
    pub program: u8,
    pub note_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoChange {
    pub tick: u64,
    pub us_per_quarter: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterChange {
    pub tick: u64,
    pub numerator: u8,
    pub denominator: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Click {
    pub tick: u64,
    pub downbeat: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    pub ppq: u32,
    pub events: Vec<SongEvent>,
    /// Only tracks that carry channel events, in file order.
    pub tracks: Vec<TrackInfo>,
    /// Always non-empty and starts at tick 0.
    pub tempo_map: Vec<TempoChange>,
    /// Always non-empty and starts at tick 0.
    pub meters: Vec<MeterChange>,
    pub clicks: Vec<Click>,
    pub end_tick: u64,
}

const DEFAULT_TEMPO: u32 = 500_000; // 120 bpm

impl Song {
    pub fn from_midi(file: &MidiFile) -> Self {
        let mut events = Vec::new();
        let mut tracks = Vec::new();
        let mut tempo_map = Vec::new();
        let mut meters = Vec::new();
        let mut end_tick = 0;

        for t in &file.tracks {
            let mut info: Option<TrackInfo> = None;
            for &(tick, ev) in &t.events {
                end_tick = end_tick.max(tick);
                let (channel, kind) = match ev {
                    MidiEvent::Tempo(us) => {
                        tempo_map.push(TempoChange {
                            tick,
                            us_per_quarter: us.max(1),
                        });
                        continue;
                    }
                    MidiEvent::TimeSignature(n, d) => {
                        meters.push(MeterChange {
                            tick,
                            numerator: n.max(1),
                            denominator: d.max(1),
                        });
                        continue;
                    }
                    MidiEvent::NoteOn {
                        channel,
                        key,
                        velocity,
                    } => (channel, SongEventKind::NoteOn { key, velocity }),
                    MidiEvent::NoteOff { channel, key } => {
                        (channel, SongEventKind::NoteOff { key })
                    }
                    MidiEvent::Program { channel, program } => {
                        (channel, SongEventKind::Program(program))
                    }
                    MidiEvent::Control {
                        channel,
                        controller,
                        value,
                    } => (channel, SongEventKind::Control { controller, value }),
                    MidiEvent::PitchBend { channel, value } => {
                        (channel, SongEventKind::PitchBend(value))
                    }
                };
                let track_index = tracks.len() as u8;
                let info = info.get_or_insert_with(|| TrackInfo {
                    name: t
                        .name
                        .clone()
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| format!("Parte {}", track_index + 1)),
                    channel,
                    program: 0,
                    note_count: 0,
                });
                match kind {
                    SongEventKind::Program(p) if info.note_count == 0 => info.program = p,
                    SongEventKind::NoteOn { .. } => info.note_count += 1,
                    _ => {}
                }
                events.push(SongEvent {
                    tick,
                    track: track_index,
                    channel,
                    kind,
                });
            }
            if let Some(info) = info {
                tracks.push(info);
            }
        }

        Self::assemble(
            u32::from(file.ppq),
            events,
            tracks,
            tempo_map,
            meters,
            end_tick,
        )
    }

    /// Builds a song from already-made events (accompaniment generator, merged tracks).
    /// Sorts events, normalizes the tempo and meter maps and precomputes clicks.
    pub fn assemble(
        ppq: u32,
        mut events: Vec<SongEvent>,
        tracks: Vec<TrackInfo>,
        mut tempo_map: Vec<TempoChange>,
        mut meters: Vec<MeterChange>,
        end_tick: u64,
    ) -> Self {
        // Stable sort: at equal ticks keep NoteOff before NoteOn (re-struck notes),
        // and Program/Control before notes.
        let rank = |k: &SongEventKind| match k {
            SongEventKind::Program(_) | SongEventKind::Control { .. } => 0,
            SongEventKind::PitchBend(_) => 1,
            SongEventKind::NoteOff { .. } => 2,
            SongEventKind::NoteOn { .. } => 3,
        };
        events.sort_by_key(|e| (e.tick, rank(&e.kind)));

        tempo_map.sort_by_key(|t| t.tick);
        tempo_map.dedup_by(|b, a| {
            a.tick == b.tick && {
                a.us_per_quarter = b.us_per_quarter;
                true
            }
        });
        if tempo_map.first().is_none_or(|t| t.tick != 0) {
            tempo_map.insert(
                0,
                TempoChange {
                    tick: 0,
                    us_per_quarter: DEFAULT_TEMPO,
                },
            );
        }
        meters.sort_by_key(|m| m.tick);
        meters.dedup_by(|b, a| {
            a.tick == b.tick && {
                *a = *b;
                true
            }
        });
        if meters.first().is_none_or(|m| m.tick != 0) {
            meters.insert(
                0,
                MeterChange {
                    tick: 0,
                    numerator: 4,
                    denominator: 4,
                },
            );
        }

        let clicks = build_clicks(&meters, ppq, end_tick);
        Self {
            ppq,
            events,
            tracks,
            tempo_map,
            meters,
            clicks,
            end_tick,
        }
    }

    /// Tempo (BPM in quarter notes) in effect at `tick`.
    pub fn bpm_at(&self, tick: f64) -> f64 {
        let i = self
            .tempo_map
            .partition_point(|t| (t.tick as f64) <= tick)
            .saturating_sub(1);
        60_000_000.0 / f64::from(self.tempo_map[i].us_per_quarter)
    }

    pub fn meter_at(&self, tick: f64) -> MeterChange {
        let i = self
            .meters
            .partition_point(|m| (m.tick as f64) <= tick)
            .saturating_sub(1);
        self.meters[i]
    }

    /// Milliseconds from the start to `tick` at the original tempo.
    pub fn tick_to_ms(&self, tick: u64) -> f64 {
        let mut ms = 0.0;
        for (i, t) in self.tempo_map.iter().enumerate() {
            if t.tick >= tick {
                break;
            }
            let seg_end = self.tempo_map.get(i + 1).map_or(tick, |n| n.tick.min(tick));
            let ticks = (seg_end - t.tick) as f64;
            ms += ticks * f64::from(t.us_per_quarter) / 1000.0 / f64::from(self.ppq);
        }
        ms
    }

    /// Length in ticks of one beat (the metronome pulse) under a meter.
    pub fn beat_ticks(&self, m: MeterChange) -> u64 {
        beat_ticks(m, self.ppq)
    }
}

pub(crate) fn beat_ticks(m: MeterChange, ppq: u32) -> u64 {
    let unit = u64::from(ppq) * 4 / u64::from(m.denominator.max(1));
    if is_compound(m) {
        unit * 3
    } else {
        unit
    }
}

fn is_compound(m: MeterChange) -> bool {
    m.denominator == 8 && m.numerator % 3 == 0 && m.numerator > 3
}

fn build_clicks(meters: &[MeterChange], ppq: u32, end_tick: u64) -> Vec<Click> {
    let mut clicks = Vec::new();
    for (i, m) in meters.iter().enumerate() {
        let seg_end = meters.get(i + 1).map_or(end_tick, |n| n.tick);
        let beat = beat_ticks(*m, ppq).max(1);
        let beats_per_bar = if is_compound(*m) {
            u64::from(m.numerator / 3)
        } else {
            u64::from(m.numerator)
        };
        let mut tick = m.tick;
        let mut n = 0u64;
        while tick < seg_end {
            clicks.push(Click {
                tick,
                downbeat: n % beats_per_bar.max(1) == 0,
            });
            tick += beat;
            n += 1;
        }
    }
    clicks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::{parse, tests::sample_smf, Track};

    #[test]
    fn builds_song_from_smf() {
        let s = Song::from_midi(&parse(&sample_smf()).unwrap());
        assert_eq!(s.ppq, 96);
        assert_eq!(s.tracks.len(), 1, "conductor track has no channel events");
        assert_eq!(s.tracks[0].name, "Piano");
        assert_eq!(s.tracks[0].note_count, 2);
        assert_eq!(s.end_tick, 288);
        assert!((s.bpm_at(0.0) - 120.0).abs() < 1e-9);
        assert_eq!(s.meter_at(10.0).numerator, 3);
        // 3/4 over 288 ticks of 96 ppq = 3 beats, first is a downbeat.
        assert_eq!(
            s.clicks,
            vec![
                Click {
                    tick: 0,
                    downbeat: true
                },
                Click {
                    tick: 96,
                    downbeat: false
                },
                Click {
                    tick: 192,
                    downbeat: false
                },
            ]
        );
        // NoteOff(60) sorts before NoteOn(64) at tick 96.
        let at96: Vec<_> = s
            .events
            .iter()
            .filter(|e| e.tick == 96)
            .map(|e| e.kind)
            .collect();
        assert_eq!(
            at96,
            vec![
                SongEventKind::NoteOff { key: 60 },
                SongEventKind::NoteOn {
                    key: 64,
                    velocity: 90
                }
            ]
        );
    }

    #[test]
    fn defaults_and_tempo_changes() {
        let file = MidiFile {
            ppq: 100,
            tracks: vec![Track {
                name: None,
                events: vec![
                    (
                        0,
                        MidiEvent::NoteOn {
                            channel: 2,
                            key: 60,
                            velocity: 80,
                        },
                    ),
                    (200, MidiEvent::Tempo(1_000_000)), // 60 bpm from tick 200
                    (
                        400,
                        MidiEvent::NoteOff {
                            channel: 2,
                            key: 60,
                        },
                    ),
                ],
            }],
        };
        let s = Song::from_midi(&file);
        assert_eq!(s.tracks[0].name, "Parte 1");
        assert_eq!(s.tracks[0].channel, 2);
        assert_eq!(s.meters[0].numerator, 4);
        assert!((s.bpm_at(100.0) - 120.0).abs() < 1e-9);
        assert!((s.bpm_at(300.0) - 60.0).abs() < 1e-9);
        // 2 quarters at 120 bpm (1 s) + 2 quarters at 60 bpm (2 s).
        assert!((s.tick_to_ms(400) - 3000.0).abs() < 1e-6);
    }

    #[test]
    fn compound_meter_clicks_on_dotted_quarters() {
        let m = MeterChange {
            tick: 0,
            numerator: 12,
            denominator: 8,
        };
        let clicks = build_clicks(&[m], 120, 1440);
        assert_eq!(clicks.len(), 8, "two bars of four dotted-quarter pulses");
        assert_eq!(clicks[1].tick, 180);
        assert!(clicks[0].downbeat && !clicks[1].downbeat && clicks[4].downbeat);
    }
}
