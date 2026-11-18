//! OCR a chord-sheet PDF page into a chart (debug view):
//!   cargo run -p musiquinhas-import --example chart_ocr --release -- <pdf>
//! Needs MUSIQUINHAS_TESSERACT_EXE and MUSIQUINHAS_TESSDATA.
use musiquinhas_import::chart::build;
use musiquinhas_import::ocr::{crop_word_png, Tesseract};
use musiquinhas_import::pdf::PdfiumLib;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pdf = std::env::args().nth(1).expect("pdf path");
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = PdfiumLib::new(root.join("apps/desktop/src-tauri/resources/pdfium"));
    let png = lib.page_region_png(std::path::Path::new(&pdf), 0, None, 300.0)?;
    let dir = std::env::temp_dir().join("mq-chart");
    std::fs::create_dir_all(&dir)?;
    let page = dir.join("page.png");
    std::fs::write(&page, &png)?;
    let img = image::load_from_memory(&png)?;
    let t = Tesseract {
        exe: std::env::var("MUSIQUINHAS_TESSERACT_EXE")?.into(),
        tessdata: std::env::var("MUSIQUINHAS_TESSDATA")?.into(),
    };
    let start = std::time::Instant::now();
    let words = t.words(&page, 3)?;
    let mut rereads = 0;
    let draft = build(&words, img.width(), 4.0, |w| {
        rereads += 1;
        let p = dir.join(format!("tok{rereads}.png"));
        crop_word_png(&img, w, &p).ok()?;
        let r = t.chord_token(&p, w.width <= w.height * 3 / 2).ok();
        eprintln!("  reread {:?} -> {:?}", w.text, r);
        r
    });
    println!("OCR + build in {:?} ({} rereads)", start.elapsed(), rereads);
    println!("title={:?} composer={:?}", draft.title, draft.composer);
    for s in &draft.sections {
        println!("== {:?}", s.name);
        for l in &s.lines {
            let mut chord_row = String::new();
            for c in &l.chords {
                while chord_row.chars().count() < c.char_offset {
                    chord_row.push(' ');
                }
                chord_row.push_str(&c.symbol);
                if c.unknown {
                    chord_row.push('?');
                }
                chord_row.push(' ');
            }
            println!("  {chord_row}\n  {}", l.lyrics);
        }
    }
    Ok(())
}
