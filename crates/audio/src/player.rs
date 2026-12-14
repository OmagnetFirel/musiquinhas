//! Real-time sequencer. Everything in [`Player::render`] and [`Player::handle`] runs on the
//! audio thread: no allocation, no locks, no I/O. Songs and synths arrive pre-built inside
//! `Box`es and old ones are handed back through the garbage queue to be dropped elsewhere.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use crate::preview::{Preview, PREVIEW_CHANNEL};

use crate::song::{beat_ticks, Song, SongEventKind, DRUM_CHANNEL};
use crate::timing::clamp_speed;

/// Synth abstraction so the sequencer can be tested without audio hardware.
pub trait SynthSink: Send {
    fn note_on(&mut self, channel: u8, key: u8, velocity: u8);
    fn note_off(&mut self, channel: u8, key: u8);
    fn program(&mut self, channel: u8, program: u8);
    fn control(&mut self, channel: u8, controller: u8, value: u8);
    fn pitch_bend(&mut self, channel: u8, value: u16);
    /// Silences everything immediately (used on seek/stop/load).
    fn all_notes_off(&mut self);
    fn render(&mut self, left: &mut [f32], right: &mut [f32]);
}

impl SynthSink for rustysynth::Synthesizer {
    fn note_on(&mut self, channel: u8, key: u8, velocity: u8) {
        self.note_on(i32::from(channel), i32::from(key), i32::from(velocity));
    }
    fn note_off(&mut self, channel: u8, key: u8) {
        self.note_off(i32::from(channel), i32::from(key));
    }
    fn program(&mut self, channel: u8, program: u8) {
        self.process_midi_message(i32::from(channel), 0xC0, i32::from(program), 0);
    }
    fn control(&mut self, channel: u8, controller: u8, value: u8) {
        self.process_midi_message(
            i32::from(channel),
            0xB0,
            i32::from(controller),
            i32::from(value),
        );
    }
    fn pitch_bend(&mut self, channel: u8, value: u16) {
        self.process_midi_message(
            i32::from(channel),
            0xE0,
            i32::from(value & 0x7F),
            i32::from(value >> 7),
        );
    }
    fn all_notes_off(&mut self) {
        self.note_off_all(true);
    }
    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        rustysynth::Synthesizer::render(self, left, right);
    }
}

pub const MAX_TRACKS: usize = 32;
/// Events are dispatched at this granularity (≈1.3 ms at 48 kHz).
pub const BLOCK: usize = 64;
const NO_NOTE: u8 = u8::MAX;
const CLICK_ACCENT: u8 = 76; // GM Hi Wood Block
const CLICK_NORMAL: u8 = 77; // GM Low Wood Block

pub enum Command<S> {
    SetSynth(Box<S>),
    Load(Box<Song>),
    Play,
    /// Plays from the current position without a count-in (practice resuming after
    /// waiting for the musician).
    Resume,
    Pause,
    /// Pause and go back to the start (or loop start).
    Stop,
    Seek(f64),
    SetSpeed(f64),
    SetTranspose(i8),
    /// Overrides the GM program of a track. Takes effect on the next notes, so notes
    /// already sounding keep ringing (no cut).
    SetProgram {
        track: u8,
        program: u8,
    },
    SetMute {
        track: u8,
        muted: bool,
    },
    SetSolo {
        track: u8,
        solo: bool,
    },
    /// Loop region in ticks (start, end); `None` disables looping.
    SetLoop(Option<(u64, u64)>),
    SetMetronome(bool),
    SetCountIn(bool),
    /// Plays a short example on [`PREVIEW_CHANNEL`], pausing the song.
    Preview(Box<Preview>),
    StopPreview,
}

/// Values read by other threads (UI position updates).
#[derive(Default)]
pub struct Shared {
    pub position_bits: AtomicU64,
    pub bpm_bits: AtomicU64,
    pub playing: AtomicBool,
    pub counting_in: AtomicBool,
    pub synth_ready: AtomicBool,
    /// Bumped whenever playback reaches the end on its own.
    pub ended_seq: AtomicU64,
}

