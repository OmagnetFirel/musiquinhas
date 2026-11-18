//! Builds a chord chart (chords over lyrics) from OCR word boxes.
//!
//! Layout rules for printed "cifras":
//! - lines whose words are (almost) all chord symbols are chord lines;
//! - a chord line attaches to the lyric line right below it in the same column;
//! - lyrics are usually monospaced, so a chord's horizontal position maps to a character
//!   offset of the lyric line (`(x − lyric_left) / char_width`);
//! - `[1a parte]` and `//` start sections; the first lines above the music are the
//!   title and the artist.

use musiquinhas_core::chord;
use musiquinhas_core::{ChordLine, ChordSection, PlacedChord};

use crate::ocr::Word;

#[derive(Debug, Clone, PartialEq)]
pub struct ChartDraft {
    pub title: Option<String>,
    pub composer: Option<String>,
    pub sections: Vec<ChordSection>,
}

#[derive(Debug, Clone)]
struct Line {
    words: Vec<Word>,
    left: u32,
    right: u32,
    top: u32,
    bottom: u32,
    column: usize,
}

impl Line {
    fn text(&self) -> String {
        self.words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn height(&self) -> u32 {
        self.bottom.saturating_sub(self.top).max(1)
    }
    fn mean_conf(&self) -> f32 {
        self.words.iter().map(|w| w.confidence).sum::<f32>() / self.words.len().max(1) as f32
    }
}

#[derive(Debug, PartialEq)]
enum Kind {
    Chords,
    Section(Option<String>),
    Lyrics,
}

/// Tokens OCR produces for a lone bold "C" and similar.
fn suspicious(w: &Word) -> bool {
    let t = w.text.as_str();
    w.confidence < 80.0
        || matches!(t, "[" | "]" | "(" | "|" | "l" | "I")
        || t.chars().all(|c| c.is_ascii_lowercase()) && t.len() == 1
}

fn section_name(text: &str) -> Option<Option<String>> {
    let t = text.trim();
    if t.chars().all(|c| c == '/' || c == '|' || c.is_whitespace()) && t.contains('/') {
        return Some(None);
    }
    let inner = t.strip_prefix('[')?.strip_suffix(']')?.trim();
    // OCR reads "1a" as "la" / "Ia".
    let fixed = regex_lite_fix(inner);
    Some(Some(fixed))
}

fn regex_lite_fix(s: &str) -> String {
    let mut out = s.to_owned();
    for bad in ["la ", "Ia ", "lª ", "Iª "] {
        if let Some(rest) = out.strip_prefix(bad) {
            out = format!("1ª {rest}");
        }
    }
    out.replace("1a ", "1ª ")
        .replace("2a ", "2ª ")
        .replace("3a ", "3ª ")
}

fn classify(line: &Line) -> Kind {
    let text = line.text();
    if let Some(name) = section_name(&text) {
        return Kind::Section(name);
    }
    let n = line.words.len();
    let chords = line
        .words
        .iter()
        .filter(|w| chord::parse_lenient(&w.text).is_some() || matches!(w.text.as_str(), "[" | "|"))
        .count();
    // Chord lines are sparse: lots of space between tokens.
    let ink: u32 = line.words.iter().map(|w| w.width).sum();
    let span = line.right.saturating_sub(line.left).max(1);
    let sparse = n == 1 || (ink as f32 / span as f32) < 0.6;
    let short = line.words.iter().all(|w| w.text.chars().count() <= 8);
    if sparse && (chords * 10 >= n * 7 || (n >= 2 && chords * 2 >= n && short)) {
        Kind::Chords
    } else {
        Kind::Lyrics
    }
}

/// Median width of one character in a line (monospaced lyrics).
fn char_width(line: &Line) -> f32 {
    let mut w: Vec<f32> = line
        .words
        .iter()
        .filter(|w| w.text.chars().count() >= 2)
        .map(|w| w.width as f32 / w.text.chars().count() as f32)
        .collect();
    if w.is_empty() {
        return (line.height() as f32 * 0.6).max(1.0);
    }
    w.sort_by(f32::total_cmp);
    w[w.len() / 2]
}

/// Rebuilds a lyric line with spaces so columns match the printed layout. Also returns
/// where each word starts in the text, to anchor chords on syllables.
fn layout_text(line: &Line, origin: u32, cw: f32) -> (String, Vec<(Word, usize)>) {
    let mut out = String::new();
    let mut starts = Vec::new();
    for w in &line.words {
        let col = ((w.left.saturating_sub(origin)) as f32 / cw).round() as usize;
        let len = out.chars().count();
        // One extra column is almost always rounding, not a real double space.
        if col > len + 2 {
            out.push_str(&" ".repeat(col - len));
        } else if len > 0 {
            out.push(' ');
        }
        starts.push((w.clone(), out.chars().count()));
        out.push_str(&w.text);
    }
    (out, starts)
}

/// Character offset in the rebuilt lyrics for a chord printed at `x`.
fn anchor(x: u32, starts: &[(Word, usize)], text_len: usize, cw: f32) -> usize {
    let Some(first) = starts.first() else {
        return 0;
    };
    if x < first.0.left {
        return 0;
    }
    // Last word starting at or before x.
    let (w, start) = starts
        .iter()
        .rev()
        .find(|(w, _)| w.left <= x + (cw * 0.5) as u32)
        .unwrap_or(first);
    let len = w.text.chars().count();
    let wcw = w.width as f32 / len.max(1) as f32;
    let within = ((x.saturating_sub(w.left)) as f32 / wcw).round() as usize;
    if within < len {
        start + within
    } else {
        // Past the end of the word: keep the printed gap.
        (start + len + ((x.saturating_sub(w.right())) as f32 / cw).round() as usize)
            .max(start + within.min(len))
            .min(text_len + 40)
    }
}

/// Groups words into lines and assigns columns (left/right halves of the page).
fn lines(words: &[Word], page_width: u32) -> Vec<Line> {
    let mut map: Vec<((u32, u32, u32), Vec<Word>)> = Vec::new();
    for w in words {
        let key = (w.block, w.par, w.line);
        match map.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(w.clone()),
            None => map.push((key, vec![w.clone()])),
        }
    }
    let mut out: Vec<Line> = map
        .into_iter()
        .map(|(_, mut ws)| {
            ws.sort_by_key(|w| w.left);
            let left = ws.iter().map(|w| w.left).min().unwrap_or(0);
            Line {
                left,
                right: ws.iter().map(Word::right).max().unwrap_or(0),
                top: ws.iter().map(|w| w.top).min().unwrap_or(0),
                bottom: ws.iter().map(|w| w.top + w.height).max().unwrap_or(0),
                column: usize::from(left as f32 > page_width as f32 * 0.45),
                words: ws,
            }
        })
        .collect();
    out.sort_by_key(|l| (l.column, l.top));
    out
}

