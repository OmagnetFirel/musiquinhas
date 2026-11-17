//! Renders one PDF page to PNG: cargo run -p musiquinhas-import --example page -- <pdf> <page0> <width> <out.png>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = musiquinhas_import::pdf::PdfiumLib::new(
        root.join("apps/desktop/src-tauri/resources/pdfium"),
    );
    let png = lib
        .page_png(
            std::path::Path::new(&a[1]),
            a[2].parse().unwrap(),
            a[3].parse().unwrap(),
        )
        .unwrap();
    std::fs::write(&a[4], png).unwrap();
}
