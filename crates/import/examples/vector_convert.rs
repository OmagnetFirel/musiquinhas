//! Converts a notation program's PDF with the vector importer (docs/adr/0023) and prints
//! the report; `--measures` lists every measure whose voices do not add up.
//!
//! cargo run -p musiquinhas-import --example vector_convert -- file.pdf [out.musicxml] [--measures]

use std::path::Path;

use musiquinhas_import::analyze::summarize;
use musiquinhas_import::pdf::PdfiumLib;
use musiquinhas_import::vector::{self, recognize};

const STEPS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let lib = PdfiumLib::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/src-tauri/resources/pdfium"
    ));
    let path = Path::new(&args[1]);
    let start = std::time::Instant::now();
    let c = match vector::convert(&lib, path, None, None) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("falhou: {e}");
            std::process::exit(1);
        }
    };
    println!("{:?} em {:?}", c.report, start.elapsed());
    println!("qualidade: {:.0}%", c.report.quality() * 100.0);
    println!("{:?}", summarize(&c.musicxml).unwrap());
    if let Some(out) = args.get(2).filter(|a| !a.starts_with("--")) {
        std::fs::write(out, &c.musicxml).unwrap();
    }
    if args.iter().any(|a| a == "--measures") {
        let pages = vector::extract(&lib, path, None).unwrap();
        let score = recognize::recognize(&pages).unwrap();
        let q = recognize::Q as f64;
        for (i, m) in score.measures.iter().enumerate() {
            let bad = m
                .voices
                .iter()
                .any(|v| v.events.last().map_or(0, |e| e.onset + e.dur) != m.length);
            if !bad && !args.iter().any(|a| a == "--all") {
                continue;
            }
            println!("compasso {} (len {}):", i + 1, m.length as f64 / q);
            for v in &m.voices {
                let total = v.events.last().map_or(0, |e| e.onset + e.dur);
                let evs: Vec<String> = v
                    .events
                    .iter()
                    .map(|e| {
                        let p: Vec<String> = e
                            .notes
                            .iter()
                            .map(|n| {
                                format!(
                                    "{}{}{}",
                                    STEPS[n.step as usize],
                                    ["bb", "b", "", "#", "##"][(n.alter + 2) as usize],
                                    n.octave
                                )
                            })
                            .collect();
                        let what = if p.is_empty() {
                            "r".to_owned()
                        } else {
                            p.join("+")
                        };
                        format!(
                            "{what}@{}:{}[v{} d{} t{:?}]",
                            e.onset as f64 / q,
                            e.dur as f64 / q,
                            e.value,
                            e.dots,
                            e.tuplet
                        )
                    })
                    .collect();
                println!(
                    "  pauta {} total {}: {}",
                    v.staff + 1,
                    total as f64 / q,
                    evs.join(" ")
                );
            }
        }
    }
}
