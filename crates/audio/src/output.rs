//! Audio output: owns the cpal stream on a dedicated thread and feeds the [`Player`].
//!
//! Control flows through lock-free SPSC ring buffers (`rtrb`): commands in, garbage out.
//! The callback never allocates, locks or blocks.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};
use thiserror::Error;

use crate::player::{Command, Garbage, Player, Shared, BLOCK};
use crate::song::Song;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("nenhum dispositivo de saída de áudio encontrado")]
    NoDevice,
    #[error("nenhum instrumento MIDI encontrado. Conecte por USB ou pareie por Bluetooth e tente de novo")]
    NoMidiDevice,
    #[error("falha ao configurar o áudio: {0}")]
    Config(String),
    #[error("falha ao abrir o SoundFont: {0}")]
    SoundFont(String),
    #[error("a engine de áudio não está respondendo")]
    NotRunning,
}

/// Requested callback size. 256 frames ≈ 5.3 ms at 48 kHz.
const PREFERRED_BUFFER: u32 = 256;
/// Largest chunk rendered at once inside the callback (scratch buffers are this big).
const MAX_CHUNK: usize = 4096;

pub type Synth = Synthesizer;
type CmdTx = rtrb::Producer<Command<Synth>>;
type CmdRx = rtrb::Consumer<Command<Synth>>;
type GarbageTx = rtrb::Producer<Garbage<Synth>>;
type GarbageRx = rtrb::Consumer<Garbage<Synth>>;
type SynthRx = mpsc::Receiver<Result<Box<Synth>, AudioError>>;

#[derive(Debug, Clone, Default)]
pub struct AudioStatus {
    pub device: String,
    pub sample_rate: u32,
    /// Frames per callback, when the host honoured our fixed size.
    pub buffer_frames: Option<u32>,
    /// Estimated output latency (callback → speaker) in ms: host timestamps when
    /// available, otherwise the buffer duration.
    pub latency_ms: Option<f32>,
    pub synth_ready: bool,
}

pub struct AudioEngine {
    commands: Mutex<CmdTx>,
    garbage: Mutex<GarbageRx>,
    pending_synth: Mutex<Option<SynthRx>>,
    shared: Arc<Shared>,
    latency_us: Arc<AtomicU32>,
    device: String,
    sample_rate: u32,
    buffer_frames: Option<u32>,
}

struct Opened {
    commands: CmdTx,
    garbage: GarbageRx,
    device: String,
    sample_rate: u32,
    buffer_frames: Option<u32>,
}

impl AudioEngine {
    /// Opens the default output device and starts a silent stream right away.
    /// The SoundFont loads on a background thread; call [`AudioEngine::pump`] to deliver it.
    pub fn start(soundfont: &Path) -> Result<Self, AudioError> {
        let shared = Arc::new(Shared::default());
        let latency_us = Arc::new(AtomicU32::new(0));
        let (ready_tx, ready_rx) = mpsc::channel::<Result<Opened, AudioError>>();

        {
            let shared = shared.clone();
            let latency_us = latency_us.clone();
            thread::Builder::new()
                .name("audio-output".into())
                .spawn(move || match open(&shared, &latency_us) {
                    Ok((stream, opened)) => {
                        let _ = ready_tx.send(Ok(opened));
                        // cpal streams are not Send: this thread keeps it alive forever.
                        let _keep = stream;
                        loop {
                            thread::park();
                        }
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                    }
                })
                .map_err(|e| AudioError::Config(e.to_string()))?;
        }

        let opened = ready_rx.recv().map_err(|_| AudioError::NotRunning)??;
        let engine = Self {
            commands: Mutex::new(opened.commands),
            garbage: Mutex::new(opened.garbage),
            pending_synth: Mutex::new(None),
            shared,
            latency_us,
            device: opened.device,
            sample_rate: opened.sample_rate,
            buffer_frames: opened.buffer_frames,
        };
        engine.load_soundfont(soundfont.to_path_buf());
        Ok(engine)
    }

