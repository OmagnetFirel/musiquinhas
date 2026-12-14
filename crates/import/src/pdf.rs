//! PDF access through PDFium (dynamically loaded): page rendering and the cheap
//! per-page features the classifier needs.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use image::{DynamicImage, GrayImage, ImageFormat};
use pdfium_render::prelude::*;

use crate::classify::{detect_staves, PageFeatures};
use crate::{ImportError, Result};

/// Where the PDFium shared library lives (the app bundles it as a resource).
#[derive(Debug, Clone)]
pub struct PdfiumLib {
    dir: PathBuf,
}

/// A rectangle in page-relative coordinates (0..1, origin top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone)]
pub struct PdfInfo {
    pub page_count: usize,
    /// Features of the analysed pages (all pages for short files, a sample for long ones).
    pub pages: Vec<PageFeatures>,
    /// Font names seen in the analysed pages (e.g. "Leland", "MuseJazz").
    pub fonts: Vec<String>,
}

/// Pages analysed in depth for long documents (evenly spaced).
const MAX_ANALYSED_PAGES: usize = 12;
/// Staff detection resolution: enough for 1-px lines to survive anti-aliasing.
const DETECT_DPI: f32 = 150.0;

fn pdf_err(e: PdfiumError) -> ImportError {
    ImportError::Pdf(e.to_string())
}

impl PdfiumLib {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn library_path(&self) -> PathBuf {
        Pdfium::pdfium_platform_library_name_at_path(&self.dir)
    }

    pub fn is_available(&self) -> bool {
        self.library_path().is_file()
    }

    /// PDFium can be bound only once per process; the first library path wins.
    pub(crate) fn pdfium(&self) -> Result<&'static Pdfium> {
        static PDFIUM: OnceLock<std::result::Result<Pdfium, String>> = OnceLock::new();
        PDFIUM
            .get_or_init(|| {
                Pdfium::bind_to_library(self.library_path())
                    .map(Pdfium::new)
                    .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(|e| ImportError::Pdf(format!("PDFium indisponível: {e}")))
    }

    pub fn page_count(&self, path: &Path) -> Result<usize> {
        let pdfium = self.pdfium()?;
        let doc = pdfium.load_pdf_from_file(path, None).map_err(pdf_err)?;
        Ok(doc.pages().len().max(0) as usize)
    }

    /// Extracts classifier features. Long documents are sampled.
    pub fn inspect(&self, path: &Path) -> Result<PdfInfo> {
        let pdfium = self.pdfium()?;
        let doc = pdfium.load_pdf_from_file(path, None).map_err(pdf_err)?;
        let pages = doc.pages();
        let count = pages.len().max(0) as usize;
        let sample: Vec<usize> = if count <= MAX_ANALYSED_PAGES {
            (0..count).collect()
        } else {
            (0..MAX_ANALYSED_PAGES)
                .map(|i| i * (count - 1) / (MAX_ANALYSED_PAGES - 1))
                .collect()
        };

        let mut fonts: Vec<String> = Vec::new();
        let mut features = Vec::with_capacity(sample.len());
        for &i in &sample {
            let page = pages.get(i as PdfPageIndex).map_err(pdf_err)?;
            let page_area = (page.width().value * page.height().value).max(1.0);

            let mut text_objects = 0usize;
            let mut image_area = 0f32;
            let mut path_objects = 0usize;
            for obj in page.objects().iter() {
                match &obj {
                    PdfPageObject::Text(t) => {
                        text_objects += 1;
                        let name = t.font().family();
                        if !name.is_empty() && !fonts.contains(&name) {
                            fonts.push(name);
                        }
                    }
                    PdfPageObject::Image(_) => {
                        if let Ok(b) = obj.bounds() {
                            image_area += b.width().value * b.height().value;
                        }
                    }
                    PdfPageObject::Path(_) => path_objects += 1,
                    _ => {}
                }
            }
            let text_chars = page
                .text()
                .map(|t| t.all().chars().filter(|c| !c.is_whitespace()).count())
                .unwrap_or(0);

            let gray = render(&page, DETECT_DPI)?.to_luma8();
            let staves =
                detect_staves(gray.as_raw(), gray.width() as usize, gray.height() as usize);

            features.push(PageFeatures {
                index: i,
                text_chars,
                text_objects,
                path_objects,
                image_coverage: (image_area / page_area).min(1.0),
                staves,
            });
        }
        Ok(PdfInfo {
            page_count: count,
            pages: features,
            fonts,
        })
    }

    /// Renders a page to PNG at a target width in pixels (thumbnails, review view).
    pub fn page_png(&self, path: &Path, page: usize, width_px: u32) -> Result<Vec<u8>> {
        let pdfium = self.pdfium()?;
        let doc = pdfium.load_pdf_from_file(path, None).map_err(pdf_err)?;
        let p = doc.pages().get(page as PdfPageIndex).map_err(pdf_err)?;
        let cfg = PdfRenderConfig::new()
            .set_target_width(width_px.clamp(16, 8000) as Pixels)
            .render_form_data(true);
        let img = p
            .render_with_config(&cfg)
            .map_err(pdf_err)?
            .as_image()
            .map_err(pdf_err)?;
        encode_png(&img)
    }

    /// Rasterizes a page (optionally a region of it) at `dpi` for OMR input.
    pub fn page_region_png(
        &self,
        path: &Path,
        page: usize,
        region: Option<Region>,
        dpi: f32,
    ) -> Result<Vec<u8>> {
        let pdfium = self.pdfium()?;
        let doc = pdfium.load_pdf_from_file(path, None).map_err(pdf_err)?;
        let p = doc.pages().get(page as PdfPageIndex).map_err(pdf_err)?;
        let img = render(&p, dpi)?;
        let img = match region {
            Some(r) => crop(&img, r),
            None => img,
        };
        // OMR works on gray; it also makes files 3x smaller.
        encode_png(&DynamicImage::ImageLuma8(img.to_luma8()))
    }
}

fn render(page: &PdfPage<'_>, dpi: f32) -> Result<DynamicImage> {
    let cfg = PdfRenderConfig::new()
        .scale_page_by_factor(dpi / 72.0)
        .render_form_data(true);
    page.render_with_config(&cfg)
        .map_err(pdf_err)?
        .as_image()
        .map_err(pdf_err)
}

fn crop(img: &DynamicImage, r: Region) -> DynamicImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let x = (r.x.clamp(0.0, 1.0) * w) as u32;
    let y = (r.y.clamp(0.0, 1.0) * h) as u32;
    let cw = ((r.w.clamp(0.0, 1.0) * w) as u32).clamp(1, img.width() - x.min(img.width() - 1));
    let ch = ((r.h.clamp(0.0, 1.0) * h) as u32).clamp(1, img.height() - y.min(img.height() - 1));
    img.crop_imm(x, y, cw, ch)
}

