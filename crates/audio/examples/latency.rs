//! Plays the Ode to Joy fixture on the default output device for a few seconds, switching
//! instruments midway, and reports the measured output latency.
//!
//!   cargo run -p musiquinhas-audio --example latency --release

use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

use musiquinhas_audio::{midi, AudioEngine, Command, Song};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sf = root.join("apps/desktop/src-tauri/resources/soundfonts/GeneralUser-GS.sf2");
    let mid = std::fs::read(root.join("fixtures/musicxml/ode-to-joy.mid"))?;

    let t = Instant::now();
    let engine = AudioEngine::start(&sf)?;
    println!("stream open in {:?}", t.elapsed());
    loop {
        if let Some(r) = engine.pump() {
            r?;
            break;
        }
        sleep(Duration::from_millis(5));
    }
    println!("SoundFont ready in {:?}", t.elapsed());

    engine.load(Song::from_midi(&midi::parse(&mid)?))?;
    engine.send(Command::Play)?;
    sleep(Duration::from_millis(2500));
    engine.send(Command::SetProgram {
        track: 0,
        program: 40,
    })?; // flute → violin
    println!("switched melody to violin while playing");
    sleep(Duration::from_millis(2500));
    engine.send(Command::Pause)?;

    let s = engine.status();
    println!("device:       {}", s.device);
    println!("sample rate:  {} Hz", s.sample_rate);
    println!("buffer:       {:?} frames", s.buffer_frames);
    match s.latency_ms {
        Some(ms) => println!(
            "latency:      {ms:.1} ms ({})",
            if ms < 30.0 {
                "OK < 30 ms"
            } else {
                "ABOVE 30 ms"
            }
        ),
        None => println!("latency:      unknown"),
    }
    sleep(Duration::from_millis(200));
    engine.pump();
    Ok(())
}
