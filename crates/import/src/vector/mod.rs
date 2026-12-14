//! Vector importer: reads notation programs' PDFs (MuseScore and others that embed SMuFL
//! fonts) straight from the PDF objects, without rasterizing. See docs/adr/0023.
//!
//! Every notehead, rest, clef or accidental is a font glyph with a known code point and an
//! exact position; staff lines, stems and barlines are strokes, beams are filled
//! quadrilaterals and ties are filled curves. [`extract`] turns a page into those
//! primitives (the only part that touches PDFium), [`recognize`] rebuilds the music and
//! [`write`] emits MusicXML for the rest of the pipeline (review, player, practice).

pub mod recognize;
pub mod smufl;
pub mod write;

use std::path::Path;

use pdfium_render::prelude::*;

use crate::pdf::{PdfiumLib, Region};
use crate::{ImportError, Result};

/// A music-font glyph. Coordinates are PDF points with the origin at the top-left of the
/// page (y grows downward); `(x, y)` is the glyph origin (SMuFL: left edge, baseline).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub cp: u32,
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// A character of ordinary text (chord symbols, lyrics, tempo, titles, tuplet numbers…).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextChar {
    pub ch: char,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub size: f32,
    pub italic: bool,
    pub bold: bool,
}

/// A straight stroked segment (staff lines, ledger lines, stems, barlines, brackets).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub width: f32,
}

/// Any other path (one subpath): beams and thick barlines (filled polygons), ties and
/// slurs (filled curves), volta and tuplet brackets (stroked polylines), boxes.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub points: Vec<(f32, f32)>,
    pub curved: bool,
    pub filled: bool,
    pub stroked: bool,
}

impl Shape {
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in &self.points {
            b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        }
        b
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub glyphs: Vec<Glyph>,
    pub texts: Vec<TextChar>,
    pub lines: Vec<Line>,
    pub shapes: Vec<Shape>,
}

impl Page {
    /// Keeps only what lies inside `r` (page-relative 0..1, origin top-left).
    pub fn crop(&mut self, r: Region) {
        let (x0, y0) = (r.x * self.width, r.y * self.height);
        let (x1, y1) = (x0 + r.w * self.width, y0 + r.h * self.height);
        let inside = |x: f32, y: f32| x >= x0 && x <= x1 && y >= y0 && y <= y1;
        self.glyphs.retain(|g| inside(g.x, g.y));
        self.texts.retain(|t| inside(t.x, t.y));
        self.lines
            .retain(|l| inside(l.x0, l.y0) && inside(l.x1, l.y1));
        self.shapes.retain(|s| {
            let b = s.bounds();
            inside(b.0, b.1) && inside(b.2, b.3)
        });
    }
}

/// Result of a vector conversion.
#[derive(Debug, Clone)]
pub struct Conversion {
    pub musicxml: String,
    pub report: recognize::Report,
}

/// True when the PDF embeds a SMuFL music font (the vector importer can read it).
pub fn has_smufl_font(fonts: &[String]) -> bool {
    fonts.iter().any(|f| smufl::is_smufl_font(f))
}

/// Converts a notation program's PDF (all pages, one page, or a region of a page).
pub fn convert(
    lib: &PdfiumLib,
    path: &Path,
    page: Option<usize>,
    region: Option<Region>,
) -> Result<Conversion> {
    let mut pages = extract(lib, path, page)?;
    if let Some(r) = region {
        for p in &mut pages {
            p.crop(r);
        }
    }
    let score = recognize::recognize(&pages)?;
    let report = score.report.clone();
    Ok(Conversion {
        musicxml: write::musicxml(&score),
        report,
    })
}

/// Reads the drawing primitives of the pages (all, or just `only`).
pub fn extract(lib: &PdfiumLib, path: &Path, only: Option<usize>) -> Result<Vec<Page>> {
    let pdfium = lib.pdfium()?;
    let doc = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| ImportError::Pdf(e.to_string()))?;
    let mut out = Vec::new();
    for (i, page) in doc.pages().iter().enumerate() {
        if only.is_some_and(|o| o != i) {
            continue;
        }
        out.push(read_page(&page)?);
    }
    Ok(out)
}

/// A text object already read: font, size, bounds width and height, origin, text.
type SeenText = (String, f32, f32, f32, (f32, f32), String);