impl Shared {
    pub fn position(&self) -> f64 {
        f64::from_bits(self.position_bits.load(Ordering::Relaxed))
    }
    pub fn bpm(&self) -> f64 {
        f64::from_bits(self.bpm_bits.load(Ordering::Relaxed))
    }
}

/// Anything the audio thread must not drop itself.
pub enum Garbage<S> {
    Song(Box<Song>),
    Synth(Box<S>),
    Preview(Box<Preview>),
}

pub struct Player<S: SynthSink> {
    synth: Option<Box<S>>,
    song: Option<Box<Song>>,
    sample_rate: f64,
    shared: Arc<Shared>,

    playing: bool,
    /// Current position in ticks. Negative while counting in.
    pos: f64,
    next_event: usize,
    next_click: usize,
    speed: f64,
    transpose: i8,
    loop_region: Option<(u64, u64)>,
    metronome: bool,
    count_in: bool,
    /// Count-in region `[start, 0)` relative to `count_in_origin`.
    count_in_origin: f64,
    count_in_beat: f64,
    count_in_len: f64,
    count_in_next: f64,
    click_sounding: Option<u8>,

    program_override: [Option<u8>; MAX_TRACKS],
    muted: [bool; MAX_TRACKS],
    solo: [bool; MAX_TRACKS],
    /// Sounding (transposed) key per channel/written key, so NoteOff always matches.
    sounding: [[u8; 128]; 16],

    preview: Option<Box<Preview>>,
    preview_next: usize,
    /// Frames rendered since the preview started.
    preview_frames: u64,
    preview_sounding: [bool; 128],
}

impl<S: SynthSink> Player<S> {
    pub fn new(sample_rate: u32, shared: Arc<Shared>) -> Self {
        shared.bpm_bits.store(120f64.to_bits(), Ordering::Relaxed);
        Self {
            synth: None,
            song: None,
            sample_rate: f64::from(sample_rate.max(1)),
            shared,
            playing: false,
            pos: 0.0,
            next_event: 0,
            next_click: 0,
            speed: 1.0,
            transpose: 0,
            loop_region: None,
            metronome: false,
            count_in: false,
            count_in_origin: 0.0,
            count_in_beat: 0.0,
            count_in_len: 0.0,
            count_in_next: 0.0,
            click_sounding: None,
            program_override: [None; MAX_TRACKS],
            muted: [false; MAX_TRACKS],
            solo: [false; MAX_TRACKS],
            sounding: [[NO_NOTE; 128]; 16],
            preview: None,
            preview_next: 0,
            preview_frames: 0,
            preview_sounding: [false; 128],
        }
    }

