//! Opens the default microphone for 2 s and prints its level and latency.
//!   cargo run -p musiquinhas-audio --example mic_check --release
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mic = musiquinhas_audio::input::MicInput::start()?;
    println!("device: {} @ {} Hz", mic.device, mic.sample_rate);
    let t = Instant::now();
    let mut buf = Vec::new();
    let mut total = 0usize;
    let mut peak = 0f32;
    while t.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(20));
        buf.clear();
        mic.read(&mut buf);
        total += buf.len();
        peak = buf.iter().fold(peak, |p, x| p.max(x.abs()));
    }
    println!(
        "samples: {total} (~{:.2} s)",
        total as f64 / f64::from(mic.sample_rate)
    );
    println!("peak: {:.1} dBFS", 20.0 * peak.max(1e-9).log10());
    println!("input latency: {:.1} ms", mic.latency_s() * 1000.0);
    Ok(())
}
