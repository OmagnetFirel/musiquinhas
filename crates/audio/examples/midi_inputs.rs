//! Lists the MIDI inputs the OS exposes and prints every message received on the first one
//! (or the one named on the command line), raw and as the app reads it. Diagnostic for
//! instrument connections.
//!
//!   cargo run -p musiquinhas-audio --example midi_inputs [-- [seconds] ["<input name>"]]

use std::sync::mpsc;
use std::time::{Duration, Instant};

use midir::{Ignore, MidiInput};
use musiquinhas_audio::midi_input::{list_inputs, parse_note_on};

fn main() {
    let inputs = list_inputs().expect("MIDI");
    println!("Entradas MIDI: {inputs:?}");
    // Arguments in any order: a number is the duration, anything else the input name.
    let mut name = None;
    let mut secs: u64 = 10;
    for a in std::env::args().skip(1).filter(|a| !a.is_empty()) {
        match a.parse() {
            Ok(n) => secs = n,
            Err(_) => name = Some(a),
        }
    }

    let mut midi = MidiInput::new("Musiquinhas diagnóstico").expect("MIDI");
    midi.ignore(Ignore::None);
    let ports = midi.ports();
    let Some(port) = ports
        .iter()
        .find(|p| name.is_none() || midi.port_name(p).ok() == name)
    else {
        println!("Nenhum instrumento MIDI conectado.");
        return;
    };
    let device = midi.port_name(port).unwrap_or_default();
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let _conn = midi
        .connect(
            port,
            "diag",
            move |_, msg, ()| {
                let _ = tx.send(msg.to_vec());
            },
            (),
        )
        .expect("connect");
    println!("Ouvindo {device} por {secs} s…");
    let end = Instant::now() + Duration::from_secs(secs);
    let mut n = 0;
    while Instant::now() < end {
        if let Ok(msg) = rx.recv_timeout(Duration::from_millis(50)) {
            n += 1;
            let hex: Vec<String> = msg.iter().map(|b| format!("{b:02X}")).collect();
            match parse_note_on(&msg) {
                Some((key, vel)) => println!("  [{}] nota {key} velocidade {vel}", hex.join(" ")),
                None => println!("  [{}]", hex.join(" ")),
            }
        }
    }
    println!("{n} mensagens recebidas.");
}