    pub fn position(&self) -> f64 {
        self.pos
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Applies one command. Returns something to be dropped off the audio thread, if any.
    pub fn handle(&mut self, cmd: Command<S>) -> Option<Garbage<S>> {
        match cmd {
            Command::SetSynth(mut s) => {
                if let Some(song) = &self.song {
                    for (i, t) in song.tracks.iter().enumerate() {
                        let p = self.program_override.get(i).copied().flatten();
                        s.program(t.channel, p.unwrap_or(t.program));
                    }
                }
                if let Some(p) = &self.preview {
                    s.program(PREVIEW_CHANNEL, p.program);
                }
                self.preview_sounding = [false; 128];
                let old = self.synth.replace(s);
                self.shared.synth_ready.store(true, Ordering::Relaxed);
                self.reset_sounding();
                return old.map(Garbage::Synth);
            }
            Command::Load(song) => {
                self.silence();
                self.playing = false;
                self.loop_region = None;
                self.program_override = [None; MAX_TRACKS];
                self.muted = [false; MAX_TRACKS];
                self.solo = [false; MAX_TRACKS];
                if let Some(synth) = self.synth.as_deref_mut() {
                    for c in 0..16 {
                        synth.control(c, 121, 0); // reset all controllers
                    }
                    for t in &song.tracks {
                        synth.program(t.channel, t.program);
                    }
                }
                let old = self.song.replace(song);
                self.seek_to(0.0);
                return old.map(Garbage::Song);
            }
            Command::Play => {
                self.stop_preview_notes();
                self.preview_next = usize::MAX;
                self.play(self.count_in);
            }
            Command::Resume => {
                self.stop_preview_notes();
                self.preview_next = usize::MAX;
                self.play(false);
            }
            Command::Pause => {
                self.playing = false;
                self.silence();
                if self.pos < 0.0 {
                    self.seek_to(self.count_in_origin);
                }
            }
            Command::Stop => {
                self.playing = false;
                self.silence();
                let start = self.loop_region.map_or(0.0, |(a, _)| a as f64);
                self.seek_to(start);
            }
            Command::Seek(t) => {
                let was = self.playing;
                self.silence();
                self.seek_to(t);
                if was {
                    // Keep playing from the new spot without a new count-in.
                    self.playing = true;
                }
            }
            Command::SetSpeed(s) => self.speed = clamp_speed(s),
            Command::SetTranspose(t) => self.transpose = t.clamp(-24, 24),
            Command::SetProgram { track, program } => {
                let i = usize::from(track);
                if i < MAX_TRACKS {
                    self.program_override[i] = Some(program & 0x7F);
                    if let (Some(song), Some(synth)) = (&self.song, self.synth.as_deref_mut()) {
                        if let Some(t) = song.tracks.get(i) {
                            synth.program(t.channel, program & 0x7F);
                        }
                    }
                }
            }
            Command::SetMute { track, muted } => {
                if let Some(m) = self.muted.get_mut(usize::from(track)) {
                    *m = muted;
                    self.release_inaudible_tracks();
                }
            }
            Command::SetSolo { track, solo } => {
                if let Some(s) = self.solo.get_mut(usize::from(track)) {
                    *s = solo;
                    self.release_inaudible_tracks();
                }
            }
            Command::SetLoop(region) => {
                self.loop_region = region.filter(|(a, b)| b > a);
            }
            Command::SetMetronome(on) => self.metronome = on,
            Command::SetCountIn(on) => self.count_in = on,
            Command::Preview(p) => {
                if self.playing {
                    self.playing = false;
                    self.silence();
                    if self.pos < 0.0 {
                        self.seek_to(self.count_in_origin);
                    }
                }
                self.stop_preview_notes();
                if let Some(s) = self.synth.as_deref_mut() {
                    s.program(PREVIEW_CHANNEL, p.program);
                }
                self.preview_next = 0;
                self.preview_frames = 0;
                return self.preview.replace(p).map(Garbage::Preview);
            }
            Command::StopPreview => {
                self.stop_preview_notes();
                self.preview_next = usize::MAX;
            }
        }
        None
    }

    fn stop_preview_notes(&mut self) {
        if let Some(s) = self.synth.as_deref_mut() {
            for (k, on) in self.preview_sounding.iter_mut().enumerate() {
                if std::mem::take(on) {
                    s.note_off(PREVIEW_CHANNEL, k as u8);
                }
            }
        }
    }

    /// Sends the preview events due within the next `frames`.
    fn dispatch_preview(&mut self, frames: usize) {
        let Some(p) = self.preview.as_deref() else {
            return;
        };
        if self.preview_next >= p.events.len() {
            return;
        }
        let until_ms =
            ((self.preview_frames + frames as u64) as f64 * 1000.0 / self.sample_rate) as u32;
        while let Some(e) = p.events.get(self.preview_next) {
            if e.ms > until_ms {
                break;
            }
            self.preview_next += 1;
            if let Some(s) = self.synth.as_deref_mut() {
                let k = usize::from(e.key);
                if e.on {
                    if self.preview_sounding[k] {
                        s.note_off(PREVIEW_CHANNEL, e.key);
                    }
                    s.note_on(PREVIEW_CHANNEL, e.key, e.velocity);
                    self.preview_sounding[k] = true;
                } else if std::mem::take(&mut self.preview_sounding[k]) {
                    s.note_off(PREVIEW_CHANNEL, e.key);
                }
            }
        }
        self.preview_frames += frames as u64;
    }

    fn play(&mut self, count_in: bool) {
        let Some(end) = self.song.as_ref().map(|s| s.end_tick) else {
            return;
        };
        if self.playing {
            return;
        }
        if self.pos >= end as f64 {
            self.seek_to(0.0);
        }
        if let (true, Some(song)) = (count_in && self.pos >= 0.0, self.song.as_deref()) {
            let meter = song.meter_at(self.pos);
            let beat = beat_ticks(meter, song.ppq) as f64;
            let beats = if meter.denominator == 8 && meter.numerator % 3 == 0 && meter.numerator > 3
            {
                f64::from(meter.numerator / 3)
            } else {
                f64::from(meter.numerator)
            };
            self.count_in_origin = self.pos;
            self.count_in_beat = beat;
            self.count_in_len = beat * beats;
            self.count_in_next = -self.count_in_len;
            self.pos = self.count_in_next;
            self.shared.counting_in.store(true, Ordering::Relaxed);
        }
        self.playing = true;
    }

    fn seek_to(&mut self, tick: f64) {
        let Some(song) = &self.song else {
            self.pos = 0.0;
            return;
        };
        let t = tick.clamp(0.0, song.end_tick as f64);
        self.pos = t;
        self.next_event = song.events.partition_point(|e| (e.tick as f64) < t);
        self.next_click = song.clicks.partition_point(|c| (c.tick as f64) < t);
        self.shared.counting_in.store(false, Ordering::Relaxed);
        self.publish();
    }

    fn reset_sounding(&mut self) {
        self.sounding = [[NO_NOTE; 128]; 16];
    }

    fn silence(&mut self) {
        if let Some(s) = self.synth.as_deref_mut() {
            s.all_notes_off();
        }
        self.click_sounding = None;
        self.reset_sounding();
    }

    /// Releases notes on tracks that just became inaudible (mute/solo changes).
    fn release_inaudible_tracks(&mut self) {
        let Some(song) = &self.song else { return };
        let Some(synth) = self.synth.as_deref_mut() else {
            return;
        };
        let any_solo = self.solo.iter().any(|s| *s);
        for (i, t) in song.tracks.iter().enumerate().take(MAX_TRACKS) {
            let audible = !self.muted[i] && (!any_solo || self.solo[i]);
            if !audible {
                let ch = usize::from(t.channel & 0x0F);
                for slot in self.sounding[ch].iter_mut() {
                    if *slot != NO_NOTE {
                        synth.note_off(t.channel, *slot);
                        *slot = NO_NOTE;
                    }
                }
            }
        }
    }

    fn publish(&self) {
        let pos = if self.pos < 0.0 {
            self.count_in_origin
        } else {
            self.pos
        };
        self.shared
            .position_bits
            .store(pos.to_bits(), Ordering::Relaxed);
        self.shared.playing.store(self.playing, Ordering::Relaxed);
        if let Some(song) = &self.song {
            let bpm = song.bpm_at(pos.max(0.0)) * self.speed;
            self.shared.bpm_bits.store(bpm.to_bits(), Ordering::Relaxed);
        }
    }

    fn click(&mut self, downbeat: bool) {
        let Some(synth) = self.synth.as_deref_mut() else {
            return;
        };
        if let Some(k) = self.click_sounding.take() {
            synth.note_off(DRUM_CHANNEL, k);
        }
        let key = if downbeat { CLICK_ACCENT } else { CLICK_NORMAL };
        synth.note_on(DRUM_CHANNEL, key, if downbeat { 127 } else { 96 });
        self.click_sounding = Some(key);
    }

    /// Dispatches everything due at the current position (start of a block).
    fn dispatch(&mut self) {
        // Count-in clicks (negative positions).
        if self.pos < 0.0 {
            if self.count_in_next <= self.pos + 1e-9 && self.count_in_next < 0.0 {
                let downbeat = (self.count_in_next + self.count_in_len).abs() < 1e-6;
                self.click(downbeat);
                self.count_in_next += self.count_in_beat;
            }
            return;
        }

        let Some(song) = self.song.as_deref() else {
            return;
        };
        let pos = self.pos;

        while let Some(c) = song.clicks.get(self.next_click) {
            if (c.tick as f64) > pos {
                break;
            }
            let downbeat = c.downbeat;
            self.next_click += 1;
            if self.metronome {
                // `click` needs &mut self; song is borrowed, so inline the synth calls.
                if let Some(synth) = self.synth.as_deref_mut() {
                    if let Some(k) = self.click_sounding.take() {
                        synth.note_off(DRUM_CHANNEL, k);
                    }
                    let key = if downbeat { CLICK_ACCENT } else { CLICK_NORMAL };
                    synth.note_on(DRUM_CHANNEL, key, if downbeat { 127 } else { 96 });
                    self.click_sounding = Some(key);
                }
            }
        }

        let any_solo = self.solo.iter().any(|s| *s);
        while let Some(e) = song.events.get(self.next_event) {
            if (e.tick as f64) > pos {
                break;
            }
            self.next_event += 1;
            let Some(synth) = self.synth.as_deref_mut() else {
                continue;
            };
            let ti = usize::from(e.track);
            let audible = ti >= MAX_TRACKS || (!self.muted[ti] && (!any_solo || self.solo[ti]));
            let ch = usize::from(e.channel & 0x0F);
            match e.kind {
                SongEventKind::NoteOn { key, velocity } => {
                    if !audible {
                        continue;
                    }
                    let shift = if e.channel == DRUM_CHANNEL {
                        0
                    } else {
                        i16::from(self.transpose)
                    };
                    let k = i16::from(key) + shift;
                    if !(0..=127).contains(&k) {
                        continue;
                    }
                    let k = k as u8;
                    let prev = self.sounding[ch][usize::from(key & 0x7F)];
                    if prev != NO_NOTE {
                        synth.note_off(e.channel, prev);
                    }
                    self.sounding[ch][usize::from(key & 0x7F)] = k;
                    synth.note_on(e.channel, k, velocity);
                }
                SongEventKind::NoteOff { key } => {
                    let slot = &mut self.sounding[ch][usize::from(key & 0x7F)];
                    if *slot != NO_NOTE {
                        synth.note_off(e.channel, *slot);
                        *slot = NO_NOTE;
                    }
                }
                SongEventKind::Program(p) => {
                    let p = self
                        .program_override
                        .get(ti)
                        .copied()
                        .flatten()
                        .unwrap_or(p);
                    synth.program(e.channel, p);
                }
                SongEventKind::Control { controller, value } => {
                    synth.control(e.channel, controller, value);
                }
                SongEventKind::PitchBend(v) => synth.pitch_bend(e.channel, v),
            }
        }
    }

    fn ticks_per_frame(&self) -> f64 {
        let Some(song) = self.song.as_deref() else {
            return 0.0;
        };
        let at = if self.pos < 0.0 {
            self.count_in_origin
        } else {
            self.pos
        };
        song.bpm_at(at) * self.speed * f64::from(song.ppq) / 60.0 / self.sample_rate
    }

    /// Renders `left.len()` frames. Both slices must have the same length.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        let mut done = 0;
        while done < frames {
            let n = BLOCK.min(frames - done);
            if self.playing {
                self.dispatch();
            }
            self.dispatch_preview(n);
            match self.synth.as_deref_mut() {
                Some(s) => s.render(&mut left[done..done + n], &mut right[done..done + n]),
                None => {
                    left[done..done + n].fill(0.0);
                    right[done..done + n].fill(0.0);
                }
            }
            if self.playing {
                self.advance(n);
            }
            done += n;
        }
        self.publish();
    }

