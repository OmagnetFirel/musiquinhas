//! Offline end-to-end: Verovio MIDI → Song → Player → real SoundFont synthesis.
//! Skips silently when the SoundFont has not been fetched (`pnpm fetch:soundfont`).

use std::sync::Arc;
use std::time::Instant;

use musiquinhas_audio::midi;
use musiquinhas_audio::player::{Command, Player, Shared};
use musiquinhas_audio::song::Song;
use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn soundfont() -> Option<Arc<SoundFont>> {
    let path = format!("{ROOT}/apps/desktop/src-tauri/resources/soundfonts/GeneralUser-GS.sf2");
    let bytes = std::fs::read(path).ok()?;
    let t = Instant::now();
    let sf = SoundFont::new(&mut bytes.as_slice()).expect("valid sf2");
    eprintln!("SoundFont parsed in {:?}", t.elapsed());
    Some(Arc::new(sf))
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

#[test]
fn verovio_midi_parses_into_named_tracks() {
    let data = std::fs::read(format!("{ROOT}/fixtures/musicxml/ode-to-joy.mid")).unwrap();
    let song = Song::from_midi(&midi::parse(&data).unwrap());
    let names: Vec<_> = song.tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Flauta", "Piano", "Piano"]);
    // 32 bars of 4/4 = 128 quarters (Verovio ends notes a tick early for articulation).
    let expected = 128 * u64::from(song.ppq);
    assert!(expected - song.end_tick <= 2, "end_tick {}", song.end_tick);
    assert!(
        (song.bpm_at(0.0) - 100.0).abs() < 0.5,
        "bpm {}",
        song.bpm_at(0.0)
    );
}

#[test]
fn renders_audible_music_and_switches_instrument_without_silence() {
    let Some(sf) = soundfont() else {
        eprintln!("skipping: SoundFont not fetched");
        return;
    };
    const SR: u32 = 48_000;
    let synth = Synthesizer::new(&sf, &SynthesizerSettings::new(SR as i32)).unwrap();
    let mut p = Player::new(SR, Arc::new(Shared::default()));
    p.handle(Command::SetSynth(Box::new(synth)));
    let data = std::fs::read(format!("{ROOT}/fixtures/musicxml/ode-to-joy.mid")).unwrap();
    p.handle(Command::Load(Box::new(Song::from_midi(
        &midi::parse(&data).unwrap(),
    ))));
    p.handle(Command::Play);

    let block = 256;
    let mut l = vec![0.0; block];
    let mut r = vec![0.0; block];
    let mut levels = Vec::new();
    let t = Instant::now();
    // 3 seconds; switch the flute to violin after 1.5 s (mid-note).
    for i in 0..(3 * SR as usize / block) {
        if i == (SR as usize * 3 / 2) / block {
            p.handle(Command::SetProgram {
                track: 0,
                program: 40,
            });
        }
        p.render(&mut l, &mut r);
        levels.push(rms(&l).max(rms(&r)));
    }
    let elapsed = t.elapsed();
    eprintln!("rendered 3 s of audio in {elapsed:?}");
    assert!(
        elapsed.as_secs_f32() < 3.0,
        "must render faster than real time"
    );

    let switch = (SR as usize * 3 / 2) / block;
    assert!(levels[10..].iter().any(|l| *l > 0.01), "music is audible");
    // No dropout around the instrument switch: every block near it has sound.
    for (i, lvl) in levels[switch - 4..switch + 4].iter().enumerate() {
        assert!(*lvl > 1e-4, "silent block {} around instrument switch", i);
    }
}