/// Builds the chart. `reread` is asked to re-recognize doubtful chord tokens (a crop of
/// the image restricted to chord characters); it may return `None`.
pub fn build(
    words: &[Word],
    page_width: u32,
    beats_per_chord: f32,
    mut reread: impl FnMut(&Word) -> Option<String>,
) -> ChartDraft {
    let lines = lines(words, page_width);
    let kinds: Vec<Kind> = lines.iter().map(classify).collect();
    let first_music = kinds
        .iter()
        .position(|k| *k != Kind::Lyrics)
        .unwrap_or(lines.len());

    // Title/artist: the readable lines above the first chord or section line, skipping
    // logos (low confidence or all caps).
    let header: Vec<String> = lines[..first_music]
        .iter()
        .filter(|l| l.column == 0)
        .filter(|l| l.mean_conf() >= 70.0)
        .map(Line::text)
        .filter(|t| t.chars().any(char::is_lowercase))
        .collect();
    let title = header.first().cloned();
    let composer = header.get(1).cloned();

    let mut sections: Vec<ChordSection> = Vec::new();
    let mut current = ChordSection {
        name: None,
        lines: Vec::new(),
    };
    let flush = |sections: &mut Vec<ChordSection>, current: &mut ChordSection, name| {
        if !current.lines.is_empty() {
            sections.push(std::mem::replace(
                current,
                ChordSection {
                    name: None,
                    lines: Vec::new(),
                },
            ));
        }
        current.name = name;
    };

    let mut i = first_music;
    while i < lines.len() {
        match &kinds[i] {
            Kind::Section(name) => flush(&mut sections, &mut current, name.clone()),
            Kind::Lyrics => {
                // Lyrics without chords above them.
                let l = &lines[i];
                current.lines.push(ChordLine {
                    lyrics: layout_text(l, l.left, char_width(l)).0,
                    chords: Vec::new(),
                });
            }
            Kind::Chords => {
                let cl = &lines[i];
                let below = lines.get(i + 1).filter(|n| {
                    kinds[i + 1] == Kind::Lyrics
                        && n.column == cl.column
                        && n.top.saturating_sub(cl.bottom) < cl.height() * 3
                });
                let (origin, cw, lyrics, starts) = match below {
                    Some(l) => {
                        let cw = char_width(l);
                        let (text, starts) = layout_text(l, l.left, cw);
                        (l.left, cw, text, starts)
                    }
                    None => (
                        cl.left,
                        (cl.height() as f32 * 0.6).max(1.0),
                        String::new(),
                        Vec::new(),
                    ),
                };
                let text_len = lyrics.chars().count();
                let chords = cl
                    .words
                    .iter()
                    .map(|w| {
                        // Only re-read what does not parse: a restricted re-read can lose symbols
                        // (e.g. "Ebº" → "Eb").
                        let text = if suspicious(w) && chord::parse_lenient(&w.text).is_none() {
                            reread(w)
                                .filter(|t| !t.is_empty())
                                .unwrap_or_else(|| w.text.clone())
                        } else {
                            w.text.clone()
                        };
                        let parsed = chord::parse_lenient(&text);
                        PlacedChord {
                            symbol: parsed.as_ref().map_or(text.clone(), |c| c.symbol()),
                            char_offset: if starts.is_empty() {
                                ((w.left.saturating_sub(origin)) as f32 / cw).round() as usize
                            } else {
                                anchor(w.left, &starts, text_len, cw)
                            },
                            beats: beats_per_chord,
                            unknown: parsed.is_none(),
                        }
                    })
                    .collect();
                current.lines.push(ChordLine { lyrics, chords });
                if below.is_some() {
                    i += 1;
                }
            }
        }
        i += 1;
    }
    flush(&mut sections, &mut current, None);
    ChartDraft {
        title,
        composer,
        sections,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word on a monospaced grid: 20 px per character, lines 36 px apart.
    fn w(text: &str, col: u32, row: u32, block: u32, x0: u32) -> Word {
        Word {
            text: text.into(),
            confidence: 92.0,
            left: x0 + col * 20,
            top: 100 + row * 36,
            width: text.chars().count() as u32 * 20,
            height: 24,
            block,
            par: 1,
            line: row,
        }
    }

    #[test]
    fn builds_two_column_chart_with_sections() {
        let mut words = vec![
            w("Asa", 0, 0, 1, 100),
            w("branca", 4, 0, 1, 100),
            w("Luiz", 0, 1, 1, 100),
            w("Gonzaga", 5, 1, 1, 100),
            w("[1a", 0, 3, 2, 100),
            w("parte]", 4, 3, 2, 100),
            w("C", 4, 4, 2, 100),
            w("F", 15, 4, 2, 100),
            w("Quando", 0, 5, 2, 100),
            w("olhei", 7, 5, 2, 100),
            w("a", 13, 5, 2, 100),
            w("terra", 15, 5, 2, 100),
            // Right column: a lone bold C misread as "[".
            w("//", 0, 3, 3, 1300),
            w("G", 4, 4, 3, 1300),
            w("[", 10, 4, 3, 1300),
            w("Com", 0, 5, 3, 1300),
            w("a", 4, 5, 3, 1300),
            w("fogueira", 6, 5, 3, 1300),
        ];
        words
            .iter_mut()
            .filter(|x| x.text == "[")
            .for_each(|x| x.confidence = 0.0);
        let draft = build(&words, 2480, 4.0, |word| {
            (word.text == "[").then(|| "C".into())
        });

        assert_eq!(draft.title.as_deref(), Some("Asa branca"));
        assert_eq!(draft.composer.as_deref(), Some("Luiz Gonzaga"));
        assert_eq!(draft.sections.len(), 2);
        assert_eq!(draft.sections[0].name.as_deref(), Some("1ª parte"));
        let l = &draft.sections[0].lines[0];
        assert_eq!(l.lyrics, "Quando olhei a terra");
        let placed: Vec<_> = l
            .chords
            .iter()
            .map(|c| (c.symbol.as_str(), c.char_offset))
            .collect();
        assert_eq!(placed, vec![("C", 4), ("F", 15)]);

        let r = &draft.sections[1];
        assert_eq!(r.name, None);
        let syms: Vec<_> = r.lines[0]
            .chords
            .iter()
            .map(|c| c.symbol.as_str())
            .collect();
        assert_eq!(syms, vec!["G", "C"]);
        assert!(!r.lines[0].chords[1].unknown);
    }

    #[test]
    fn keeps_unknown_tokens_for_review() {
        let words = vec![
            w("Dm", 0, 0, 1, 100),
            w("X?", 8, 0, 1, 100),
            w("Eu", 0, 1, 1, 100),
            w("sei", 3, 1, 1, 100),
        ];
        let d = build(&words, 2480, 2.0, |_| None);
        let chords = &d.sections[0].lines[0].chords;
        assert_eq!(chords.len(), 2);
        assert!(chords[1].unknown);
        assert_eq!(chords[0].beats, 2.0);
    }
}
