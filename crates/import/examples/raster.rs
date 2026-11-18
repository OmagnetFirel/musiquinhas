//! Rasterizes a PDF page at a DPI: cargo run -p musiquinhas-import --example raster -- <pdf> <page0> <dpi> <out.png>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = musiquinhas_import::pdf::PdfiumLib::new(
        root.join("apps/desktop/src-tauri/resources/pdfium"),
    );
    let png = lib
        .page_region_png(
            std::path::Path::new(&a[1]),
            a[2].parse().unwrap(),
            None,
            a[3].parse().unwrap(),
        )
        .unwrap();
    std::fs::write(&a[4], png).unwrap();
}