    /// Starts loading a SoundFont in the background (replaces the current one when done).
    pub fn load_soundfont(&self, path: PathBuf) {
        let sample_rate = self.sample_rate;
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("soundfont-loader".into())
            .spawn(move || {
                let _ = tx.send(build_synth(&path, sample_rate));
            })
            .ok();
        *lock(&self.pending_synth) = Some(rx);
    }

    /// Delivers a finished SoundFont load and drops garbage handed back by the audio
    /// thread. Call it regularly (the app's 60 Hz position thread does).
    /// Returns the SoundFont load outcome once, when it completes.
    pub fn pump(&self) -> Option<Result<(), AudioError>> {
        let mut outcome = None;
        {
            let mut pending = lock(&self.pending_synth);
            if let Some(rx) = pending.as_ref() {
                match rx.try_recv() {
                    Ok(Ok(synth)) => {
                        outcome = Some(self.send(Command::SetSynth(synth)));
                        *pending = None;
                    }
                    Ok(Err(e)) => {
                        outcome = Some(Err(e));
                        *pending = None;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => *pending = None,
                }
            }
        }
        let mut g = lock(&self.garbage);
        while let Ok(item) = g.pop() {
            drop(item);
        }
        outcome
    }

    pub fn send(&self, cmd: Command<Synth>) -> Result<(), AudioError> {
        let mut tx = lock(&self.commands);
        let mut cmd = cmd;
        // The ring is large; if it is momentarily full, give the callback time to drain it.
        for _ in 0..500 {
            match tx.push(cmd) {
                Ok(()) => return Ok(()),
                Err(rtrb::PushError::Full(c)) => {
                    cmd = c;
                    thread::sleep(Duration::from_millis(1));
                }
            }
        }
        Err(AudioError::NotRunning)
    }

    pub fn load(&self, song: Song) -> Result<(), AudioError> {
        self.send(Command::Load(Box::new(song)))
    }

    pub fn shared(&self) -> &Shared {
        &self.shared
    }

    pub fn status(&self) -> AudioStatus {
        let us = self.latency_us.load(Ordering::Relaxed);
        let buffer_ms = self
            .buffer_frames
            .map(|f| f as f32 * 1000.0 / self.sample_rate as f32);
        AudioStatus {
            device: self.device.clone(),
            sample_rate: self.sample_rate,
            buffer_frames: self.buffer_frames,
            latency_ms: if us > 0 {
                Some(us as f32 / 1000.0)
            } else {
                buffer_ms
            },
            synth_ready: self.shared.synth_ready.load(Ordering::Relaxed),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn build_synth(path: &Path, sample_rate: u32) -> Result<Box<Synth>, AudioError> {
    let bytes = std::fs::read(path)
        .map_err(|e| AudioError::SoundFont(format!("{}: {e}", path.display())))?;
    let sf =
        SoundFont::new(&mut bytes.as_slice()).map_err(|e| AudioError::SoundFont(e.to_string()))?;
    let mut settings = SynthesizerSettings::new(sample_rate as i32);
    settings.block_size = BLOCK;
    settings.maximum_polyphony = 96;
    settings.enable_reverb_and_chorus = true;
    let synth = Synthesizer::new(&Arc::new(sf), &settings)
        .map_err(|e| AudioError::SoundFont(e.to_string()))?;
    Ok(Box::new(synth))
}

/// Tries a small fixed buffer first and falls back to the host default.
fn open(
    shared: &Arc<Shared>,
    latency_us: &Arc<AtomicU32>,
) -> Result<(cpal::Stream, Opened), AudioError> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or(AudioError::NoDevice)?;
    let supported = device
        .default_output_config()
        .map_err(|e| AudioError::Config(e.to_string()))?;

    let fixed = match supported.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } => {
            Some(PREFERRED_BUFFER.clamp(*min, (*max).min(MAX_CHUNK as u32)))
        }
        cpal::SupportedBufferSize::Unknown => Some(PREFERRED_BUFFER),
    };

    let mut last_err = None;
    for buffer in [fixed, None] {
        match try_open(&device, &supported, buffer, shared, latency_us) {
            Ok(r) => return Ok(r),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or(AudioError::NoDevice))
}

fn try_open(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    buffer: Option<u32>,
    shared: &Arc<Shared>,
    latency_us: &Arc<AtomicU32>,
) -> Result<(cpal::Stream, Opened), AudioError> {
    let (cmd_tx, cmd_rx) = rtrb::RingBuffer::<Command<Synth>>::new(256);
    let (garbage_tx, garbage_rx) = rtrb::RingBuffer::<Garbage<Synth>>::new(16);

    let sample_rate = supported.sample_rate().0;
    let channels = usize::from(supported.channels().max(1));
    let mut config: cpal::StreamConfig = supported.config();
    config.buffer_size = buffer.map_or(cpal::BufferSize::Default, cpal::BufferSize::Fixed);

    let state = CallbackState {
        player: Player::new(sample_rate, shared.clone()),
        commands: cmd_rx,
        garbage: garbage_tx,
        left: vec![0.0; MAX_CHUNK],
        right: vec![0.0; MAX_CHUNK],
        channels,
        latency_us: latency_us.clone(),
    };
    let err_fn = |e| eprintln!("audio stream error: {e}");

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(device, &config, state, err_fn),
        cpal::SampleFormat::I16 => build::<i16>(device, &config, state, err_fn),
        cpal::SampleFormat::U16 => build::<u16>(device, &config, state, err_fn),
        other => {
            return Err(AudioError::Config(format!(
                "formato de amostra não suportado: {other}"
            )))
        }
    }
    .map_err(|e| AudioError::Config(e.to_string()))?;
    stream
        .play()
        .map_err(|e| AudioError::Config(e.to_string()))?;

    Ok((
        stream,
        Opened {
            commands: cmd_tx,
            garbage: garbage_rx,
            device: device.name().unwrap_or_else(|_| "Saída padrão".into()),
            sample_rate,
            buffer_frames: buffer,
        },
    ))
}

struct CallbackState {
    player: Player<Synth>,
    commands: CmdRx,
    garbage: GarbageTx,
    left: Vec<f32>,
    right: Vec<f32>,
    channels: usize,
    latency_us: Arc<AtomicU32>,
}

impl CallbackState {
    fn process<T: cpal::SizedSample + cpal::FromSample<f32>>(
        &mut self,
        data: &mut [T],
        info: &cpal::OutputCallbackInfo,
    ) {
        let ts = info.timestamp();
        if let Some(d) = ts.playback.duration_since(&ts.callback) {
            let us = d.as_micros().min(u128::from(u32::MAX)) as u32;
            self.latency_us.store(us, Ordering::Relaxed);
        }
        while let Ok(cmd) = self.commands.pop() {
            if let Some(g) = self.player.handle(cmd) {
                // Sized so it never fills in practice; if it did, dropping here is the
                // lesser evil.
                let _ = self.garbage.push(g);
            }
        }
        let ch = self.channels;
        let frames = data.len() / ch;
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(MAX_CHUNK);
            let (l, r) = (&mut self.left[..n], &mut self.right[..n]);
            self.player.render(l, r);
            let out = &mut data[done * ch..(done + n) * ch];
            for (i, frame) in out.chunks_mut(ch).enumerate() {
                frame[0] = T::from_sample(l[i]);
                if ch > 1 {
                    frame[1] = T::from_sample(r[i]);
                    for s in frame.iter_mut().skip(2) {
                        *s = T::from_sample(0.0);
                    }
                }
            }
            done += n;
        }
    }
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut state: CallbackState,
    err_fn: impl FnMut(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    device.build_output_stream(
        config,
        move |data: &mut [T], info: &cpal::OutputCallbackInfo| state.process(data, info),
        err_fn,
        None,
    )
}
