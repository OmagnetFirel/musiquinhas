//! Microphone input: a cpal input stream on its own thread, downmixed to mono and pushed
//! into a lock-free ring buffer that an analysis thread drains.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::output::AudioError;

/// About 2 s of audio at 48 kHz.
const RING: usize = 96_000;

pub struct MicInput {
    pub sample_rate: u32,
    pub device: String,
    consumer: Mutex<rtrb::Consumer<f32>>,
    stop: Arc<AtomicBool>,
    /// Samples dropped because the analysis fell behind.
    pub overruns: Arc<AtomicU32>,
    /// Input latency estimate (capture → callback), microseconds.
    pub latency_us: Arc<AtomicU32>,
}

impl MicInput {
    /// Opens the default input device. On macOS the OS asks the user for permission.
    pub fn start() -> Result<Self, AudioError> {
        let (tx, rx) = rtrb::RingBuffer::<f32>::new(RING);
        let stop = Arc::new(AtomicBool::new(false));
        let overruns = Arc::new(AtomicU32::new(0));
        let latency_us = Arc::new(AtomicU32::new(0));
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(u32, String), AudioError>>();
        {
            let stop = stop.clone();
            let overruns = overruns.clone();
            let latency = latency_us.clone();
            thread::Builder::new()
                .name("mic-input".into())
                .spawn(move || match open(tx, overruns, latency) {
                    Ok((stream, sr, name)) => {
                        let _ = ready_tx.send(Ok((sr, name)));
                        while !stop.load(Ordering::Relaxed) {
                            thread::sleep(Duration::from_millis(50));
                        }
                        drop(stream);
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                    }
                })
                .map_err(|e| AudioError::Config(e.to_string()))?;
        }
        let (sample_rate, device) = ready_rx.recv().map_err(|_| AudioError::NotRunning)??;
        Ok(Self {
            sample_rate,
            device,
            consumer: Mutex::new(rx),
            stop,
            overruns,
            latency_us,
        })
    }

    /// Moves everything captured so far into `out` (appends).
    pub fn read(&self, out: &mut Vec<f32>) {
        let mut c = self.consumer.lock().unwrap_or_else(|p| p.into_inner());
        let n = c.slots();
        if n == 0 {
            return;
        }
        if let Ok(chunk) = c.read_chunk(n) {
            let (a, b) = chunk.as_slices();
            out.extend_from_slice(a);
            out.extend_from_slice(b);
            chunk.commit_all();
        }
    }

    pub fn latency_s(&self) -> f64 {
        f64::from(self.latency_us.load(Ordering::Relaxed)) / 1e6
    }
}

impl Drop for MicInput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn open(
    tx: rtrb::Producer<f32>,
    overruns: Arc<AtomicU32>,
    latency: Arc<AtomicU32>,
) -> Result<(cpal::Stream, u32, String), AudioError> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| AudioError::Config("nenhum microfone encontrado".into()))?;
    let name = device.name().unwrap_or_else(|_| "Microfone".into());
    let supported = device
        .default_input_config()
        .map_err(|e| AudioError::Config(e.to_string()))?;
    let sr = supported.sample_rate().0;
    let channels = usize::from(supported.channels().max(1));
    let config: cpal::StreamConfig = supported.config();
    let err_fn = |e| eprintln!("mic stream error: {e}");

    struct Sink {
        tx: rtrb::Producer<f32>,
        channels: usize,
        overruns: Arc<AtomicU32>,
        latency: Arc<AtomicU32>,
    }
    impl Sink {
        fn push<T: cpal::Sample>(&mut self, data: &[T], info: &cpal::InputCallbackInfo)
        where
            f32: cpal::FromSample<T>,
        {
            let ts = info.timestamp();
            if let Some(d) = ts.callback.duration_since(&ts.capture) {
                self.latency.store(
                    d.as_micros().min(u128::from(u32::MAX)) as u32,
                    Ordering::Relaxed,
                );
            }
            for frame in data.chunks(self.channels) {
                let mono = frame
                    .iter()
                    .map(|s| <f32 as cpal::FromSample<T>>::from_sample_(*s))
                    .sum::<f32>()
                    / self.channels as f32;
                if self.tx.push(mono).is_err() {
                    self.overruns.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
    let mut sink = Sink {
        tx,
        channels,
        overruns,
        latency,
    };

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &config,
            move |d: &[f32], i: &cpal::InputCallbackInfo| sink.push(d, i),
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            &config,
            move |d: &[i16], i: &cpal::InputCallbackInfo| sink.push(d, i),
            err_fn,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_input_stream(
            &config,
            move |d: &[u16], i: &cpal::InputCallbackInfo| sink.push(d, i),
            err_fn,
            None,
        ),
        other => {
            return Err(AudioError::Config(format!(
                "formato de microfone não suportado: {other}"
            )))
        }
    }
    .map_err(|e| AudioError::Config(e.to_string()))?;
    stream
        .play()
        .map_err(|e| AudioError::Config(e.to_string()))?;
    Ok((stream, sr, name))
}
