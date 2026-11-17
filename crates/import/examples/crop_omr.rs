//! Crop → 300 dpi → Audiveris → MusicXML summary (the "book" import path), from the CLI:
//!   cargo run -p musiquinhas-import --example crop_omr --release -- <pdf> <page0> <x> <y> <w> <h>
//! Needs MUSIQUINHAS_AUDIVERIS_EXE and MUSIQUINHAS_TESSDATA.
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use musiquinhas_import::analyze::summarize;
use musiquinhas_import::omr::{Audiveris, OmrEvent};
use musiquinhas_import::pdf::{PdfiumLib, Region};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let f = |i: usize| a[i].parse::<f32>().unwrap();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = PdfiumLib::new(root.join("apps/desktop/src-tauri/resources/pdfium"));
    let png = lib.page_region_png(
        std::path::Path::new(&a[1]),
        a[2].parse()?,
        Some(Region {
            x: f(3),
            y: f(4),
            w: f(5),
            h: f(6),
        }),
        300.0,
    )?;
    let work = std::env::temp_dir().join("mq-crop");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let input = work.join("exercicio.png");
    std::fs::write(&input, png)?;
    let omr = Audiveris {
        exe: std::env::var("MUSIQUINHAS_AUDIVERIS_EXE")?.into(),
        tessdata: std::env::var("MUSIQUINHAS_TESSDATA")?.into(),
    };
    let t = std::time::Instant::now();
    let mxl = omr.transcribe(
        &input,
        &work.join("out"),
        1,
        Arc::new(AtomicBool::new(false)),
        |e| {
            if let OmrEvent::Step { step, progress, .. } = e {
                eprint!("\r{:>3.0}% {step:<12}", progress * 100.0);
            }
        },
    )?;
    eprintln!();
    std::fs::create_dir_all(root.join("reports/omr"))?;
    std::fs::write(root.join("reports/omr/mascarenhas-recorte.mxl"), &mxl)?;
    let doc = musiquinhas_import::musicxml::read(&mxl)?;
    println!("OMR in {:?}", t.elapsed());
    println!("{:#?}", summarize(&doc.xml)?);
    Ok(())
}
