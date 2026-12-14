//! Dumps the raw vector content of a PDF page: every character (font, code point,
//! origin, size) and every path object (bounds, segment count). Diagnostic for the
//! vector importer (docs/adr/0023).
//!
//! cargo run -p musiquinhas-import --example vector_probe -- file.pdf [page]

use pdfium_render::prelude::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let page_index: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/src-tauri/resources/pdfium"
    );
    let pdfium = Pdfium::new(
        Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(root)).unwrap(),
    );
    let doc = pdfium.load_pdf_from_file(path, None).unwrap();
    let page = doc.pages().get(page_index).unwrap();
    println!("page {} x {}", page.width().value, page.height().value);
    let text = page.text().unwrap();
    for c in text.chars().iter() {
        let (x, y) = c
            .origin()
            .map(|(x, y)| (x.value, y.value))
            .unwrap_or((0.0, 0.0));
        println!(
            "C U+{:04X} {:?} font={} size={:.2} at {:.2},{:.2}",
            c.unicode_value(),
            c.unicode_char().unwrap_or('?'),
            c.font_name(),
            c.scaled_font_size().value,
            x,
            y
        );
    }
    for obj in page.objects().iter() {
        if let PdfPageObject::Path(p) = &obj {
            let b = obj.bounds().unwrap();
            let segs: Vec<String> = p
                .segments()
                .transform(p.matrix().unwrap())
                .iter()
                .map(|s| {
                    format!(
                        "{:?}{:.1},{:.1}",
                        s.segment_type(),
                        s.x().value,
                        s.y().value
                    )
                })
                .collect();
            println!(
                "P [{:.2},{:.2} - {:.2},{:.2}] fill={:?} stroke={} n={} {}",
                b.left().value,
                b.bottom().value,
                b.right().value,
                b.top().value,
                p.fill_mode().ok(),
                p.is_stroked().unwrap_or(false),
                segs.len(),
                if segs.len() <= 6 {
                    segs.join(" ")
                } else {
                    String::new()
                }
            );
        }
    }
}