    fn advance(&mut self, frames: usize) {
        let was_counting = self.pos < 0.0;
        self.pos += self.ticks_per_frame() * frames as f64;

        if was_counting {
            if self.pos >= 0.0 {
                // Count-in finished: jump to where the user pressed play.
                let origin = self.count_in_origin;
                self.seek_to(origin);
                self.playing = true;
            }
            return;
        }

        let Some(song) = self.song.as_deref() else {
            return;
        };
        if let Some((a, b)) = self.loop_region {
            if self.pos >= b as f64 {
                self.silence();
                self.seek_to(a as f64);
                self.playing = true;
                return;
            }
        }
        let end = song.end_tick as f64;
        if self.pos >= end {
            // Let the final NoteOffs fire, then stop.
            self.dispatch();
            self.playing = false;
            self.silence();
            self.pos = end;
            self.shared.ended_seq.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::midi::{MidiEvent, MidiFile, Track};

    #[derive(Debug, Clone, PartialEq)]
    pub(crate) enum Msg {
        On(u8, u8),
        Off(u8, u8),
        Program(u8, u8),
        AllOff,
    }

    #[derive(Default)]
    pub(crate) struct Mock {
        pub log: Vec<Msg>,
    }

    impl SynthSink for Mock {
        fn note_on(&mut self, c: u8, k: u8, _v: u8) {
            self.log.push(Msg::On(c, k));
        }
        fn note_off(&mut self, c: u8, k: u8) {
            self.log.push(Msg::Off(c, k));
        }
        fn program(&mut self, c: u8, p: u8) {
            self.log.push(Msg::Program(c, p));
        }
        fn control(&mut self, _c: u8, _cc: u8, _v: u8) {}
        fn pitch_bend(&mut self, _c: u8, _v: u16) {}
        fn all_notes_off(&mut self) {
            self.log.push(Msg::AllOff);
        }
        fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
            l.fill(0.0);
            r.fill(0.0);
        }
    }

    const SR: u32 = 48_000;

    /// Two tracks at 120 bpm, ppq 480: quarter = 0.5 s = 24 000 frames.
    /// Track 0 (ch 0): C4 for 1 quarter, D4 on beat 2 for 3 quarters (4/4, one bar).
    /// Track 1 (ch 1): C3 whole note.
    fn song() -> Box<Song> {
        let n = |c, k| MidiEvent::NoteOn {
            channel: c,
            key: k,
            velocity: 100,
        };
        let f = |c, k| MidiEvent::NoteOff { channel: c, key: k };
        Box::new(Song::from_midi(&MidiFile {
            ppq: 480,
            tracks: vec![
                Track {
                    name: Some("Melodia".into()),
                    events: vec![
                        (
                            0,
                            MidiEvent::Program {
                                channel: 0,
                                program: 73,
                            },
                        ),
                        (0, n(0, 60)),
                        (480, f(0, 60)),
                        (480, n(0, 62)),
                        (1920, f(0, 62)),
                    ],
                },
                Track {
                    name: Some("Baixo".into()),
                    events: vec![(0, n(1, 48)), (1920, f(1, 48))],
                },
            ],
        }))
    }

    fn player() -> Player<Mock> {
        let mut p = Player::new(SR, Arc::new(Shared::default()));
        p.handle(Command::SetSynth(Box::new(Mock::default())));
        p.handle(Command::Load(song()));
        p.synth.as_mut().unwrap().log.clear();
        p
    }

    fn run(p: &mut Player<Mock>, frames: usize) {
        let mut l = vec![0.0; frames];
        let mut r = vec![0.0; frames];
        p.render(&mut l, &mut r);
    }

    fn log_all(p: &mut Player<Mock>) -> Vec<Msg> {
        std::mem::take(&mut p.synth.as_mut().unwrap().log)
    }

    /// Log without program changes (the song itself sends one at tick 0).
    fn log(p: &mut Player<Mock>) -> Vec<Msg> {
        log_all(p)
            .into_iter()
            .filter(|m| !matches!(m, Msg::Program(..)))
            .collect()
    }

    #[test]
    fn plays_notes_in_time_and_ends() {
        let mut p = player();
        p.handle(Command::Play);
        run(&mut p, 1024);
        assert_eq!(log(&mut p), vec![Msg::On(0, 60), Msg::On(1, 48)]);
        // ~one quarter later the melody moves to D4.
        run(&mut p, 24_000);
        assert_eq!(log(&mut p), vec![Msg::Off(0, 60), Msg::On(0, 62)]);
        assert!((p.position() - 480.0 - 1024.0 * 480.0 / 24_000.0).abs() < 2.0);
        // Finish the bar: everything stops.
        run(&mut p, 80_000);
        let l = log(&mut p);
        assert!(l.contains(&Msg::Off(0, 62)) && l.contains(&Msg::Off(1, 48)));
        assert!(!p.is_playing());
        assert_eq!(p.shared.ended_seq.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn half_speed_takes_twice_as_long() {
        let mut p = player();
        p.handle(Command::SetSpeed(0.5));
        p.handle(Command::Play);
        run(&mut p, 24_000);
        assert!((p.position() - 240.0).abs() < 1.0, "pos = {}", p.position());
        assert!((p.shared.bpm() - 60.0).abs() < 1e-9);
    }

    #[test]
    fn transpose_shifts_keys_and_note_off_matches_note_on() {
        let mut p = player();
        p.handle(Command::SetTranspose(2));
        p.handle(Command::Play);
        run(&mut p, 64);
        // Changing transposition mid-note must not leave the old note hanging.
        p.handle(Command::SetTranspose(-5));
        run(&mut p, 24_200);
        assert_eq!(
            log(&mut p),
            vec![
                Msg::On(0, 62),
                Msg::On(1, 50),
                Msg::Off(0, 62),
                Msg::On(0, 57)
            ]
        );
    }

    #[test]
    fn instrument_change_does_not_cut_sounding_notes() {
        let mut p = player();
        p.handle(Command::Play);
        run(&mut p, 1024);
        log(&mut p);
        p.handle(Command::SetProgram {
            track: 1,
            program: 32,
        });
        run(&mut p, 1024);
        let l = log_all(&mut p);
        assert_eq!(
            l,
            vec![Msg::Program(1, 32)],
            "no note-off / all-off on program change"
        );
        assert!(p.is_playing());
    }

    #[test]
    fn program_override_survives_song_program_events() {
        let mut p = player();
        p.handle(Command::SetProgram {
            track: 0,
            program: 40,
        });
        log_all(&mut p);
        p.handle(Command::Play);
        run(&mut p, 64);
        assert_eq!(log_all(&mut p)[0], Msg::Program(0, 40));
    }

    #[test]
    fn mute_and_solo() {
        let mut p = player();
        p.handle(Command::SetSolo {
            track: 0,
            solo: true,
        });
        p.handle(Command::Play);
        run(&mut p, 64);
        assert_eq!(log(&mut p), vec![Msg::On(0, 60)]);
        // Muting the soloed track releases its sounding note.
        p.handle(Command::SetMute {
            track: 0,
            muted: true,
        });
        assert_eq!(log(&mut p), vec![Msg::Off(0, 60)]);
    }

    #[test]
    fn loop_jumps_back_to_a() {
        let mut p = player();
        p.handle(Command::SetLoop(Some((480, 960))));
        p.handle(Command::Seek(480.0));
        p.handle(Command::Play);
        // 1.5 quarters later we must be back inside [480, 960).
        run(&mut p, 36_000);
        let pos = p.position();
        assert!((480.0..960.0).contains(&pos), "pos = {pos}");
        assert!(p.is_playing());
    }

    #[test]
    fn resume_skips_the_count_in() {
        let mut p = player();
        p.handle(Command::SetCountIn(true));
        p.handle(Command::Seek(480.0));
        p.handle(Command::Resume);
        assert!((p.position() - 480.0).abs() < 1e-9, "no count-in bar");
        assert!(!p.shared.counting_in.load(Ordering::Relaxed));
    }

    #[test]
    fn count_in_plays_one_bar_of_clicks_before_music() {
        let mut p = player();
        p.handle(Command::SetCountIn(true));
        p.handle(Command::Play);
        assert!(p.position() < 0.0);
        // One 4/4 bar at 120 bpm = 2 s = 96 000 frames of clicks, no notes.
        run(&mut p, 95_000);
        let l = log(&mut p);
        let clicks = l.iter().filter(|m| matches!(m, Msg::On(9, _))).count();
        assert_eq!(clicks, 4);
        assert!(
            matches!(l[0], Msg::On(9, 76)),
            "first count-in click is accented"
        );
        assert!(!l.iter().any(|m| matches!(m, Msg::On(0, _) | Msg::On(1, _))));
        run(&mut p, 2_000);
        let l = log(&mut p);
        assert!(
            l.contains(&Msg::On(0, 60)),
            "music starts right after the count-in: {l:?}"
        );
    }

    #[test]
    fn metronome_clicks_on_each_beat() {
        let mut p = player();
        p.handle(Command::SetMetronome(true));
        p.handle(Command::Play);
        run(&mut p, 24_000 * 4 - 100);
        let l = log(&mut p);
        let keys: Vec<u8> = l
            .iter()
            .filter_map(|m| match m {
                Msg::On(9, k) => Some(*k),
                _ => None,
            })
            .collect();
        assert_eq!(keys, vec![76, 77, 77, 77]);
    }

    #[test]
    fn seek_silences_and_repositions() {
        let mut p = player();
        p.handle(Command::Play);
        run(&mut p, 64);
        log(&mut p);
        p.handle(Command::Seek(1000.0));
        assert_eq!(log(&mut p), vec![Msg::AllOff]);
        assert!((p.position() - 1000.0).abs() < 1e-9);
        assert!(p.is_playing());
    }

    #[test]
    fn preview_plays_on_its_own_channel_and_pauses_the_song() {
        use crate::preview::{Preview, PreviewNote, PREVIEW_CHANNEL as PC};
        let mut p = player();
        p.handle(Command::Play);
        run(&mut p, 1000);
        assert!(p.is_playing());
        let notes = [
            PreviewNote {
                start_ms: 0,
                dur_ms: 250,
                key: 64,
                velocity: 90,
            },
            PreviewNote {
                start_ms: 250,
                dur_ms: 250,
                key: 67,
                velocity: 90,
            },
        ];
        p.synth.as_mut().unwrap().log.clear();
        assert!(p
            .handle(Command::Preview(Box::new(Preview::new(&notes, 0))))
            .is_none());
        assert!(!p.is_playing(), "the song pauses");
        run(&mut p, 6_000); // 125 ms
        assert!(log(&mut p).contains(&Msg::On(PC, 64)));
        run(&mut p, 12_000); // 375 ms
        let l = log(&mut p);
        assert!(l.contains(&Msg::Off(PC, 64)) && l.contains(&Msg::On(PC, 67)));
        assert!(
            l.iter().all(|m| !matches!(m, Msg::On(0 | 1, _))),
            "song stays paused"
        );

        // A new preview replaces the old one (returned as garbage); Play stops it.
        let g = p.handle(Command::Preview(Box::new(Preview::new(&notes, 0))));
        assert!(matches!(g, Some(Garbage::Preview(_))));
        run(&mut p, 1000);
        log(&mut p);
        p.handle(Command::Play);
        let l = log(&mut p);
        assert!(l.contains(&Msg::Off(PC, 64)), "{l:?}");
        run(&mut p, 24_000);
        assert!(!log(&mut p).contains(&Msg::On(PC, 67)));
    }
}