fn read_page(page: &PdfPage<'_>) -> Result<Page> {
    let err = |e: PdfiumError| ImportError::Pdf(e.to_string());
    let h = page.height().value;
    let mut p = Page {
        width: page.width().value,
        height: h,
        ..Page::default()
    };

    // Text objects one by one: PDFium's text layer drops a character that overlaps an
    // identical one (it takes it for fake bold), which loses the "4" under a "4" in 4/4.
    // Such objects come back empty and take the text of the object they duplicate.
    let text_page = page.text().map_err(err)?;
    // font, size, bounds width and height, origin, text
    let mut seen: Vec<SeenText> = Vec::new();
    for obj in page.objects().iter() {
        let PdfPageObject::Text(t) = &obj else {
            continue;
        };
        let font = t.font();
        let name = format!("{} {}", font.family(), font.name());
        let size = t.scaled_font_size().value;
        let Ok(m) = t.matrix() else { continue };
        let (ox, oy) = (m.e(), m.f());
        let (bw, bh) = obj
            .bounds()
            .map(|b| (b.width().value, b.height().value))
            .unwrap_or((0.0, 0.0));
        let mut s = text_page.for_object(t);
        if s.trim().is_empty() {
            // Spaces have empty bounds; a dropped duplicate has the bounds of its twin and
            // overlaps it (a chord's next notehead, the "4" under a "4").
            if bw * bh <= 0.0 {
                continue;
            }
            let twin = seen
                .iter()
                .filter(|p| {
                    p.0 == name
                        && (p.1 - size).abs() < 0.01
                        && (p.2 - bw).abs() < 0.05
                        && (p.3 - bh).abs() < 0.05
                        && (p.4 .0 - ox).abs() <= bw
                        && (p.4 .1 - oy).abs() <= bh * 1.5
                })
                .min_by(|a, b| {
                    let da = (a.4 .0 - ox).hypot(a.4 .1 - oy);
                    let db = (b.4 .0 - ox).hypot(b.4 .1 - oy);
                    da.total_cmp(&db)
                });
            match twin {
                Some(p) => s = p.5.clone(),
                None => continue,
            }
        }
        seen.push((name.clone(), size, bw, bh, (ox, oy), s.clone()));
        let chars: Vec<char> = s.chars().collect();
        let width_all = if bw > 0.0 { bw } else { size * 0.5 };
        let mut placed: Vec<(f32, f32, f32)> = Vec::new();
        if chars.len() > 1 {
            if let Ok(cs) = text_page.chars_for_object(t) {
                for c in cs.iter() {
                    let Ok((x, y)) = c.origin() else { continue };
                    let w = c
                        .tight_bounds()
                        .map(|b| b.width().value)
                        .unwrap_or(size * 0.5);
                    placed.push((x.value, y.value, w));
                }
            }
        }
        if placed.len() != chars.len() {
            let step = width_all / chars.len().max(1) as f32;
            placed = (0..chars.len())
                .map(|i| (ox + step * i as f32, oy, step))
                .collect();
        }
        let lower = name.to_ascii_lowercase();
        let smufl_font = smufl::is_smufl_font(&name);
        let text_font = lower.contains("text");
        for (ch, (x, y, w)) in chars.into_iter().zip(placed) {
            let (x, y) = (x, h - y);
            let cp = ch as u32;
            // Chord symbols set in a text font use private glyphs for ♭, ♯, Δ…
            let ch = if text_font {
                smufl::text_char(cp).unwrap_or(ch)
            } else {
                ch
            };
            let cp = ch as u32;
            if smufl_font && (0xE000..=0xF8FF).contains(&cp) {
                p.glyphs.push(Glyph { cp, x, y, size });
            } else if !ch.is_whitespace() {
                p.texts.push(TextChar {
                    ch,
                    x,
                    y,
                    width: w,
                    size,
                    italic: lower.contains("italic")
                        || lower.contains("oblique")
                        || lower.contains("bdita"),
                    bold: lower.contains("bold") || lower.contains("bdita"),
                });
            }
        }
    }

    for obj in page.objects().iter() {
        let PdfPageObject::Path(path) = &obj else {
            continue;
        };
        let filled = path.fill_mode().is_ok_and(|m| m != PdfPathFillMode::None);
        let stroked = path.is_stroked().unwrap_or(false);
        let Ok(m) = path.matrix() else { continue };
        // Stroke width scales with the object's transform.
        let scale = (m.a() * m.d() - m.b() * m.c()).abs().sqrt();
        let width = obj.stroke_width().map(|w| w.value * scale).unwrap_or(0.0);

        let mut sub: Vec<(f32, f32)> = Vec::new();
        let mut curved = false;
        let flush = |pts: &mut Vec<(f32, f32)>, curved: &mut bool, p: &mut Page| {
            if pts.len() == 2 && !*curved && stroked {
                p.lines.push(Line {
                    x0: pts[0].0,
                    y0: pts[0].1,
                    x1: pts[1].0,
                    y1: pts[1].1,
                    width,
                });
            } else if pts.len() >= 2 {
                p.shapes.push(Shape {
                    points: std::mem::take(pts),
                    curved: *curved,
                    filled,
                    stroked,
                });
            }
            pts.clear();
            *curved = false;
        };
        for seg in path.segments().transform(m).iter() {
            let pt = (seg.x().value, h - seg.y().value);
            match seg.segment_type() {
                PdfPathSegmentType::MoveTo => {
                    flush(&mut sub, &mut curved, &mut p);
                    sub.push(pt);
                }
                PdfPathSegmentType::BezierTo => {
                    curved = true;
                    sub.push(pt);
                }
                _ => {
                    if sub.last() != Some(&pt) {
                        sub.push(pt);
                    }
                }
            }
        }
        flush(&mut sub, &mut curved, &mut p);
    }
    Ok(p)
}