fn encode_png(img: &DynamicImage) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| ImportError::Pdf(e.to_string()))?;
    Ok(out.into_inner())
}

/// Decodes PNG bytes to gray (used by tests and the classifier on raster input).
pub fn png_to_gray(bytes: &[u8]) -> Result<GrayImage> {
    image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map(|i| i.to_luma8())
        .map_err(|e| ImportError::Pdf(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

    fn lib() -> Option<PdfiumLib> {
        let l = PdfiumLib::new(format!("{ROOT}/apps/desktop/src-tauri/resources/pdfium"));
        l.is_available().then_some(l)
    }

    fn corpus(name: &str) -> Option<PathBuf> {
        let p = PathBuf::from(format!("{ROOT}/fixtures/scores/{name}"));
        p.is_file().then_some(p)
    }

    #[test]
    fn renders_and_crops_corpus_pages() {
        let (Some(lib), Some(pdf)) = (lib(), corpus("binks-sake.pdf")) else {
            eprintln!("skipping: PDFium or corpus missing");
            return;
        };
        assert_eq!(lib.page_count(&pdf).unwrap(), 1);
        let thumb = png_to_gray(&lib.page_png(&pdf, 0, 400).unwrap()).unwrap();
        assert_eq!(thumb.width(), 400);
        let region = Region {
            x: 0.0,
            y: 0.0,
            w: 0.5,
            h: 0.25,
        };
        let crop =
            png_to_gray(&lib.page_region_png(&pdf, 0, Some(region), 300.0).unwrap()).unwrap();
        let full = png_to_gray(&lib.page_region_png(&pdf, 0, None, 300.0).unwrap()).unwrap();
        assert!((crop.width() as f32 - full.width() as f32 * 0.5).abs() <= 2.0);
        assert!((crop.height() as f32 - full.height() as f32 * 0.25).abs() <= 2.0);
    }
}
