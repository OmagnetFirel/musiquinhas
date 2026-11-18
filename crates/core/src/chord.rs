//! Chord symbols: parsing, normalization, transposition and chord tones.
//!
//! Accepts the notations found in Brazilian and jazz charts: `Eb°`, `Ebº`, `F#m7`,
//! `B7(9)`, `B7(♭9)`, `EΔ7(♯11)`, `E7M`, `Am7(b5)`, `Bø`, `A13`, `G4` (sus4), `C/E`,
//! `D7/F#`, `B7alt`, and Latin root names (`Dó`, `ré`, `sib`, `Fá#m`).

use serde::{Deserialize, Serialize};

const SHARP_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const FLAT_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Major,
    Minor,
    Diminished,
    HalfDiminished,
    Augmented,
    Sus2,
    Sus4,
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seventh {
    Minor,
    Major,
    Diminished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    /// Pitch class of the root, 0 = C.
    pub root: u8,
    /// Root spelled with flats (`Eb`) or sharps (`F#`), following the input.
    pub root_name: String,
    pub quality: Quality,
    pub seventh: Option<Seventh>,
    /// Tensions as written, normalized (`9`, `b9`, `#11`, `13`, `6`, `add9`, `alt`).
    pub extensions: Vec<String>,
    pub bass: Option<(u8, String)>,
    /// Written as `C9`/`A13` (implied seventh) rather than `C7(9)`; kept for display.
    #[serde(default)]
    pub compact: bool,
}

fn letter_pc(c: char) -> Option<u8> {
    Some(match c.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    })
}

const LATIN: [(&str, char); 10] = [
    ("dó", 'C'),
    ("do", 'C'),
    ("ré", 'D'),
    ("re", 'D'),
    ("mi", 'E'),
    ("fá", 'F'),
    ("fa", 'F'),
    ("sol", 'G'),
    ("lá", 'A'),
    ("si", 'B'),
];

/// Parses a root note at the start of `s`. Returns (pitch class, spelled name, rest).
fn parse_root(s: &str) -> Option<(u8, String, &str)> {
    let lower = s.to_lowercase();
    // Latin names first (longest match: "sol" before "si").
    let mut latin: Option<(char, usize)> = None;
    for (name, letter) in LATIN {
        if lower.starts_with(name) && latin.is_none_or(|(_, l)| name.len() > l) {
            latin = Some((letter, name.len()));
        }
    }
    let (letter, consumed) = match latin {
        Some((letter, bytes)) => {
            // Map byte length of the lowercase name back onto `s` (same char count).
            let chars = lower[..bytes].chars().count();
            let idx = s.char_indices().nth(chars).map_or(s.len(), |(i, _)| i);
            (letter, idx)
        }
        None => {
            let c = s.chars().next()?;
            if !('A'..='G').contains(&c) {
                return None;
            }
            (c, c.len_utf8())
        }
    };
    let mut pc = letter_pc(letter)?;
    let mut rest = &s[consumed..];
    let mut acc = String::new();
    loop {
        let mut chars = rest.chars();
        match chars.next() {
            Some('#' | '♯') => {
                pc = (pc + 1) % 12;
                acc.push('#');
            }
            Some('b' | '♭') if !rest.starts_with("b5") || acc.is_empty() && latin.is_some() => {
                pc = (pc + 11) % 12;
                acc.push('b');
            }
            _ => break,
        }
        rest = chars.as_str();
    }
    Some((pc, format!("{letter}{acc}"), rest))
}

fn take<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| s.strip_prefix(p))
}

