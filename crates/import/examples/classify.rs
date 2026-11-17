//! Classifies every PDF in fixtures/scores and prints the reasoning.
//!   cargo run -p musiquinhas-import --example classify [--pages out_dir]
//! With `--pages DIR`, also writes a 1000-px PNG of each page for manual inspection.

use std::path::PathBuf;
use std::time::Instant;

use musiquinhas_import::classify::classify;
use musiquinhas_import::pdf::PdfiumLib;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = PdfiumLib::new(root.join("apps/desktop/src-tauri/resources/pdfium"));
    let pages_dir = std::env::args()
        .skip_while(|a| a != "--pages")
        .nth(1)
        .map(PathBuf::from);

    let mut files: Vec<_> = std::fs::read_dir(root.join("fixtures/scores"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "pdf"))
        .collect();
    files.sort();

    for f in files {
        let t = Instant::now();
        let info = lib.inspect(&f)?;
        let c = classify(info.page_count, &info.pages, &info.fonts);
        let name = f.file_stem().unwrap().to_string_lossy().into_owned();
        println!(
            "{name:<42} {:?} ({:.0}%) pages={} in {:?}",
            c.kind,
            c.confidence * 100.0,
            info.page_count,
            t.elapsed()
        );
        for r in &c.reasons {
            println!("    - {r}");
        }
        let staves: Vec<_> = info.pages.iter().map(|p| p.staves).collect();
        println!("    staves/page={staves:?} fonts={:?}", info.fonts);

        if let Some(dir) = &pages_dir {
            std::fs::create_dir_all(dir)?;
            for p in 0..info.page_count.min(3) {
                let png = lib.page_png(&f, p, 1000)?;
                std::fs::write(dir.join(format!("{name}-{}.png", p + 1)), png)?;
            }
        }
    }
    Ok(())
}
