//! Accompaniment generator: turns a chord progression into bass + comping tracks.
//!
//! Patterns (per bar, adapted to the meter):
//! - **Bloco** — chord on the downbeat, held; bass on the downbeat.
//! - **Arpejo** — eighth-note arpeggio over the voicing, bass on the downbeat.
//! - **Violão** — pop strum (down/up eighths, staggered like a pick) with bass on 1 and 3.
//! - **Baião** — Northeastern Brazilian groove: bass "1 … (a) 2" (dotted eighth +
//!   sixteenth + quarter, root–fifth–root) and offbeat chord stabs.
//!
//! Voicings stay in a comfortable middle register and move to the nearest inversion
//! (simple voice leading), so the comping sounds smooth instead of jumping.

use musiquinhas_core::chord::Chord;

use crate::song::{MeterChange, Song, SongEvent, SongEventKind, TempoChange, TrackInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    Block,
    Arpeggio,
    Strum,
    Baiao,
}

impl Pattern {
    pub fn parse(id: &str) -> Pattern {
        match id {
            "arpeggio" => Pattern::Arpeggio,
            "strum" => Pattern::Strum,
            "baiao" => Pattern::Baiao,
            _ => Pattern::Block,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChordEvent {
    pub tick: u64,
    pub ticks: u64,
    pub chord: Chord,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub pattern: Pattern,
    pub program: u8,
    pub ppq: u32,
    /// (numerator, denominator)
    pub meter: (u8, u8),
    /// MIDI channels for the comping and the bass.
    pub chord_channel: u8,
    pub bass_channel: u8,
    /// 0..1 overall loudness.
    pub level: f32,
}

const VOICE_LOW: i32 = 52; // E3
const VOICE_HIGH: i32 = 72; // C5
const BASS_LOW: i32 = 36; // C2

/// Chord tones as MIDI notes, at most 4 voices, close to the previous voicing.
pub fn voicing(chord: &Chord, previous: Option<&[u8]>) -> Vec<u8> {
    let mut pcs: Vec<i32> = Vec::new();
    let ints = chord.intervals();
    // Keep 3rd/7th/tensions; drop the fifth first when there are too many notes.
    let mut chosen: Vec<u8> = ints.clone();
    if chosen.len() > 4 {
        chosen.retain(|i| *i != 7);
    }
    if chosen.len() > 4 {
        chosen.retain(|i| *i != 0);
    }
    chosen.truncate(4);
    for i in chosen {
        let pc = (i32::from(chord.root) + i32::from(i)) % 12;
        if !pcs.contains(&pc) {
            pcs.push(pc);
        }
    }
    let center = previous.filter(|p| !p.is_empty()).map_or(62.0, |p| {
        p.iter().map(|n| f32::from(*n)).sum::<f32>() / p.len() as f32
    });
    let mut notes: Vec<u8> = pcs
        .iter()
        .map(|pc| {
            // Octave of this pitch class nearest to the previous voicing's center.
            let mut best = VOICE_LOW;
            for n in VOICE_LOW..=VOICE_HIGH {
                if n % 12 == *pc
                    && ((n as f32 - center).abs() < (best as f32 - center).abs()
                        || best % 12 != *pc)
                {
                    best = n;
                }
            }
            best as u8
        })
        .collect();
    notes.sort_unstable();
    notes.dedup();
    notes
}

fn bass_note(chord: &Chord, fifth: bool) -> u8 {
    let pc = match (&chord.bass, fifth) {
        (Some((b, _)), false) => i32::from(*b),
        (_, true) => (i32::from(chord.root) + 7) % 12,
        _ => i32::from(chord.root),
    };
    (BASS_LOW + 4 + ((pc - (BASS_LOW + 4) % 12) + 12) % 12) as u8 // E2..D#3
}

struct Writer {
    events: Vec<SongEvent>,
    level: f32,
}

impl Writer {
    fn note(&mut self, track: u8, channel: u8, key: u8, tick: u64, len: u64, vel: f32) {
        let velocity = ((vel * self.level).clamp(0.05, 1.0) * 127.0) as u8;
        self.events.push(SongEvent {
            tick,
            track,
            channel,
            kind: SongEventKind::NoteOn { key, velocity },
        });
        self.events.push(SongEvent {
            tick: tick + len.max(1),
            track,
            channel,
            kind: SongEventKind::NoteOff { key },
        });
    }
}

/// Generates the accompaniment events. `first_track` is the index the two new tracks get
/// (comping, then bass).
pub fn generate(
    chords: &[ChordEvent],
    opts: &Options,
    first_track: u8,
) -> (Vec<SongEvent>, Vec<TrackInfo>) {
    let comp_track = first_track;
    let bass_track = first_track + 1;
    let mut w = Writer {
        events: Vec::new(),
        level: opts.level,
    };
    for (t, ch) in [
        (comp_track, opts.chord_channel),
        (bass_track, opts.bass_channel),
    ] {
        w.events.push(SongEvent {
            tick: 0,
            track: t,
            channel: ch,
            kind: SongEventKind::Program(opts.program),
        });
    }

    let q = u64::from(opts.ppq);
    let (num, den) = (opts.meter.0.max(1), opts.meter.1.max(1));
    let unit = q * 4 / u64::from(den); // one beat unit
    let compound = den == 8 && num % 3 == 0 && num > 3;
    let beat = if compound { unit * 3 } else { unit };
    let bar = unit * u64::from(num);
    let eighth = q / 2;

    let mut prev: Option<Vec<u8>> = None;
    for ev in chords {
        let voice = voicing(&ev.chord, prev.as_deref());
        prev = Some(voice.clone());
        let end = ev.tick + ev.ticks;
        // Restart the pattern at every bar line inside the chord (and at the chord start).
        let mut seg = ev.tick;
        while seg < end {
            let bar_end = ((seg / bar) + 1) * bar;
            let seg_end = bar_end.min(end);
            let len = seg_end - seg;
            let (cc, bc) = (opts.chord_channel, opts.bass_channel);
            match opts.pattern {
                Pattern::Block => {
                    w.note(bass_track, bc, bass_note(&ev.chord, false), seg, len, 0.75);
                    for &n in &voice {
                        w.note(comp_track, cc, n, seg, len, 0.6);
                    }
                }
                Pattern::Arpeggio => {
                    w.note(bass_track, bc, bass_note(&ev.chord, false), seg, len, 0.7);
                    let mut up: Vec<u8> = voice.clone();
                    let top = up.last().copied().unwrap_or(60).saturating_add(12);
                    up.push(top);
                    let mut cycle: Vec<u8> = up.clone();
                    cycle.extend(up.iter().rev().skip(1).take(up.len().saturating_sub(2)));
                    let mut t = seg;
                    let mut i = 0;
                    while t < seg_end {
                        let n = cycle[i % cycle.len()];
                        w.note(comp_track, cc, n, t, eighth.min(seg_end - t) * 2, 0.5);
                        t += eighth;
                        i += 1;
                    }
                }
                Pattern::Strum => {
                    // Bass on each beat pair; strums on the eighth grid: D . D U . U D U
                    let grid: &[(u64, bool, f32)] = &[
                        (0, true, 0.75),
                        (2, true, 0.6),
                        (3, false, 0.45),
                        (5, false, 0.5),
                        (6, true, 0.6),
                        (7, false, 0.45),
                    ];
                    let cell = 4 * q; // pattern spans one 4/4 bar of eighths
                    let mut t0 = seg - (seg % beat);
                    let mut b = 0;
                    while t0 < seg_end {
                        if t0 >= seg {
                            w.note(
                                bass_track,
                                bc,
                                bass_note(&ev.chord, b % 2 == 1),
                                t0,
                                beat.min(seg_end - t0),
                                0.7,
                            );
                        }
                        t0 += beat * 2;
                        b += 1;
                    }
                    let start = seg - (seg % cell);
                    for &(pos, down, vel) in grid {
                        let mut t = start + pos * eighth;
                        while t < seg_end {
                            if t >= seg {
                                let order: Vec<u8> = if down {
                                    voice.clone()
                                } else {
                                    voice.iter().rev().copied().collect()
                                };
                                for (k, &n) in order.iter().enumerate() {
                                    let stagger = (k as u64) * q / 48; // ~10 ms per string
                                    w.note(
                                        comp_track,
                                        cc,
                                        n,
                                        t + stagger,
                                        eighth.min(seg_end - t),
                                        vel,
                                    );
                                }
                            }
                            t += cell;
                        }
                    }
                }
                Pattern::Baiao => {
                    // Cell of two quarter notes: bass root (dotted 8th), fifth (16th), root.
                    let cell = 2 * q;
                    let s16 = q / 4;
                    let mut t = seg - (seg % cell);
                    while t < seg_end {
                        let hits = [
                            (0, bass_note(&ev.chord, false), 3 * s16, 0.8),
                            (3 * s16, bass_note(&ev.chord, true), s16, 0.55),
                            (q, bass_note(&ev.chord, false), q, 0.7),
                        ];
                        for (off, key, l, v) in hits {
                            if t + off >= seg && t + off < seg_end {
                                w.note(bass_track, bc, key, t + off, l, v);
                            }
                        }
                        for off in [eighth, q + eighth] {
                            if t + off >= seg && t + off < seg_end {
                                for &n in &voice {
                                    w.note(comp_track, cc, n, t + off, s16 * 3 / 2, 0.55);
                                }
                            }
                        }
                        t += cell;
                    }
                }
            }
            seg = seg_end;
        }
    }

    let tracks = vec![
        TrackInfo {
            name: "Acompanhamento".into(),
            channel: opts.chord_channel,
            program: opts.program,
            note_count: 0,
        },
        TrackInfo {
            name: "Baixo".into(),
            channel: opts.bass_channel,
            program: opts.program,
            note_count: 0,
        },
    ];
    (w.events, tracks)
}

/// A complete song made only of accompaniment (chord charts).
pub fn chart_song(chords: &[ChordEvent], opts: &Options, bpm: f64) -> Song {
    let (events, tracks) = generate(chords, opts, 0);
    let end = chords.last().map_or(0, |c| c.tick + c.ticks);
    Song::assemble(
        opts.ppq,
        events,
        tracks,
        vec![TempoChange {
            tick: 0,
            us_per_quarter: (60_000_000.0 / bpm.clamp(20.0, 400.0)) as u32,
        }],
        vec![MeterChange {
            tick: 0,
            numerator: opts.meter.0,
            denominator: opts.meter.1,
        }],
        end,
    )
}

/// Adds accompaniment tracks to an existing song (lead sheets).
pub fn with_accompaniment(song: &Song, chords: &[ChordEvent], opts: &Options) -> Song {
    let (extra, tracks) = generate(chords, opts, song.tracks.len() as u8);
    let mut events = song.events.clone();
    events.extend(extra);
    let mut all = song.tracks.clone();
    all.extend(tracks);
    Song::assemble(
        song.ppq,
        events,
        all,
        song.tempo_map.clone(),
        song.meters.clone(),
        song.end_tick,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use musiquinhas_core::chord::parse;

    fn prog(symbols: &[&str], ticks: u64) -> Vec<ChordEvent> {
        symbols
            .iter()
            .enumerate()
            .map(|(i, s)| ChordEvent {
                tick: i as u64 * ticks,
                ticks,
                chord: parse(s).unwrap(),
            })
            .collect()
    }

    fn opts(pattern: Pattern, meter: (u8, u8)) -> Options {
        Options {
            pattern,
            program: 0,
            ppq: 480,
            meter,
            chord_channel: 0,
            bass_channel: 1,
            level: 1.0,
        }
    }

    fn ons(events: &[SongEvent], channel: u8) -> Vec<(u64, u8)> {
        let mut v: Vec<_> = events
            .iter()
            .filter_map(|e| match e.kind {
                SongEventKind::NoteOn { key, .. } if e.channel == channel => Some((e.tick, key)),
                _ => None,
            })
            .collect();
        v.sort_unstable();
        v
    }

    #[test]
    fn voicings_are_in_range_and_lead_smoothly() {
        let c = voicing(&parse("C").unwrap(), None);
        assert_eq!(c.iter().map(|n| n % 12).collect::<Vec<_>>().len(), 3);
        assert!(c.iter().all(|n| (52..=72).contains(&i32::from(*n))));
        let f = voicing(&parse("F").unwrap(), Some(&c));
        // Smooth: the F triad stays within a few semitones of the C voicing's center.
        let center = |v: &[u8]| v.iter().map(|n| f32::from(*n)).sum::<f32>() / v.len() as f32;
        assert!((center(&f) - center(&c)).abs() <= 5.0, "{c:?} → {f:?}");
        assert!(voicing(&parse("B7(b9)").unwrap(), None).len() <= 4);
    }

    #[test]
    fn block_pattern_hits_every_bar() {
        // Two chords, 2 bars each in 4/4.
        let (ev, tracks) = generate(
            &prog(&["C", "G7"], 2 * 1920),
            &opts(Pattern::Block, (4, 4)),
            0,
        );
        assert_eq!(tracks.len(), 2);
        let bass = ons(&ev, 1);
        assert_eq!(
            bass.iter().map(|b| b.0).collect::<Vec<_>>(),
            vec![0, 1920, 3840, 5760]
        );
        assert_eq!(bass[0].1 % 12, 0);
        assert_eq!(bass[2].1 % 12, 7);
        assert_eq!(ons(&ev, 0).iter().filter(|o| o.0 == 0).count(), 3);
    }

    #[test]
    fn baiao_bass_rhythm() {
        let (ev, _) = generate(&prog(&["C"], 960), &opts(Pattern::Baiao, (2, 4)), 0);
        let bass = ons(&ev, 1);
        // dotted eighth, sixteenth, quarter: ticks 0, 360, 480; root–fifth–root.
        assert_eq!(
            bass.iter().map(|b| b.0).collect::<Vec<_>>(),
            vec![0, 360, 480]
        );
        assert_eq!(
            bass.iter().map(|b| b.1 % 12).collect::<Vec<_>>(),
            vec![0, 7, 0]
        );
        let stabs: Vec<u64> = ons(&ev, 0).iter().map(|o| o.0).collect();
        assert!(stabs.contains(&240) && stabs.contains(&720));
    }

    #[test]
    fn strum_and_arpeggio_fill_the_bar() {
        for p in [Pattern::Strum, Pattern::Arpeggio] {
            let (ev, _) = generate(&prog(&["Am"], 1920), &opts(p, (4, 4)), 0);
            let comp = ons(&ev, 0);
            assert!(comp.len() >= 6, "{p:?}: {}", comp.len());
            assert!(comp.iter().all(|c| c.0 < 1920 + 100));
        }
    }

    #[test]
    fn chart_song_and_merge() {
        let s = chart_song(
            &prog(&["C", "F", "G7", "C"], 1920),
            &opts(Pattern::Block, (4, 4)),
            90.0,
        );
        assert_eq!(s.end_tick, 4 * 1920);
        assert!((s.bpm_at(0.0) - 90.0).abs() < 0.01);
        assert_eq!(s.clicks.len(), 16);
        let merged = with_accompaniment(
            &s,
            &prog(&["C"], 1920),
            &Options {
                chord_channel: 10,
                bass_channel: 11,
                ..opts(Pattern::Block, (4, 4))
            },
        );
        assert_eq!(merged.tracks.len(), 4);
        assert!(merged
            .events
            .iter()
            .any(|e| e.track == 3 && e.channel == 11));
    }
}
