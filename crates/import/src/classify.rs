//! PDF type classifier (heuristic). Pure: works on features extracted elsewhere.
//!
//! - **Score**: staves detected on the pages (or SMuFL music fonts embedded).
//! - **ChordChart**: no staves, text lines (chords over lyrics), usually 1–3 pages.
//! - **Book**: many pages mixing text and staves (method books, exercise collections):
//!   the user picks a page and crops one exercise.
//!
//! The result is only a suggestion: the UI shows the reasons and lets the user change it.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKind {
    Score,
    ChordChart,
    Book,
}

use DocKind as Kind;

#[derive(Debug, Clone, PartialEq)]
pub struct PageFeatures {
    pub index: usize,
    /// Non-whitespace characters in the PDF text layer.
    pub text_chars: usize,
    pub text_objects: usize,
    pub path_objects: usize,
    /// Fraction of the page covered by raster images (scans, "print to PDF").
    pub image_coverage: f32,
    /// Five-line staves detected on the rendered page.
    pub staves: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Classification {
    pub kind: Kind,
    /// 0..1, how sure the heuristic is.
    pub confidence: f32,
    /// Human-readable reasons (PT-BR), shown to the user.
    pub reasons: Vec<String>,
    /// True when pages are images (scan / print-to-PDF) rather than vector content.
    pub raster: bool,
}

/// Music fonts embedded by notation programs (MuseScore, Finale, Sibelius, Dorico, LilyPond).
const MUSIC_FONTS: &[&str] = &[
    "leland",
    "bravura",
    "mscore",
    "musejazz",
    "emmentaler",
    "petaluma",
    "finale",
    "maestro",
    "opus",
    "sebastian",
    "gonville",
    "lilyjazz",
    "fet",
];

pub fn is_music_font(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    MUSIC_FONTS.iter().any(|f| n.contains(f))
}

pub fn classify(page_count: usize, pages: &[PageFeatures], fonts: &[String]) -> Classification {
    let analysed = pages.len().max(1);
    let staves: usize = pages.iter().map(|p| p.staves).sum();
    let pages_with_staves = pages.iter().filter(|p| p.staves >= 2).count();
    let raster_pages = pages.iter().filter(|p| p.image_coverage > 0.6).count();
    let raster = raster_pages * 2 > analysed;
    let music_fonts: Vec<&String> = fonts.iter().filter(|f| is_music_font(f)).collect();
    let texty_pages = pages.iter().filter(|p| p.text_chars > 600).count();

    let mut reasons = Vec::new();
    if raster {
        reasons.push("páginas são imagens (escaneadas ou impressas em PDF)".to_owned());
    }
    if !music_fonts.is_empty() {
        let names: Vec<&str> = music_fonts.iter().map(|s| s.as_str()).collect();
        reasons.push(format!("fontes musicais embutidas: {}", names.join(", ")));
    }

    if page_count >= 8 && pages_with_staves > 0 {
        reasons.push(format!(
            "{page_count} páginas, pautas em {pages_with_staves} de {analysed} analisadas"
        ));
        if texty_pages > 0 {
            reasons.push("texto corrido entre os exercícios".to_owned());
        }
        return Classification {
            kind: Kind::Book,
            confidence: if texty_pages > 0 { 0.85 } else { 0.65 },
            reasons,
            raster,
        };
    }

    if staves > 0 || !music_fonts.is_empty() {
        reasons.push(format!("{staves} pautas detectadas"));
        let confidence = match (staves > 0, !music_fonts.is_empty()) {
            (true, true) => 0.95,
            (true, false) => 0.8,
            _ => 0.6,
        };
        return Classification {
            kind: Kind::Score,
            confidence,
            reasons,
            raster,
        };
    }

    reasons.push("nenhuma pauta encontrada: parece texto com acordes".to_owned());
    Classification {
        kind: Kind::ChordChart,
        confidence: if page_count <= 4 { 0.8 } else { 0.5 },
        reasons,
        raster,
    }
}

/// Counts five-line staves in a grayscale bitmap (row-major, 0 = black).
///
/// Staff lines are long, thin, dark horizontal runs; a staff is five of them with nearly
/// equal spacing. Works for vector renders and clean scans alike.
pub fn detect_staves(gray: &[u8], width: usize, height: usize) -> usize {
    if width == 0 || height < 10 || gray.len() < width * height {
        return 0;
    }
    // A row is "line-like" when a long horizontal run of dark pixels crosses it.
    let min_run = width * 3 / 10;
    let is_line_row: Vec<bool> = (0..height)
        .map(|y| {
            let row = &gray[y * width..(y + 1) * width];
            let mut best = 0usize;
            let mut run = 0usize;
            let mut gaps = 0usize;
            for &px in row {
                if px < 170 {
                    run += 1 + gaps;
                    gaps = 0;
                    best = best.max(run);
                } else if run > 0 && gaps < 3 {
                    // tolerate tiny breaks (scan noise, barline joins)
                    gaps += 1;
                } else {
                    run = 0;
                    gaps = 0;
                }
            }
            best >= min_run
        })
        .collect();

    // Merge adjacent line rows into line centers.
    let mut lines: Vec<f32> = Vec::new();
    let mut y = 0;
    while y < height {
        if is_line_row[y] {
            let start = y;
            while y < height && is_line_row[y] {
                y += 1;
            }
            let thickness = y - start;
            if thickness <= height / 100 + 3 {
                lines.push((start + y - 1) as f32 / 2.0);
            }
        } else {
            y += 1;
        }
    }

    // Greedy: five consecutive lines with consistent spacing form a staff.
    let max_gap = height as f32 * 0.03;
    let min_gap = 2.0;
    let mut staves = 0;
    let mut i = 0;
    while i + 4 < lines.len() {
        let gaps: Vec<f32> = (0..4).map(|k| lines[i + k + 1] - lines[i + k]).collect();
        let mean = gaps.iter().sum::<f32>() / 4.0;
        let even = gaps.iter().all(|g| (g - mean).abs() <= mean * 0.25 + 0.75);
        if even && mean >= min_gap && mean <= max_gap {
            staves += 1;
            i += 5;
        } else {
            i += 1;
        }
    }
    staves
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws `n` staves (5 lines, spacing `sp`) on a white canvas.
    fn canvas(w: usize, h: usize, staves: &[(usize, usize)]) -> Vec<u8> {
        let mut g = vec![255u8; w * h];
        for &(top, sp) in staves {
            for k in 0..5 {
                let y = top + k * sp;
                for x in w / 10..w * 9 / 10 {
                    g[y * w + x] = 0;
                }
            }
        }
        g
    }

    #[test]
    fn detects_staves_and_ignores_text_like_rows() {
        let (w, h) = (1200, 1600);
        let mut g = canvas(w, h, &[(100, 10), (300, 10), (500, 12)]);
        // A short dark row (a word underline) must not count.
        for x in 100..200 {
            g[900 * w + x] = 0;
        }
        // Four lines only: not a staff.
        for k in 0..4 {
            for x in 100..1100 {
                g[(1100 + k * 10) * w + x] = 0;
            }
        }
        assert_eq!(detect_staves(&g, w, h), 3);
        assert_eq!(detect_staves(&vec![255; w * h], w, h), 0);
    }

    fn page(staves: usize, text: usize, image: f32) -> PageFeatures {
        PageFeatures {
            index: 0,
            text_chars: text,
            text_objects: 0,
            path_objects: 0,
            image_coverage: image,
            staves,
        }
    }

    #[test]
    fn classifies_the_three_paths() {
        let score = classify(1, &[page(10, 200, 0.0)], &["Leland".into(), "Edwin".into()]);
        assert_eq!(score.kind, Kind::Score);
        assert!(score.confidence > 0.9);

        let chart = classify(1, &[page(0, 0, 1.0)], &[]);
        assert_eq!(chart.kind, Kind::ChordChart);
        assert!(chart.raster);

        let pages: Vec<_> = (0..12)
            .map(|i| page(if i % 2 == 0 { 4 } else { 0 }, 1500, 1.0))
            .collect();
        let book = classify(72, &pages, &[]);
        assert_eq!(book.kind, Kind::Book);
        assert!(book.reasons.iter().any(|r| r.contains("72 páginas")));
    }
}
