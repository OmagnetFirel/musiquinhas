//! Diagnostic: renders a rectangle of a page given in PDF points (y up) at 600 dpi.
//! cargo run -p musiquinhas-import --example crop_pt -- file.pdf page x0 y0 x1 y1 out.png
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = musiquinhas_import::pdf::PdfiumLib::new(
        root.join("apps/desktop/src-tauri/resources/pdfium"),
    );
    let f: Vec<f32> = a[3..7].iter().map(|s| s.parse().unwrap()).collect();
    let (w, h) = (595.0f32, 842.0f32);
    let r = musiquinhas_import::pdf::Region {
        x: f[0] / w,
        y: (h - f[3]) / h,
        w: (f[2] - f[0]) / w,
        h: (f[3] - f[1]) / h,
    };
    let png = lib
        .page_region_png(
            std::path::Path::new(&a[1]),
            a[2].parse().unwrap(),
            Some(r),
            600.0,
        )
        .unwrap();
    std::fs::write(&a[7], png).unwrap();
}
