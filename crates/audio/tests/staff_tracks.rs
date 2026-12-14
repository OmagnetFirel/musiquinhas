//! Practicing one hand of a piano part mutes the track of that staff only. That relies on
//! Verovio's MIDI having one track per staff, top staff first (docs/adr/0019).

use musiquinhas_audio::midi::parse;
use musiquinhas_audio::song::SongEventKind;
use musiquinhas_audio::Song;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[test]
fn piano_staves_become_tracks_top_first() {
    // Ode to Joy: flute, then a piano part with a treble and a bass staff.
    let data = std::fs::read(format!("{ROOT}/fixtures/musicxml/ode-to-joy.mid")).unwrap();
    let song = Song::from_midi(&parse(&data).unwrap());
    let names: Vec<&str> = song.tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Flauta", "Piano", "Piano"], "one track per staff");
    let mean = |track: u8| {
        let keys: Vec<f64> = song
            .events
            .iter()
            .filter(|e| e.track == track)
            .filter_map(|e| match e.kind {
                SongEventKind::NoteOn { key, velocity } if velocity > 0 => Some(f64::from(key)),
                _ => None,
            })
            .collect();
        keys.iter().sum::<f64>() / keys.len() as f64
    };
    assert!(
        mean(1) > mean(2) + 6.0,
        "upper staff first: {} vs {}",
        mean(1),
        mean(2)
    );
}
