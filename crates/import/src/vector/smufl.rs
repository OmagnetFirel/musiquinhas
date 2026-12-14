//! SMuFL code points used by the vector importer (https://w3c.github.io/smufl/).
//!
//! Only what affects playback or structure is mapped; everything else is `Other` and
//! ignored (articulations, dynamics, ornaments…).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    DoubleWhole,
    Whole,
    Half,
    Black,
}

impl Head {
    /// Width in staff spaces (Leland/Bravura metrics; other SMuFL fonts are close).
    pub fn width(self) -> f32 {
        match self {
            Head::DoubleWhole => 2.5,
            Head::Whole => 1.69,
            Head::Half | Head::Black => 1.18,
        }
    }
    /// Value in quarters before flags, beams and dots.
    pub fn quarters(self) -> f64 {
        match self {
            Head::DoubleWhole => 8.0,
            Head::Whole => 4.0,
            Head::Half => 2.0,
            Head::Black => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClefSign {
    G,
    F,
    C,
    Percussion,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sym {
    Head(Head),
    /// Rest value as log2 of its length in whole notes (−1 breve, 0 whole, 2 quarter…).
    Rest(i32),
    /// Multi-measure rest bar (the count is written with time-signature digits).
    MultiRest,
    /// Sign and octave transposition (−1 for the tenor "8vb" G clef).
    Clef(ClefSign, i32),
    /// Chromatic alteration in semitones; `Some(0)` is a natural.
    Accidental(i32),
    TimeDigit(u32),
    CommonTime,
    CutTime,
    /// Number of flags.
    Flag(u32),
    Dot,
    RepeatDot,
    RepeatDots,
    /// Octaves of an ottava mark; 0 when the glyph is just "8" (direction from placement).
    Ottava(i32),
    TupletDigit(u32),
    /// Metronome mark note, in quarters (1.0 = ♩).
    MetNote(f64),
    Brace,
    Other,
}

pub fn classify(cp: u32) -> Sym {
    use Sym::*;
    match cp {
        0xE0A0 | 0xE0A1 | 0xE0A6 => Head(self::Head::DoubleWhole),
        0xE0A2 | 0xE0A7 | 0xE0FA => Head(self::Head::Whole),
        0xE0A3 | 0xE0A8 | 0xE0FB => Head(self::Head::Half),
        0xE0A4 | 0xE0A9 | 0xE0F9 => Head(self::Head::Black),
        // Slash noteheads (rhythm notation) behave like ordinary heads.
        0xE100 | 0xE101 => Head(self::Head::Black),
        0xE102 => Head(self::Head::Whole),
        0xE103 => Head(self::Head::Half),
        0xE4E0 => Rest(-3),
        0xE4E1 => Rest(-2),
        0xE4E2 => Rest(-1),
        0xE4E3 | 0xE4F4 => Rest(0),
        0xE4E4 | 0xE4F5 => Rest(1),
        0xE4E5..=0xE4EA => Rest(cp as i32 - 0xE4E5 + 2),
        0xE4EE | 0xE4EF => MultiRest,
        0xE050 | 0xE07A => Clef(ClefSign::G, 0),
        0xE051 => Clef(ClefSign::G, -2),
        0xE052 | 0xE055 | 0xE056 => Clef(ClefSign::G, -1),
        0xE053 => Clef(ClefSign::G, 1),
        0xE054 => Clef(ClefSign::G, 2),
        0xE05C | 0xE07B => Clef(ClefSign::C, 0),
        0xE05D => Clef(ClefSign::C, -1),
        0xE062 | 0xE07C => Clef(ClefSign::F, 0),
        0xE063 => Clef(ClefSign::F, -2),
        0xE064 => Clef(ClefSign::F, -1),
        0xE065 => Clef(ClefSign::F, 1),
        0xE066 => Clef(ClefSign::F, 2),
        0xE069 | 0xE06A => Clef(ClefSign::Percussion, 0),
        0xE260 => Accidental(-1),
        0xE261 => Accidental(0),
        0xE262 => Accidental(1),
        0xE263 => Accidental(2),
        0xE264 => Accidental(-2),
        0xE080..=0xE089 => TimeDigit(cp - 0xE080),
        0xE08A => CommonTime,
        0xE08B => CutTime,
        0xE240..=0xE24F => Flag((cp - 0xE240) / 2 + 1),
        0xE1E7 => Dot,
        0xE044 => RepeatDot,
        0xE043 => RepeatDots,
        0xE510 => Ottava(0),
        0xE511 => Ottava(1),
        0xE512 | 0xE513 | 0xE51C => Ottava(-1),
        0xE514 | 0xE515 => Ottava(2),
        0xE516 | 0xE517 | 0xE51D => Ottava(-2),
        0xE880..=0xE889 => TupletDigit(cp - 0xE880),
        0xE1D0 | 0xE1D1 => MetNote(8.0),
        0xE1D2 => MetNote(4.0),
        0xE1D3 | 0xE1D4 => MetNote(2.0),
        0xE1D5 | 0xE1D6 => MetNote(1.0),
        0xE1D7 | 0xE1D8 => MetNote(0.5),
        0xE1D9 | 0xE1DA => MetNote(0.25),
        // "Metronome marks" block (MuseScore 4 tempo text).
        0xECA0 | 0xECA1 => MetNote(8.0),
        0xECA2 => MetNote(4.0),
        0xECA3 | 0xECA4 => MetNote(2.0),
        0xECA5 | 0xECA6 => MetNote(1.0),
        0xECA7 | 0xECA8 => MetNote(0.5),
        0xECA9 | 0xECAA => MetNote(0.25),
        0xE000 => Brace,
        _ => Other,
    }
}

/// Fonts that follow SMuFL code points. MuseScore 2's "MScore" and LilyPond's Emmentaler
/// use private layouts and are left to the image recognizer.
pub fn is_smufl_font(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "leland",
        "bravura",
        "musejazz",
        "petaluma",
        "sebastian",
        "finalemaestro",
        "finale maestro",
        "finalebroadway",
        "finale broadway",
        "gootville",
        "leipzig",
        "ekmelos",
        "smufl",
    ]
    .iter()
    .any(|f| n.contains(f))
}

/// Private-use characters of text fonts that stand for ordinary chord-symbol characters:
/// SMuFL's chord-symbol and accidental glyphs, and MuseScore's "MuseJazz Text" extras.
pub fn text_char(cp: u32) -> Option<char> {
    Some(match cp {
        0xE260 | 0xE10D => '♭',
        0xE262 | 0xE10C => '♯',
        0xE261 => '♮',
        0xE18A | 0xE873 => 'Δ',
        0xE870 => '°',
        0xE871 => 'ø',
        0xE872 => '+',
        0xE874 => '-',
        _ => return None,
    })
}