/// Parses a chord symbol. Returns `None` if any part of the text is not understood.
pub fn parse(input: &str) -> Option<Chord> {
    let s = input.trim();
    if s.is_empty() || s.chars().count() > 16 {
        return None;
    }
    let (root, root_name, mut rest) = parse_root(s)?;

    // Slash bass.
    let mut bass = None;
    if let Some(i) = rest.rfind('/') {
        let b = &rest[i + 1..];
        if let Some((pc, name, tail)) = parse_root(b) {
            if tail.is_empty() {
                bass = Some((pc, name));
                rest = &rest[..i];
            }
        }
    }

    let mut quality = Quality::Major;
    let mut seventh = None;
    let mut extensions: Vec<String> = Vec::new();
    let mut compact = false;

    // Quality.
    if let Some(r) = take(rest, &["m7(b5)", "m7b5", "m7(♭5)", "ø7", "ø"]) {
        quality = Quality::HalfDiminished;
        seventh = Some(Seventh::Minor);
        rest = r;
    } else if let Some(r) = take(rest, &["dim7", "°7", "º7", "o7"]) {
        quality = Quality::Diminished;
        seventh = Some(Seventh::Diminished);
        rest = r;
    } else if let Some(r) = take(rest, &["dim", "°", "º"]) {
        quality = Quality::Diminished;
        rest = r;
    } else if rest == "o" {
        quality = Quality::Diminished;
        rest = "";
    } else if let Some(r) = take(rest, &["aug", "+5", "(#5)"]) {
        quality = Quality::Augmented;
        rest = r;
    } else if rest.starts_with('+') && !rest.starts_with("+7") {
        quality = Quality::Augmented;
        rest = &rest[1..];
    } else if let Some(r) = take(rest, &["maj", "Maj", "Δ", "M"]) {
        // "M" alone (C M) is major; "M7"/"Δ7"/"maj7" → major seventh below.
        seventh = Some(Seventh::Major);
        rest = r.strip_prefix('7').unwrap_or(r);
    } else if let Some(r) = take(rest, &["min", "mi", "m", "-"]) {
        quality = Quality::Minor;
        rest = r;
    }

    // Sevenths and sixths.
    if seventh.is_none() {
        if let Some(r) = take(rest, &["7M", "7+", "maj7", "Δ7", "Δ"]) {
            seventh = Some(Seventh::Major);
            rest = r;
        } else if let Some(r) = rest.strip_prefix('7') {
            seventh = Some(if quality == Quality::Diminished {
                Seventh::Diminished
            } else {
                Seventh::Minor
            });
            rest = r;
        } else if let Some(r) = rest.strip_prefix("13") {
            seventh = Some(Seventh::Minor);
            extensions.push("13".into());
            compact = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("11") {
            seventh = Some(Seventh::Minor);
            extensions.push("11".into());
            compact = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix('9') {
            seventh = Some(Seventh::Minor);
            extensions.push("9".into());
            compact = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix('6') {
            extensions.push("6".into());
            rest = r;
        } else if let Some(r) = rest.strip_prefix('5') {
            quality = Quality::Power;
            rest = r;
        }
    }
    if let Some(r) = take(rest, &["sus4", "sus", "4"]) {
        quality = Quality::Sus4;
        rest = r;
    } else if let Some(r) = take(rest, &["sus2", "2"]) {
        quality = Quality::Sus2;
        rest = r;
    }

    // Tensions: "(9)", "(b9)", "(#11)", "9", "b13", "add9", "alt", possibly several.
    let mut guard = 0;
    while !rest.is_empty() && guard < 8 {
        guard += 1;
        let inner = rest.strip_prefix('(').unwrap_or(rest);
        let (body, after) = match inner.find(')') {
            Some(i) if rest.starts_with('(') => (&inner[..i], &inner[i + 1..]),
            _ => (inner, ""),
        };
        let mut ok = true;
        for t in body.split([',', ' ']).filter(|t| !t.is_empty()) {
            let t = t.replace(['♭', '-'], "b").replace(['♯', '+'], "#");
            let valid = [
                "b9", "9", "#9", "11", "#11", "b13", "13", "6", "b5", "#5", "add9", "add2", "alt",
                "4",
            ];
            if valid.contains(&t.as_str()) {
                extensions.push(if t == "add2" { "add9".into() } else { t });
            } else {
                ok = false;
            }
        }
        if !ok {
            return None;
        }
        rest = after;
    }
    if !rest.is_empty() {
        return None;
    }
    extensions.dedup();
    Some(Chord {
        root,
        root_name,
        quality,
        seventh,
        extensions,
        bass,
        compact,
    })
}

/// Parses with OCR-tolerant fixes: lowercase single root letters ("c" → "C"), "o"/"*º"
/// diminished marks and stray punctuation.
pub fn parse_lenient(input: &str) -> Option<Chord> {
    let cleaned: String = input
        .trim_matches(|c: char| matches!(c, '.' | ',' | ';' | ':' | '|' | '\'' | '"' | '*'))
        .replace('*', "")
        .to_owned();
    if let Some(c) = parse(&cleaned) {
        return Some(c);
    }
    let mut chars = cleaned.chars();
    let first = chars.next()?;
    if ('a'..='g').contains(&first) {
        let fixed: String = std::iter::once(first.to_ascii_uppercase())
            .chain(chars)
            .collect();
        return parse(&fixed);
    }
    None
}

impl Chord {
    /// Normalized symbol, Brazilian style (`7M` for major seventh, `°` for diminished).
    pub fn symbol(&self) -> String {
        let mut s = self.root_name.clone();
        match (self.quality, self.seventh) {
            (Quality::Minor, _) => s.push('m'),
            (Quality::Diminished, _) => s.push('°'),
            (Quality::HalfDiminished, _) => s.push_str("m7(b5)"),
            (Quality::Augmented, _) => s.push('+'),
            (Quality::Power, _) => s.push('5'),
            _ => {}
        }
        if self.quality != Quality::HalfDiminished {
            let has_13 = self.compact && self.extensions.iter().any(|e| e == "13");
            let has_11 = self.compact && self.extensions.iter().any(|e| e == "11");
            let has_9 = self.compact && self.extensions.iter().any(|e| e == "9");
            match self.seventh {
                Some(Seventh::Major) => s.push_str("7M"),
                Some(Seventh::Diminished) => s.push('7'),
                Some(Seventh::Minor) if has_13 && self.extensions.len() == 1 => s.push_str("13"),
                Some(Seventh::Minor) if has_11 && self.extensions.len() == 1 => s.push_str("11"),
                Some(Seventh::Minor) if has_9 && self.extensions.len() == 1 => s.push('9'),
                Some(Seventh::Minor) => s.push('7'),
                None => {}
            }
        }
        match self.quality {
            Quality::Sus4 => s.push_str("sus4"),
            Quality::Sus2 => s.push_str("sus2"),
            _ => {}
        }
        let shown: Vec<&String> = self
            .extensions
            .iter()
            .filter(|e| {
                // Already spelled in the main symbol.
                !(self.compact
                    && self.seventh == Some(Seventh::Minor)
                    && self.extensions.len() == 1
                    && matches!(e.as_str(), "9" | "11" | "13"))
            })
            .collect();
        if shown.len() == 1 && shown[0] == "6" {
            s.push('6');
        } else if !shown.is_empty() {
            let list: Vec<&str> = shown.iter().map(|e| e.as_str()).collect();
            s.push_str(&format!("({})", list.join(",")));
        }
        if let Some((_, b)) = &self.bass {
            s.push('/');
            s.push_str(b);
        }
        s
    }

    /// Semitone offsets from the root (root position, may exceed an octave for tensions).
    pub fn intervals(&self) -> Vec<u8> {
        let mut v: Vec<u8> = match self.quality {
            Quality::Major => vec![0, 4, 7],
            Quality::Minor => vec![0, 3, 7],
            Quality::Diminished | Quality::HalfDiminished => vec![0, 3, 6],
            Quality::Augmented => vec![0, 4, 8],
            Quality::Sus2 => vec![0, 2, 7],
            Quality::Sus4 => vec![0, 5, 7],
            Quality::Power => vec![0, 7],
        };
        match self.seventh {
            Some(Seventh::Minor) => v.push(10),
            Some(Seventh::Major) => v.push(11),
            Some(Seventh::Diminished) => v.push(9),
            None => {}
        }
        for e in &self.extensions {
            let i = match e.as_str() {
                "6" => 9,
                "b9" => 13,
                "9" | "add9" => 14,
                "#9" => 15,
                "11" | "4" => 17,
                "#11" => 18,
                "b13" => 20,
                "13" => 21,
                "b5" => {
                    if let Some(f) = v.iter_mut().find(|x| **x == 7) {
                        *f = 6;
                    }
                    continue;
                }
                "#5" => {
                    if let Some(f) = v.iter_mut().find(|x| **x == 7) {
                        *f = 8;
                    }
                    continue;
                }
                "alt" => {
                    v.extend([13, 15]);
                    continue;
                }
                _ => continue,
            };
            v.push(i);
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Transposes by semitones, choosing flats or sharps from the direction of the move.
    pub fn transposed(&self, semitones: i32) -> Chord {
        let flats = semitones < 0 || self.root_name.contains('b');
        let names = if flats { FLAT_NAMES } else { SHARP_NAMES };
        let shift = |pc: u8| ((i32::from(pc) + semitones).rem_euclid(12)) as u8;
        let root = shift(self.root);
        Chord {
            root,
            root_name: names[root as usize].to_owned(),
            bass: self
                .bass
                .as_ref()
                .map(|(pc, _)| (shift(*pc), names[shift(*pc) as usize].to_owned())),
            ..self.clone()
        }
    }
}

/// Convenience: normalized symbol of a parsable string.
pub fn normalize(input: &str) -> Option<String> {
    parse(input).map(|c| c.symbol())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_common_notations() {
        let cases = [
            ("C", "C"),
            ("Dm", "Dm"),
            ("Eb°", "Eb°"),
            ("Ebº", "Eb°"),
            ("Ebo", "Eb°"),
            ("F#m7", "F#m7"),
            ("B7(9)", "B7(9)"),
            ("B7(♭9)", "B7(b9)"),
            ("B7b9", "B7(b9)"),
            ("EΔ7(♯11)", "E7M(#11)"),
            ("Emaj7", "E7M"),
            ("E7M", "E7M"),
            ("A13", "A13"),
            ("Am7(b5)", "Am7(b5)"),
            ("Bø", "Bm7(b5)"),
            ("G4", "Gsus4"),
            ("Gsus4", "Gsus4"),
            ("C/E", "C/E"),
            ("D7/F#", "D7/F#"),
            ("C#m6", "C#m6"),
            ("B7alt", "B7(alt)"),
            ("Bb", "Bb"),
            ("F#7(b9)", "F#7(b9)"),
            ("Bdim7", "B°7"),
            ("C9", "C9"),
            ("Caug", "C+"),
        ];
        for (input, want) in cases {
            assert_eq!(normalize(input).as_deref(), Some(want), "{input}");
        }
    }

    #[test]
    fn rejects_words() {
        for w in [
            "Eu", "tenho", "Como", "Nada", "Am7x", "Hello", "parte]", "//", "",
        ] {
            assert_eq!(normalize(w), None, "{w}");
        }
    }

    #[test]
    fn latin_roots() {
        assert_eq!(normalize("ré").as_deref(), Some("D"));
        assert_eq!(normalize("sib").as_deref(), Some("Bb"));
        assert_eq!(normalize("Fá#m").as_deref(), Some("F#m"));
        assert_eq!(normalize("Sol7").as_deref(), Some("G7"));
        assert_eq!(normalize("lá").as_deref(), Some("A"));
    }

    #[test]
    fn lenient_fixes_ocr_noise() {
        assert_eq!(parse_lenient("c").map(|c| c.symbol()).as_deref(), Some("C"));
        assert_eq!(
            parse_lenient("Eb*º").map(|c| c.symbol()).as_deref(),
            Some("Eb°")
        );
        assert_eq!(
            parse_lenient("G,").map(|c| c.symbol()).as_deref(),
            Some("G")
        );
    }

    #[test]
    fn chord_tones() {
        assert_eq!(parse("C").unwrap().intervals(), vec![0, 4, 7]);
        assert_eq!(parse("Dm7").unwrap().intervals(), vec![0, 3, 7, 10]);
        assert_eq!(parse("Eb°").unwrap().intervals(), vec![0, 3, 6]);
        assert_eq!(parse("B7(b9)").unwrap().intervals(), vec![0, 4, 7, 10, 13]);
        assert_eq!(parse("Am7(b5)").unwrap().intervals(), vec![0, 3, 6, 10]);
        assert_eq!(parse("C6").unwrap().intervals(), vec![0, 4, 7, 9]);
        let c = parse("D7/F#").unwrap();
        assert_eq!(c.bass.as_ref().unwrap().0, 6);
    }

    #[test]
    fn transposes() {
        assert_eq!(parse("C").unwrap().transposed(2).symbol(), "D");
        assert_eq!(parse("Am7").unwrap().transposed(-2).symbol(), "Gm7");
        assert_eq!(parse("Eb°").unwrap().transposed(1).symbol(), "E°");
        assert_eq!(parse("D7/F#").unwrap().transposed(-1).symbol(), "Db7/F");
    }
}
