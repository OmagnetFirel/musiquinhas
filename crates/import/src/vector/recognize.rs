//! Rebuilds the music from a page's drawing primitives. Pure (no PDFium): tests build
//! pages by hand.
//!
//! Steps: staves (five evenly spaced horizontal strokes, joined across the per-measure
//! pieces MuseScore draws) → systems (staves joined by a barline or a brace) → barlines →
//! chords (noteheads grouped by their stem) with durations from the head, flags, beams
//! and dots → measures → voices and onsets → pitches (clef, key, accidentals, ottava) →
//! ties, tuplets, chord symbols, lyrics, tempo, repeats and voltas.

use musiquinhas_core::chord::{self, Chord};

use super::smufl::{self, ClefSign, Head, Sym};
use super::{Glyph, Page, Shape, TextChar};
use crate::{ImportError, Result};

/// Ticks per quarter note: divisible by 2⁵, 3², 5 and 7 (64ths, dots, triplets, quintuplets,
/// septuplets all land on whole ticks).
pub const Q: i64 = 10080;

// ---- Public model ----------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub pages: usize,
    pub systems: usize,
    pub measures: usize,
    /// Measures where every voice adds up to the time signature (pickups included).
    pub closed: usize,
    pub notes: usize,
    pub ties: usize,
    pub tuplets: usize,
    pub chord_symbols: usize,
    pub lyrics: usize,
}

impl Report {
    /// Share of measures whose rhythm adds up (0..1): the importer's own confidence.
    pub fn quality(&self) -> f32 {
        if self.measures == 0 {
            0.0
        } else {
            self.closed as f32 / self.measures as f32
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clef {
    pub sign: ClefSign,
    /// Staff line of the clef's reference (1 = bottom).
    pub line: i32,
    pub octave: i32,
}

impl Clef {
    pub const TREBLE: Clef = Clef {
        sign: ClefSign::G,
        line: 2,
        octave: 0,
    };

    /// Diatonic index (C0 = 0, one per step) of the note at staff position `pos`
    /// (0 = bottom line, 1 = first space…).
    fn diatonic(self, pos: i32) -> i32 {
        let reference = match self.sign {
            ClefSign::G | ClefSign::Percussion => 4 * 7 + 4,
            ClefSign::F => 3 * 7 + 3,
            ClefSign::C => 4 * 7,
        };
        reference + 7 * self.octave + pos - (self.line - 1) * 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syllabic {
    Single,
    Begin,
    Middle,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lyric {
    pub verse: u32,
    pub text: String,
    pub syllabic: Syllabic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beam {
    Begin,
    Continue,
    End,
    ForwardHook,
    BackwardHook,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BarStyle {
    #[default]
    Regular,
    Double,
    Final,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// 0 = C … 6 = B.
    pub step: u8,
    pub octave: i32,
    pub alter: i32,
    /// Accidental printed next to the note, if any.
    pub accidental: Option<i32>,
    pub tie_start: bool,
    pub tie_stop: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub onset: i64,
    pub dur: i64,
    /// Empty for a rest.
    pub notes: Vec<Note>,
    /// Written value in quarters (before dots and tuplets), for `<type>`.
    pub value: f64,
    pub dots: u32,
    /// (actual, normal), e.g. (3, 2) for a triplet.
    pub tuplet: Option<(u32, u32)>,
    pub tuplet_start: bool,
    pub tuplet_stop: bool,
    pub measure_rest: bool,
    pub stem_up: Option<bool>,
    pub beams: Vec<Beam>,
    pub lyrics: Vec<Lyric>,
    /// Octaves the notes sound above (+) or below (−) what is written (8va lines).
    pub ottava: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    /// Staff index within the system (0 = top).
    pub staff: usize,
    pub events: Vec<Event>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Harmony {
    pub at: i64,
    pub staff: usize,
    pub symbol: String,
    pub chord: Chord,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measure {
    pub time: Option<(u32, u32)>,
    pub key: Option<i32>,
    pub tempo: Option<f64>,
    /// Nominal length from the time signature.
    pub length: i64,
    /// Pickup (shorter than the time signature).
    pub implicit: bool,
    pub new_system: bool,
    pub new_page: bool,
    pub repeat_start: bool,
    pub repeat_end: bool,
    pub bar: BarStyle,
    pub ending_start: Option<String>,
    /// Number and whether the bracket is closed ("stop") or open ("discontinue").
    pub ending_stop: Option<(String, bool)>,
    pub voices: Vec<Voice>,
    pub harmonies: Vec<Harmony>,
    /// Clef changes: staff, onset, clef (the first measure lists every staff's clef).
    pub clefs: Vec<(usize, i64, Clef)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub first_staff: usize,
    pub staves: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    pub title: Option<String>,
    pub composer: Option<String>,
    pub parts: Vec<Part>,
    pub measures: Vec<Measure>,
    pub report: Report,
}

// ---- Geometry --------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
struct Staff {
    x0: f32,
    x1: f32,
    top: f32,
    sp: f32,
}

impl Staff {
    fn bottom(&self) -> f32 {
        self.top + 4.0 * self.sp
    }
    /// Staff position: 0 = bottom line, 8 = top line, one per line or space.
    fn pos(&self, y: f32) -> i32 {
        ((self.bottom() - y) / (self.sp * 0.5)).round() as i32
    }
    fn vdist(&self, y: f32) -> f32 {
        if y < self.top {
            self.top - y
        } else if y > self.bottom() {
            y - self.bottom()
        } else {
            0.0
        }
    }
}

/// A vertical stroke or thin filled rectangle: stems and barlines.
#[derive(Debug, Clone, Copy)]
struct VLine {
    x: f32,
    top: f32,
    bot: f32,
    width: f32,
}

#[derive(Debug, Clone, Copy)]
struct BeamG {
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    thick: f32,
}

impl BeamG {
    fn y_at(&self, x: f32) -> f32 {
        if self.x1 - self.x0 < 0.01 {
            return self.y0;
        }
        self.y0 + (self.y1 - self.y0) * ((x - self.x0) / (self.x1 - self.x0)).clamp(0.0, 1.0)
    }
}

fn find_staves(page: &Page) -> Vec<Staff> {
    let mut h: Vec<(f32, f32, f32)> = Vec::new();
    for l in &page.lines {
        if (l.y0 - l.y1).abs() < 0.3 && (l.x0 - l.x1).abs() > 0.5 {
            h.push(((l.y0 + l.y1) / 2.0, l.x0.min(l.x1), l.x0.max(l.x1)));
        }
    }
    // Some programs draw staff lines as thin filled rectangles.
    for s in &page.shapes {
        if s.filled && !s.curved && s.points.len() <= 5 {
            let b = s.bounds();
            if b.3 - b.1 < 0.8 && b.2 - b.0 > 5.0 {
                h.push(((b.1 + b.3) / 2.0, b.0, b.2));
            }
        }
    }
    h.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));

    // Join the pieces of each line (MuseScore draws one per measure).
    let mut merged: Vec<(f32, f32, f32)> = Vec::new();
    let mut i = 0;
    while i < h.len() {
        let y = h[i].0;
        let mut j = i;
        while j < h.len() && (h[j].0 - y).abs() < 0.3 {
            j += 1;
        }
        let mut seg: Vec<(f32, f32)> = h[i..j].iter().map(|t| (t.1, t.2)).collect();
        seg.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut cur = seg[0];
        for s in &seg[1..] {
            if s.0 <= cur.1 + 1.5 {
                cur.1 = cur.1.max(s.1);
            } else {
                merged.push((y, cur.0, cur.1));
                cur = *s;
            }
        }
        merged.push((y, cur.0, cur.1));
        i = j;
    }
    merged.retain(|m| m.2 - m.1 >= 20.0);
    merged.sort_by(|a, b| a.0.total_cmp(&b.0));

    let same_x = |a: &(f32, f32, f32), b: &(f32, f32, f32)| {
        (a.1 - b.1).abs() < 3.0 && (a.2 - b.2).abs() < 3.0
    };
    let mut used = vec![false; merged.len()];
    let mut staves = Vec::new();
    for i in 0..merged.len() {
        if used[i] {
            continue;
        }
        let a = merged[i];
        let Some(j) = (i + 1..merged.len())
            .find(|&j| !used[j] && same_x(&a, &merged[j]) && merged[j].0 - a.0 > 1.5)
        else {
            continue;
        };
        let sp = merged[j].0 - a.0;
        if sp > 20.0 {
            continue;
        }
        let mut idx = vec![i, j];
        for k in 2..5 {
            let want = a.0 + sp * k as f32;
            match (j + 1..merged.len()).find(|&m| {
                !used[m] && same_x(&a, &merged[m]) && (merged[m].0 - want).abs() < 0.2 * sp
            }) {
                Some(m) => idx.push(m),
                None => break,
            }
        }
        if idx.len() == 5 {
            for &k in &idx {
                used[k] = true;
            }
            staves.push(Staff {
                x0: a.1,
                x1: a.2,
                top: a.0,
                sp: (merged[idx[4]].0 - a.0) / 4.0,
            });
        }
    }
    staves.sort_by(|a, b| a.top.total_cmp(&b.top));
    staves
}

fn axis_rect(s: &Shape) -> Option<(f32, f32, f32, f32)> {
    if !s.filled || s.curved || s.points.len() < 4 || s.points.len() > 5 {
        return None;
    }
    let b = s.bounds();
    let on_edge = s.points.iter().all(|&(x, y)| {
        ((x - b.0).abs() < 0.05 || (x - b.2).abs() < 0.05)
            && ((y - b.1).abs() < 0.05 || (y - b.3).abs() < 0.05)
    });
    on_edge.then_some(b)
}

fn verticals(page: &Page) -> Vec<VLine> {
    let mut v: Vec<VLine> = page
        .lines
        .iter()
        .filter(|l| (l.x0 - l.x1).abs() < 0.3 && (l.y0 - l.y1).abs() > 0.5)
        .map(|l| VLine {
            x: (l.x0 + l.x1) / 2.0,
            top: l.y0.min(l.y1),
            bot: l.y0.max(l.y1),
            width: l.width,
        })
        .collect();
    for s in &page.shapes {
        if let Some(b) = axis_rect(s) {
            if b.3 - b.1 > (b.2 - b.0) * 3.0 {
                v.push(VLine {
                    x: (b.0 + b.2) / 2.0,
                    top: b.1,
                    bot: b.3,
                    width: b.2 - b.0,
                });
            }
        }
    }
    v
}

fn beams(page: &Page) -> Vec<BeamG> {
    let mut out = Vec::new();
    for s in &page.shapes {
        if !s.filled || s.curved {
            continue;
        }
        let mut pts = s.points.clone();
        if pts.len() == 5 {
            let (a, b) = (pts[0], pts[4]);
            if (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05 {
                pts.pop();
            }
        }
        if pts.len() != 4 {
            continue;
        }
        let b = s.bounds();
        let left: Vec<f32> = pts
            .iter()
            .filter(|p| (p.0 - b.0).abs() < 0.3)
            .map(|p| p.1)
            .collect();
        let right: Vec<f32> = pts
            .iter()
            .filter(|p| (p.0 - b.2).abs() < 0.3)
            .map(|p| p.1)
            .collect();
        if left.len() != 2 || right.len() != 2 {
            continue;
        }
        let thick = (left[0] - left[1]).abs();
        if (thick - (right[0] - right[1]).abs()).abs() > 0.3 || b.2 - b.0 < thick * 1.5 {
            continue;
        }
        out.push(BeamG {
            x0: b.0,
            x1: b.2,
            y0: (left[0] + left[1]) / 2.0,
            y1: (right[0] + right[1]) / 2.0,
            thick,
        });
    }
    out
}

// ---- Page-level symbols ------------------------------------------------------------------

#[derive(Debug, Clone)]
struct HeadG {
    staff: usize,
    kind: Head,
    x: f32,
    y: f32,
    w: f32,
    pos: i32,
    grace: bool,
    acc: Option<i32>,
    tie: bool,
}

/// Nearest staff of a point (vertical distance in staff spaces), if close enough.
fn staff_of(staves: &[Staff], x: f32, y: f32, max_sp: f32) -> Option<usize> {
    staves
        .iter()
        .enumerate()
        .filter(|(_, s)| x >= s.x0 - 4.0 * s.sp && x <= s.x1 + 2.0 * s.sp)
        .map(|(i, s)| (i, s.vdist(y) / s.sp))
        .filter(|&(_, d)| d <= max_sp)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

fn is_grace(g: &Glyph, s: &Staff) -> bool {
    g.size < s.sp * 4.0 * 0.8
}

const SHARP_STEPS: [u8; 7] = [3, 0, 4, 1, 5, 2, 6]; // F C G D A E B
const FLAT_STEPS: [u8; 7] = [6, 2, 5, 1, 4, 0, 3]; // B E A D G C F

fn key_alter(fifths: i32, step: u8) -> i32 {
    if fifths > 0 {
        i32::from(SHARP_STEPS[..fifths.min(7) as usize].contains(&step))
    } else if fifths < 0 {
        -i32::from(FLAT_STEPS[..(-fifths).min(7) as usize].contains(&step))
    } else {
        0
    }
}

// ---- Systems ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
struct Bar {
    x0: f32,
    x1: f32,
    thin: usize,
    thick: usize,
    /// Thick line on the right (final / end repeat).
    thick_last: bool,
    dots_left: bool,
    dots_right: bool,
}

#[derive(Debug, Clone)]
struct Ev {
    staff: usize,
    x: f32,
    right: f32,
    rest: Option<i32>,
    heads: Vec<HeadG>,
    value: f64,
    dots: u32,
    stem_up: Option<bool>,
    beams: Vec<Beam>,
    top_pos: i32,
    lyrics: Vec<Lyric>,
    raw: i64,
    dur: i64,
    onset: i64,
    voice: usize,
    tuplet: Option<(u32, u32)>,
    tuplet_start: bool,
    tuplet_stop: bool,
    measure_rest: bool,
}

#[derive(Debug, Clone)]
struct Reg {
    x0: f32,
    x1: f32,
    left: Option<Bar>,
    right: Option<Bar>,
    events: Vec<Ev>,
    multirest: u32,
}

#[derive(Debug, Clone)]
struct Sys {
    page: usize,
    staves: Vec<Staff>,
    regions: Vec<Reg>,
    clefs: Vec<(usize, f32, Clef)>,
    keys: Vec<(f32, i32)>,
    times: Vec<(f32, (u32, u32))>,
    tempos: Vec<(f32, f64)>,
    harmonies: Vec<(usize, f32, String, Chord)>,
    endings: Vec<(f32, f32, Option<String>, bool)>,
    ottavas: Vec<(usize, f32, f32, i32)>,
    /// Staff groups joined by a brace (one instrument each).
    braces: Vec<(usize, usize)>,
}

fn group_systems(staves: &[Staff], verts: &[VLine], glyphs: &[Glyph]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for k in 0..staves.len() {
        if k > 0 {
            let (a, b) = (staves[k - 1], staves[k]);
            let bar = verts.iter().any(|v| {
                v.x >= a.x0 - 1.0
                    && v.x <= a.x1 + 1.0
                    && v.top <= a.top + 0.5 * a.sp
                    && v.bot >= b.bottom() - 0.5 * b.sp
            });
            let brace = glyphs.iter().any(|g| {
                smufl::classify(g.cp) == Sym::Brace
                    && g.x < a.x0
                    && a.x0 - g.x < 5.0 * a.sp
                    && (g.y - b.bottom()).abs() < 2.0 * b.sp
            });
            if (a.x0 - b.x0).abs() < 2.0 && (bar || brace) {
                if let Some(last) = groups.last_mut() {
                    last.push(k);
                    continue;
                }
            }
        }
        groups.push(vec![k]);
    }
    groups
}

/// A word of text: left x, right x, baseline y, text, font size.
type Word = (f32, f32, f32, String, f32);

/// Groups characters into words: same baseline, gaps under `gap` × size.
fn words(chars: &[&TextChar], gap: f32) -> Vec<Word> {
    let mut cs: Vec<&TextChar> = chars.to_vec();
    cs.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut out: Vec<Word> = Vec::new(); // x0, x1, y, text, size
    for c in cs {
        if let Some(w) = out.last_mut() {
            let size = w.4.max(c.size);
            if c.x - w.1 <= gap * size && (c.y - w.2).abs() < 0.8 * size {
                w.1 = w.1.max(c.x + c.width);
                w.3.push(c.ch);
                if c.size > w.4 {
                    w.4 = c.size;
                    w.2 = c.y;
                }
                continue;
            }
        }
        out.push((c.x, c.x + c.width, c.y, c.ch.to_string(), c.size));
    }
    out
}

/// Chord symbols in a band of text: clusters of characters, split at root letters so that
/// adjacent chords ("Am7B7") come apart, with raised extensions in parentheses when the
/// plain reading does not parse ("EΔ7" + "♯11" → "EΔ7(♯11)").
fn chord_symbols(chars: &[&TextChar]) -> Vec<(f32, String, Chord)> {
    let mut cs: Vec<&TextChar> = chars.to_vec();
    cs.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut clusters: Vec<Vec<&TextChar>> = Vec::new();
    for c in cs {
        match clusters.last_mut() {
            Some(cl) => {
                let base = cl.iter().map(|c| c.size).fold(c.size, f32::max);
                let right = cl.iter().map(|c| c.x + c.width).fold(f32::MIN, f32::max);
                let y = cl
                    .iter()
                    .find(|c| c.size >= base * 0.99)
                    .map_or(c.y, |c| c.y);
                if c.x - right < 0.5 * base && (c.y - y).abs() < base {
                    cl.push(c);
                } else {
                    clusters.push(vec![c]);
                }
            }
            None => clusters.push(vec![c]),
        }
    }
    let mut out = Vec::new();
    for cl in clusters {
        let base = cl.iter().map(|c| c.size).fold(0.0, f32::max);
        let toks: Vec<(f32, char, bool)> = cl
            .iter()
            .map(|c| (c.x, c.ch, c.size < base * 0.85))
            .collect();
        let starts: Vec<usize> = (0..toks.len())
            .filter(|&i| {
                ('A'..='G').contains(&toks[i].1) && !toks[i].2 && (i == 0 || toks[i - 1].1 != '/')
            })
            .collect();
        if starts.first() != Some(&0) {
            continue;
        }
        // Most pieces that all parse (few starts: brute force over the split points).
        let k = starts.len().min(12);
        let mut best: Option<Vec<(f32, String, Chord)>> = None;
        for mask in 0u32..(1 << (k - 1)) {
            let mut cuts = vec![0];
            for (b, &s) in starts.iter().enumerate().take(k).skip(1) {
                if mask & (1 << (b - 1)) != 0 {
                    cuts.push(s);
                }
            }
            cuts.push(toks.len());
            let mut pieces = Vec::new();
            for w in cuts.windows(2) {
                match parse_piece(&toks[w[0]..w[1]]) {
                    Some((sym, ch)) => pieces.push((toks[w[0]].0, sym, ch)),
                    None => {
                        pieces.clear();
                        break;
                    }
                }
            }
            if !pieces.is_empty() && best.as_ref().is_none_or(|b| pieces.len() > b.len()) {
                best = Some(pieces);
            }
        }
        match best {
            Some(b) => out.extend(b),
            None => {
                if std::env::var_os("MUSIQUINHAS_VECTOR_DEBUG").is_some() {
                    let t: String = toks.iter().map(|t| t.1).collect();
                    eprintln!("texto acima da pauta, não é cifra: {t:?}");
                }
            }
        }
    }
    out
}

fn parse_piece(toks: &[(f32, char, bool)]) -> Option<(String, Chord)> {
    let plain: String = toks.iter().map(|t| t.1).collect();
    if let Some(ch) = chord::parse(&plain) {
        return Some((plain, ch));
    }
    // Raised runs as parenthesized extensions.
    let mut s = String::new();
    let mut open = false;
    for t in toks {
        if t.2 && !open && t.1 != '(' {
            s.push('(');
            open = true;
        } else if !t.2 && open {
            s.push(')');
            open = false;
        }
        s.push(t.1);
    }
    if open {
        s.push(')');
    }
    let s = s.replace("((", "(").replace("))", ")");
    chord::parse(&s).map(|ch| (s, ch))
}

/// Text lines (grouped by baseline), each split into words.
fn text_lines(chars: &[&TextChar]) -> Vec<(f32, Vec<Word>)> {
    let mut cs: Vec<&TextChar> = chars.to_vec();
    cs.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut lines: Vec<(f32, Vec<&TextChar>)> = Vec::new();
    for c in cs {
        match lines.last_mut() {
            Some((y, l)) if (c.y - *y).abs() < 0.35 * c.size => l.push(c),
            _ => lines.push((c.y, vec![c])),
        }
    }
    lines
        .into_iter()
        .map(|(y, l)| (y, words(&l, 0.25)))
        .collect()
}

#[allow(clippy::too_many_lines)]
fn build_systems(pi: usize, page: &Page) -> Vec<Sys> {
    let staves = find_staves(page);
    if staves.is_empty() {
        return Vec::new();
    }
    let verts = verticals(page);
    let beam_list = beams(page);
    let groups = group_systems(&staves, &verts, &page.glyphs);
    let sys_of_staff: Vec<usize> = {
        let mut v = vec![0; staves.len()];
        for (g, members) in groups.iter().enumerate() {
            for &s in members {
                v[s] = g;
            }
        }
        v
    };

    // Classify glyphs once, with their staff.
    let syms: Vec<(Glyph, Sym, Option<usize>)> = page
        .glyphs
        .iter()
        .map(|g| (*g, smufl::classify(g.cp), staff_of(&staves, g.x, g.y, 12.0)))
        .collect();

    let mut heads: Vec<HeadG> = syms
        .iter()
        .filter_map(|(g, sym, st)| {
            let (Sym::Head(kind), Some(s)) = (sym, st) else {
                return None;
            };
            let staff = staves[*s];
            Some(HeadG {
                staff: *s,
                kind: *kind,
                x: g.x,
                y: g.y,
                w: kind.width() * g.size / 4.0,
                pos: staff.pos(g.y),
                grace: is_grace(g, &staff),
                acc: None,
                tie: false,
            })
        })
        .collect();

    // Barlines vs stems.
    let touches_head = |v: &VLine| {
        heads.iter().any(|h| {
            let sp = staves[h.staff].sp;
            ((h.x - v.x).abs() < 0.4 * sp || (h.x + h.w - v.x).abs() < 0.4 * sp)
                && ((h.y - v.top).abs() < 0.8 * sp || (h.y - v.bot).abs() < 0.8 * sp)
        })
    };
    let mut is_bar = vec![false; verts.len()];
    for (i, v) in verts.iter().enumerate() {
        for members in &groups {
            let ss: Vec<Staff> = members.iter().map(|&k| staves[k]).collect();
            let sp = ss[0].sp;
            if v.x < ss[0].x0 - 0.5 || v.x > ss[0].x1 + 0.5 {
                continue;
            }
            let top_ok = ss.iter().any(|s| (v.top - s.top).abs() < 0.35 * s.sp);
            let bot_ok = ss.iter().any(|s| (v.bot - s.bottom()).abs() < 0.35 * s.sp);
            if top_ok && bot_ok && v.bot - v.top > 3.0 * sp && !touches_head(v) {
                is_bar[i] = true;
            }
        }
    }
    let stems: Vec<VLine> = verts
        .iter()
        .zip(&is_bar)
        .filter(|(v, bar)| !**bar && v.bot - v.top > 1.0)
        .map(|(v, _)| *v)
        .collect();

    // Accidentals: key signatures first (a chain following the order of sharps or flats,
    // right after a clef or a barline), then the rest attach to the notehead on their right.
    let acc_idx: Vec<usize> = syms
        .iter()
        .enumerate()
        .filter(|(_, (g, sym, st))| {
            matches!(sym, Sym::Accidental(_)) && st.is_some_and(|s| !is_grace(g, &staves[s]))
        })
        .map(|(i, _)| i)
        .collect();
    let mut acc_used = vec![false; syms.len()];

    let mut systems: Vec<Sys> = Vec::new();
    for (gi, members) in groups.iter().enumerate() {
        let ss: Vec<Staff> = members.iter().map(|&k| staves[k]).collect();
        let local = |page_staff: usize| members.iter().position(|&m| m == page_staff);
        let sp0 = ss[0].sp;
        let (sx0, sx1) = (ss[0].x0, ss[0].x1);

        // Barline groups.
        let mut bxs: Vec<(f32, bool)> = verts
            .iter()
            .zip(&is_bar)
            .filter(|(v, bar)| {
                **bar
                    && v.x >= sx0 - 0.5
                    && v.x <= sx1 + 0.5
                    && members.iter().any(|&k| {
                        let s = staves[k];
                        v.top <= s.top + 0.35 * s.sp && v.bot >= s.bottom() - 0.35 * s.sp
                    })
            })
            .map(|(v, _)| (v.x, v.width > 0.3 * sp0))
            .collect();
        bxs.sort_by(|a, b| a.0.total_cmp(&b.0));
        bxs.dedup_by(|a, b| (a.0 - b.0).abs() < 0.3 && a.1 == b.1);
        let mut bars: Vec<Bar> = Vec::new();
        for (x, thick) in bxs {
            match bars.last_mut() {
                Some(b) if x - b.x1 < 1.5 * sp0 => {
                    b.x1 = x;
                    if thick {
                        b.thick += 1;
                    } else {
                        b.thin += 1;
                    }
                    b.thick_last = thick;
                }
                _ => bars.push(Bar {
                    x0: x,
                    x1: x,
                    thin: usize::from(!thick),
                    thick: usize::from(thick),
                    thick_last: thick,
                    ..Bar::default()
                }),
            }
        }
        for (g, sym, st) in &syms {
            if !matches!(sym, Sym::RepeatDot | Sym::RepeatDots)
                || !st.is_some_and(|s| sys_of_staff[s] == gi)
            {
                continue;
            }
            let cx = g.x + 0.2 * sp0;
            if let Some(b) = bars
                .iter_mut()
                .find(|b| cx > b.x0 - 2.0 * sp0 && cx < b.x1 + 2.0 * sp0)
            {
                if cx < b.x0 {
                    b.dots_left = true;
                } else {
                    b.dots_right = true;
                }
            }
        }
        bars.retain(|b| b.x1 > sx0 + sp0);

        // Chords: noteheads grouped by stem.
        let sys_heads: Vec<usize> = (0..heads.len())
            .filter(|&h| sys_of_staff[heads[h].staff] == gi)
            .collect();
        let mut by_stem: Vec<Vec<usize>> = vec![Vec::new(); stems.len()];
        let mut loose: Vec<usize> = Vec::new();
        for &hi in &sys_heads {
            let h = &heads[hi];
            let sp = staves[h.staff].sp;
            let best = stems
                .iter()
                .enumerate()
                .filter(|(_, s)| h.y >= s.top - 0.7 * sp && h.y <= s.bot + 0.7 * sp)
                .map(|(si, s)| (si, (s.x - h.x).abs().min((s.x - h.x - h.w).abs())))
                .filter(|&(_, dx)| dx < 0.4 * sp)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match best {
                Some((si, _)) => by_stem[si].push(hi),
                None => loose.push(hi),
            }
        }

        // Tie starts: a curve leaving a notehead towards a notehead of the same pitch
        // (or towards the end of the system).
        for s in page.shapes.iter().filter(|s| s.curved) {
            let b = s.bounds();
            if b.2 - b.0 < sp0 || b.3 - b.1 > 2.5 * sp0 || b.3 - b.1 > (b.2 - b.0) * 0.6 {
                continue;
            }
            let ly = s
                .points
                .iter()
                .min_by(|a, c| a.0.total_cmp(&c.0))
                .map_or(0.0, |p| p.1);
            let ry = s
                .points
                .iter()
                .max_by(|a, c| a.0.total_cmp(&c.0))
                .map_or(0.0, |p| p.1);
            let start = sys_heads
                .iter()
                .copied()
                .filter(|&h| {
                    let hd = &heads[h];
                    let sp = staves[hd.staff].sp;
                    !hd.grace
                        && (hd.y - ly).abs() < 1.1 * sp
                        && b.0 - hd.x > 0.0
                        && b.0 - hd.x < hd.w + 1.2 * sp
                })
                .min_by(|&a, &c| (heads[a].y - ly).abs().total_cmp(&(heads[c].y - ly).abs()));
            let Some(start) = start else { continue };
            let (st, pos, sx) = (heads[start].staff, heads[start].pos, heads[start].x);
            let sp = staves[st].sp;
            let end_ok = sys_heads.iter().any(|&h| {
                let hd = &heads[h];
                hd.staff == st
                    && hd.pos == pos
                    && hd.x > sx + sp
                    && b.2 > hd.x - 1.5 * sp
                    && b.2 < hd.x + hd.w * 0.8
                    && (hd.y - ry).abs() < 1.2 * sp
            });
            let dangling = b.2 > sx1 - 4.0 * sp
                && !sys_heads.iter().any(|&h| {
                    let hd = &heads[h];
                    hd.staff == st && hd.x > sx + sp && hd.x < b.2
                });
            if end_ok || dangling {
                heads[start].tie = true;
            }
        }

        // Key signatures.
        let mut keys: Vec<(f32, i32)> = Vec::new();
        let clef_list: Vec<(usize, f32, Clef, f32)> = syms
            .iter()
            .filter_map(|(g, sym, st)| match (sym, st) {
                (Sym::Clef(sign, oct), Some(s)) if sys_of_staff[*s] == gi => {
                    let staff = staves[*s];
                    let pos = staff.pos(g.y);
                    Some((
                        local(*s)?,
                        g.x,
                        Clef {
                            sign: *sign,
                            line: pos.div_euclid(2) + 1,
                            octave: *oct,
                        },
                        g.size / 4.0 * 2.7,
                    ))
                }
                _ => None,
            })
            .collect();
        for (li, &k) in members.iter().enumerate() {
            let staff = staves[k];
            let sp = staff.sp;
            let mut accs: Vec<usize> = acc_idx
                .iter()
                .copied()
                .filter(|&i| syms[i].2 == Some(k))
                .collect();
            accs.sort_by(|&a, &b| syms[a].0.x.total_cmp(&syms[b].0.x));
            // Clef in force at each x, for the steps.
            let clef_at = |x: f32| {
                clef_list
                    .iter()
                    .filter(|c| c.0 == li && c.1 < x)
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(Clef::TREBLE, |c| c.2)
            };
            let mut i = 0;
            while i < accs.len() {
                let (g0, sym0, _) = syms[accs[i]];
                let Sym::Accidental(alter0) = sym0 else {
                    i += 1;
                    continue;
                };
                let after_clef = clef_list
                    .iter()
                    .any(|c| c.0 == li && g0.x > c.1 && g0.x - c.1 < c.3 + 2.0 * sp);
                let after_bar = bars.iter().any(|b| g0.x > b.x1 && g0.x - b.x1 < 2.5 * sp);
                if !(after_clef || after_bar) || alter0 == 0 && i + 1 >= accs.len() {
                    i += 1;
                    continue;
                }
                // Chain: naturals (cancellation) then sharps or flats in order.
                let mut chain: Vec<usize> = vec![accs[i]];
                let mut j = i + 1;
                while j < accs.len()
                    && syms[accs[j]].0.x - syms[*chain.last().unwrap_or(&accs[i])].0.x < 1.6 * sp
                {
                    chain.push(accs[j]);
                    j += 1;
                }
                let clef = clef_at(g0.x);
                let mut sharps = 0;
                let mut flats = 0;
                let mut ok = true;
                for &c in &chain {
                    let (g, sym, _) = syms[c];
                    let step = clef.diatonic(staff.pos(g.y)).rem_euclid(7) as u8;
                    match sym {
                        Sym::Accidental(1) => {
                            ok &= flats == 0 && SHARP_STEPS.get(sharps) == Some(&step);
                            sharps += 1;
                        }
                        Sym::Accidental(-1) => {
                            ok &= sharps == 0 && FLAT_STEPS.get(flats) == Some(&step);
                            flats += 1;
                        }
                        Sym::Accidental(0) => {}
                        _ => ok = false,
                    }
                }
                // An accidental right before a notehead of the same pitch (glyph width plus
                // a small gap) belongs to that note: a chord's stack, not a key signature,
                // which keeps more room before the first note.
                let note_acc = chain.iter().any(|&c| {
                    let g = syms[c].0;
                    let pos = staff.pos(g.y);
                    sys_heads.iter().any(|&h| {
                        let hd = &heads[h];
                        let d = hd.x - g.x;
                        hd.staff == k && hd.pos == pos && d > 0.0 && d < 1.7 * sp
                    })
                });
                if ok && !note_acc && (sharps + flats > 0 || chain.len() > 1) {
                    for &c in &chain {
                        acc_used[c] = true;
                    }
                    if li == 0 {
                        keys.push((g0.x, sharps as i32 - flats as i32));
                    }
                    i = j;
                } else {
                    i += 1;
                }
            }
        }
        // Remaining accidentals attach to the notehead on their right.
        for &ai in &acc_idx {
            let (g, sym, st) = syms[ai];
            let (Sym::Accidental(alter), Some(k)) = (sym, st) else {
                continue;
            };
            if acc_used[ai] || sys_of_staff[k] != gi {
                continue;
            }
            let staff = staves[k];
            let pos = staff.pos(g.y);
            let target = sys_heads
                .iter()
                .copied()
                .filter(|&h| {
                    let hd = &heads[h];
                    hd.staff == k && hd.pos == pos && !hd.grace && {
                        let d = hd.x - g.x;
                        d > 0.0 && d < 5.0 * staff.sp
                    }
                })
                .min_by(|&a, &b| heads[a].x.total_cmp(&heads[b].x));
            if let Some(h) = target {
                heads[h].acc = Some(alter);
                acc_used[ai] = true;
            }
        }

        // Events.
        let mut events: Vec<Ev> = Vec::new();
        let new_ev = |staff: usize, x: f32, right: f32| Ev {
            staff,
            x,
            right,
            rest: None,
            heads: Vec::new(),
            value: 1.0,
            dots: 0,
            stem_up: None,
            beams: Vec::new(),
            top_pos: 0,
            lyrics: Vec::new(),
            raw: 0,
            dur: 0,
            onset: 0,
            voice: 0,
            tuplet: None,
            tuplet_start: false,
            tuplet_stop: false,
            measure_rest: false,
        };
        for (si, hs) in by_stem.iter().enumerate() {
            if hs.is_empty() || hs.iter().any(|&h| heads[h].grace) {
                continue;
            }
            let s = stems[si];
            let min_y = hs.iter().map(|&h| heads[h].y).fold(f32::MAX, f32::min);
            let max_y = hs.iter().map(|&h| heads[h].y).fold(f32::MIN, f32::max);
            let up = (min_y - s.top) > (s.bot - max_y);
            let end = if up { s.top } else { s.bot };
            // Ledger-line notes between the staves of a piano system belong to the staff
            // their stem points into, not to the nearest one.
            let k = staff_of(&staves, s.x, end, 12.0)
                .filter(|&k| sys_of_staff[k] == gi)
                .unwrap_or(heads[hs[0]].staff);
            let Some(li) = local(k) else { continue };
            let sp = staves[k].sp;
            for &h in hs {
                if heads[h].staff != k {
                    heads[h].staff = k;
                    heads[h].pos = staves[k].pos(heads[h].y);
                }
            }
            let kind = hs
                .iter()
                .map(|&h| heads[h].kind)
                .max_by_key(|k| match k {
                    Head::Black => 0,
                    Head::Half => 1,
                    Head::Whole => 2,
                    Head::DoubleWhole => 3,
                })
                .unwrap_or(Head::Black);
            let flags = syms
                .iter()
                .filter_map(|(g, sym, _)| match sym {
                    Sym::Flag(n)
                        if (g.x - s.x).abs() < 0.8 * sp && (g.y - end).abs() < 1.5 * sp =>
                    {
                        Some(*n)
                    }
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            // Beams stacked from the stem's end.
            let mut touching: Vec<(f32, &BeamG)> = beam_list
                .iter()
                .filter(|b| {
                    b.thick > 0.25 * sp
                        && b.thick < 0.9 * sp
                        && s.x >= b.x0 - 0.3
                        && s.x <= b.x1 + 0.3
                        && {
                            let y = b.y_at(s.x);
                            y >= s.top - 0.5 * sp && y <= s.bot + 0.5 * sp
                        }
                })
                .map(|b| ((b.y_at(s.x) - end).abs(), b))
                .collect();
            touching.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut levels: Vec<&BeamG> = Vec::new();
            let mut last = 0.0f32;
            for (d, b) in touching {
                let ok = if levels.is_empty() {
                    d < 0.8 * sp
                } else {
                    d - last > 0.3 * sp && d - last < 1.1 * sp
                };
                if ok {
                    levels.push(b);
                    last = d;
                }
            }
            let n = flags.max(levels.len() as u32);
            let mut e = new_ev(li, 0.0, 0.0);
            let w = hs.iter().map(|&h| heads[h].w).fold(0.0, f32::max);
            e.x = if up { s.x - w } else { s.x };
            e.right = hs
                .iter()
                .map(|&h| heads[h].x + heads[h].w)
                .fold(f32::MIN, f32::max);
            e.value = if kind == Head::Black {
                1.0 / f64::from(1u32 << n.min(8))
            } else {
                kind.quarters()
            };
            e.stem_up = Some(up);
            e.beams = levels
                .iter()
                .map(|b| {
                    let left = b.x0 < s.x - 0.4 * sp;
                    let right = b.x1 > s.x + 0.4 * sp;
                    match (left, right) {
                        (true, true) => Beam::Continue,
                        (false, true) => Beam::Begin,
                        (true, false) => Beam::End,
                        _ if b.x0 + b.x1 > 2.0 * s.x => Beam::ForwardHook,
                        _ => Beam::BackwardHook,
                    }
                })
                .collect();
            e.heads = hs.iter().map(|&h| heads[h].clone()).collect();
            events.push(e);
        }
        // Stemless heads (whole notes, breves): one chord per column.
        loose.sort_by(|&a, &b| heads[a].x.total_cmp(&heads[b].x));
        let mut used_loose = vec![false; loose.len()];
        for i in 0..loose.len() {
            if used_loose[i] || heads[loose[i]].grace {
                continue;
            }
            let h0 = heads[loose[i]].clone();
            let Some(li) = local(h0.staff) else { continue };
            let sp = staves[h0.staff].sp;
            let mut e = new_ev(li, h0.x, h0.x + h0.w);
            e.value = h0.kind.quarters();
            for j in i..loose.len() {
                let h = &heads[loose[j]];
                if !used_loose[j] && h.staff == h0.staff && (h.x - h0.x).abs() < 0.6 * sp {
                    used_loose[j] = true;
                    e.right = e.right.max(h.x + h.w);
                    e.heads.push(h.clone());
                }
            }
            events.push(e);
        }
        // Rests.
        for (g, sym, st) in &syms {
            let (Sym::Rest(r), Some(k)) = (sym, st) else {
                continue;
            };
            if sys_of_staff[*k] != gi || is_grace(g, &staves[*k]) {
                continue;
            }
            let Some(li) = local(*k) else { continue };
            let staff = staves[*k];
            let mut e = new_ev(li, g.x, g.x + 1.1 * staff.sp);
            e.rest = Some(*r);
            e.value = 4.0 / f64::powi(2.0, *r);
            e.top_pos = staff.pos(g.y);
            events.push(e);
        }
        for e in &mut events {
            if e.rest.is_none() {
                e.top_pos = e.heads.iter().map(|h| h.pos).max().unwrap_or(4);
            }
        }
        // Augmentation dots.
        let mut dots_of: Vec<Vec<f32>> = vec![Vec::new(); events.len()];
        for (g, sym, st) in &syms {
            let (Sym::Dot, Some(k)) = (sym, st) else {
                continue;
            };
            let Some(li) = local(*k) else { continue };
            let sp = staves[*k].sp;
            let best = events
                .iter()
                .enumerate()
                .filter(|(_, e)| e.staff == li)
                .filter_map(|(i, e)| {
                    let d = g.x - e.right;
                    let near_y = if e.rest.is_some() {
                        (staves[*k].pos(g.y) - e.top_pos).abs() <= 4
                    } else {
                        e.heads.iter().any(|h| (h.y - g.y).abs() < 0.9 * sp)
                    };
                    (d > -0.2 * sp && d < 2.2 * sp && near_y).then_some((i, d))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = best {
                dots_of[i].push(g.y);
            }
        }
        for (e, ys) in events.iter_mut().zip(&dots_of) {
            let mut best = 0;
            for y in ys {
                best = best.max(ys.iter().filter(|o| (*o - y).abs() < 0.5).count());
            }
            e.dots = best as u32;
            let v = e.value * (2.0 - 0.5f64.powi(e.dots as i32));
            e.raw = (v * Q as f64).round() as i64;
            e.dur = e.raw;
        }

        // Clefs, times, ottavas, multi-rests.
        let mut times: Vec<(f32, (u32, u32))> = Vec::new();
        let mut nums: Vec<(f32, f32, u32)> = Vec::new();
        let mut dens: Vec<(f32, f32, u32)> = Vec::new();
        let mut multi: Vec<(f32, f32, u32)> = Vec::new();
        let mut multirest_bars: Vec<f32> = Vec::new();
        let mut ottavas = Vec::new();
        for (g, sym, st) in &syms {
            let Some(k) = st.filter(|k| sys_of_staff[*k] == gi) else {
                continue;
            };
            let staff = staves[k];
            let pos = staff.pos(g.y);
            let push_digit = |list: &mut Vec<(f32, f32, u32)>, d: u32| match list
                .iter_mut()
                .find(|n| g.x >= n.0 - 0.2 * staff.sp && g.x - n.1 < 0.6 * staff.sp)
            {
                Some(n) => {
                    n.1 = g.x + g.size * 0.45;
                    n.2 = n.2 * 10 + d;
                }
                None => list.push((g.x, g.x + g.size * 0.45, d)),
            };
            match sym {
                Sym::TimeDigit(d) if local(k) == Some(0) => match pos {
                    5..=7 => push_digit(&mut nums, *d),
                    1..=3 => push_digit(&mut dens, *d),
                    p if p > 8 => push_digit(&mut multi, *d),
                    _ => {}
                },
                Sym::CommonTime if local(k) == Some(0) => times.push((g.x, (4, 4))),
                Sym::CutTime if local(k) == Some(0) => times.push((g.x, (2, 2))),
                Sym::MultiRest if local(k) == Some(0) => multirest_bars.push(g.x),
                Sym::Ottava(n) => {
                    let shift = match *n {
                        0 if pos > 4 => 1,
                        0 => -1,
                        n => n,
                    };
                    // Extent: the dashed line (or bracket) to the right of the mark.
                    let mut end = g.x + g.size;
                    loop {
                        let next = page
                            .lines
                            .iter()
                            .filter(|l| {
                                (l.y0 - l.y1).abs() < 0.3
                                    && (l.y0 - g.y).abs() < 2.0 * staff.sp
                                    && l.x0.min(l.x1) > end - 0.5
                                    && l.x0.min(l.x1) < end + 3.0 * staff.sp
                            })
                            .map(|l| l.x0.max(l.x1))
                            .fold(f32::MIN, f32::max);
                        if next > end {
                            end = next;
                        } else {
                            break;
                        }
                    }
                    for s in page.shapes.iter().filter(|s| s.stroked && !s.filled) {
                        let b = s.bounds();
                        if (b.1 - g.y).abs() < 2.0 * staff.sp && b.0 > g.x && b.0 < end + 3.0 {
                            end = end.max(b.2);
                        }
                    }
                    if let Some(li) = local(k) {
                        ottavas.push((li, g.x, end, shift));
                    }
                }
                _ => {}
            }
        }
        for n in &nums {
            if let Some(d) = dens.iter().find(|d| (d.0 - n.0).abs() < 2.0 * sp0) {
                if d.2 > 0 && n.2 > 0 {
                    times.push((n.0.min(d.0), (n.2, d.2)));
                }
            }
        }

        // Regions between barlines.
        let mut bounds: Vec<(f32, Option<Bar>)> = vec![(sx0, None)];
        bounds.extend(bars.iter().map(|b| ((b.x0 + b.x1) / 2.0, Some(*b))));
        if bounds.len() == 1 || bounds.last().is_some_and(|b| b.0 < sx1 - 3.0 * sp0) {
            // No closing barline: content runs to the end of the staff.
            let content_after = events
                .iter()
                .any(|e| e.x > bounds.last().map_or(sx0, |b| b.0));
            if content_after {
                bounds.push((sx1, None));
            }
        }
        let mut regions: Vec<Reg> = Vec::new();
        for w in bounds.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let x0 = a.1.map_or(a.0, |bar| bar.x1);
            let x1 = b.1.map_or(b.0, |bar| bar.x0);
            let evs: Vec<Ev> = events
                .iter()
                .filter(|e| e.x >= x0 && e.x < x1)
                .cloned()
                .collect();
            let count = multirest_bars
                .iter()
                .filter(|&&x| x >= x0 && x < x1)
                .count();
            let multirest = if count > 0 {
                multi
                    .iter()
                    .find(|n| n.0 >= x0 && n.0 < x1)
                    .map_or(1, |n| n.2.max(1))
            } else {
                0
            };
            if evs.is_empty() && multirest == 0 {
                continue;
            }
            regions.push(Reg {
                x0,
                x1,
                left: a.1,
                right: b.1,
                events: evs,
                multirest,
            });
        }

        let mut braces: Vec<(usize, usize)> = Vec::new();
        for (g, sym, _) in &syms {
            if *sym != Sym::Brace || g.x > sx0 {
                continue;
            }
            // The brace's origin sits at the bottom of the lowest staff it spans.
            if let Some(last) = members
                .iter()
                .position(|&k| (g.y - staves[k].bottom()).abs() < 2.0 * staves[k].sp)
            {
                let height = g.size; // SMuFL brace: 1 em tall
                let first = members
                    .iter()
                    .position(|&k| staves[k].top >= g.y - height - 2.0 * staves[k].sp)
                    .unwrap_or(last);
                if last > first {
                    braces.push((first, last));
                }
            }
        }

        systems.push(Sys {
            page: pi,
            staves: ss,
            regions,
            clefs: clef_list.iter().map(|c| (c.0, c.1, c.2)).collect(),
            keys,
            times,
            tempos: Vec::new(),
            harmonies: Vec::new(),
            endings: Vec::new(),
            ottavas,
            braces,
        });
    }

    attach_text(page, &staves, &groups, &mut systems);
    systems
}

/// Chord symbols, lyrics, tempo marks, voltas and tuplet numbers (text and brackets).
#[allow(clippy::too_many_lines)]
fn attach_text(page: &Page, staves: &[Staff], groups: &[Vec<usize>], systems: &mut [Sys]) {
    // Boxes around rehearsal marks; their letters are not chords.
    let boxes: Vec<(f32, f32, f32, f32)> = page
        .shapes
        .iter()
        .filter(|s| s.stroked && !s.curved && s.points.len() >= 4)
        .map(Shape::bounds)
        .filter(|b| b.2 - b.0 > 3.0 && b.3 - b.1 > 3.0)
        .collect();
    let in_box = |c: &TextChar| {
        boxes
            .iter()
            .any(|b| c.x >= b.0 && c.x <= b.2 && c.y >= b.1 && c.y <= b.3 + 1.0)
    };

    for (gi, members) in groups.iter().enumerate() {
        let sys = &mut systems[gi];
        let local_of = |k: usize| members.iter().position(|&m| m == k);

        for &k in members {
            let staff = staves[k];
            let sp = staff.sp;
            let Some(li) = local_of(k) else { continue };
            let below_limit = members
                .iter()
                .find(|&&m| staves[m].top > staff.top)
                .map_or(staff.bottom() + 9.0 * sp, |&m| staves[m].top - 1.0 * sp);

            let mine: Vec<&TextChar> = page
                .texts
                .iter()
                .filter(|c| staff_of(staves, c.x, c.y, 10.0) == Some(k))
                .collect();
            // Inner staves of an instrument (the piano's left hand) carry no chord symbols:
            // text above them is the upper staff's lyrics.
            let inner = sys.braces.iter().any(|b| li > b.0 && li <= b.1);
            let has_staff_below = members.iter().any(|&m| staves[m].top > staff.top);

            // Chord symbols above the staff.
            let above: Vec<&TextChar> = mine
                .iter()
                .copied()
                .filter(|c| {
                    !inner
                        && c.y < staff.top - 0.8 * sp
                        && c.y > staff.top - 7.0 * sp
                        && !c.italic
                        && !in_box(c)
                })
                .collect();
            for (x0, sym, ch) in chord_symbols(&above) {
                sys.harmonies.push((li, x0, sym, ch));
            }

            // Lyrics below the staff (everything between two staves of a system belongs to
            // the upper one).
            let below: Vec<&TextChar> = page
                .texts
                .iter()
                .filter(|c| {
                    (has_staff_below || staff_of(staves, c.x, c.y, 10.0) == Some(k))
                        && c.x >= staff.x0
                        && c.x <= staff.x1
                        && c.y > staff.bottom() + 1.2 * sp
                        && c.y < below_limit
                        && !c.italic
                        && c.size > 1.2 * sp
                        && c.size < 3.6 * sp
                })
                .collect();
            let hyphens: Vec<(f32, f32, f32)> = page
                .lines
                .iter()
                .filter(|l| {
                    (l.y0 - l.y1).abs() < 0.3
                        && (l.x1 - l.x0).abs() < 2.0 * sp
                        && l.y0 > staff.bottom()
                        && l.y0 < below_limit
                })
                .map(|l| (l.x0.min(l.x1), l.x0.max(l.x1), l.y0))
                .collect();
            for (verse, (_, line)) in text_lines(&below).into_iter().enumerate() {
                let syl: Vec<_> = line
                    .into_iter()
                    .filter(|w| !w.3.chars().all(|c| c.is_ascii_digit() || c == '.'))
                    .collect();
                let n = syl.len();
                let mut cont = vec![false; n];
                for i in 0..n {
                    let (a, b) = (&syl[i], syl.get(i + 1));
                    let explicit = a.3.ends_with('-');
                    let line_between = b.is_some_and(|b| {
                        hyphens.iter().any(|h| {
                            h.0 >= a.1 - 0.5 && h.1 <= b.0 + 0.5 && h.2 < a.2 && h.2 > a.2 - a.4
                        })
                    });
                    cont[i] = explicit || line_between;
                }
                for i in 0..n {
                    let w = &syl[i];
                    let begins = i > 0 && cont[i - 1];
                    let syllabic = match (begins, cont[i]) {
                        (false, false) => Syllabic::Single,
                        (false, true) => Syllabic::Begin,
                        (true, true) => Syllabic::Middle,
                        (true, false) => Syllabic::End,
                    };
                    let text = w.3.trim_end_matches('-').to_owned();
                    let cx = (w.0 + w.1) / 2.0;
                    // Nearest note (not rest) of this staff.
                    let mut best: Option<(usize, usize, f32)> = None;
                    for (ri, r) in sys.regions.iter().enumerate() {
                        for (ei, e) in r.events.iter().enumerate() {
                            if e.staff != li || e.rest.is_some() {
                                continue;
                            }
                            let head_c = e.x + e.heads.first().map_or(sp, |h| h.w / 2.0);
                            let d = (head_c - cx).abs();
                            if d < 5.0 * sp && best.is_none_or(|b| d < b.2) {
                                best = Some((ri, ei, d));
                            }
                        }
                    }
                    if let Some((ri, ei, _)) = best {
                        let ev = &mut sys.regions[ri].events[ei];
                        if !ev.lyrics.iter().any(|l| l.verse == verse as u32 + 1) {
                            ev.lyrics.push(Lyric {
                                verse: verse as u32 + 1,
                                text,
                                syllabic,
                            });
                        }
                    }
                }
            }

            // Tuplet numbers: SMuFL tuplet digits or italic text digits.
            let mut numbers: Vec<(f32, f32, u32)> = Vec::new(); // x center, y, value
            let tuplet_glyphs: Vec<&Glyph> = page
                .glyphs
                .iter()
                .filter(|g| {
                    matches!(smufl::classify(g.cp), Sym::TupletDigit(_))
                        && staff_of(staves, g.x, g.y, 8.0) == Some(k)
                })
                .collect();
            for g in tuplet_glyphs {
                if let Sym::TupletDigit(d) = smufl::classify(g.cp) {
                    numbers.push((g.x + g.size * 0.2, g.y, d));
                }
            }
            let italic_digits: Vec<&TextChar> = mine
                .iter()
                .copied()
                .filter(|c| {
                    c.italic && c.ch.is_ascii_digit() && c.size > 1.4 * sp && c.size < 3.4 * sp
                })
                .collect();
            for (x0, x1, y, text, _) in words(&italic_digits, 0.15) {
                if let Ok(v) = text.parse::<u32>() {
                    numbers.push(((x0 + x1) / 2.0, y, v));
                }
            }
            for (nx, ny, n) in numbers {
                if !(2..=15).contains(&n) {
                    continue;
                }
                let above = ny < staff.top + 2.0 * sp;
                apply_tuplet(&mut sys.regions, li, nx, above, n, sp);
            }
        }

        // Voltas: open/closed brackets above the top staff with "1." / "2." text.
        let top = staves[members[0]];
        let sp = top.sp;
        for s in page
            .shapes
            .iter()
            .filter(|s| s.stroked && !s.filled && !s.curved)
        {
            let b = s.bounds();
            if s.points.len() < 3
                || b.2 - b.0 < 3.0 * sp
                || b.3 - b.1 > 4.0 * sp
                || b.3 > top.top
                || b.3 < top.top - 8.0 * sp
            {
                continue;
            }
            let label: String = {
                let cs: Vec<&TextChar> = page
                    .texts
                    .iter()
                    .filter(|c| {
                        c.x >= b.0 - 0.5
                            && c.x <= b.0 + 5.0 * sp
                            && c.y >= b.1 - 0.5
                            && c.y <= b.3 + 2.5 * sp
                    })
                    .collect();
                let mut cs = cs;
                cs.sort_by(|a, b| a.x.total_cmp(&b.x));
                cs.iter().map(|c| c.ch).collect()
            };
            let digits: Vec<String> = label
                .split(|c: char| !c.is_ascii_digit())
                .filter(|d| !d.is_empty())
                .map(str::to_owned)
                .collect();
            let first = s.points.first().copied().unwrap_or_default();
            let last = s.points.last().copied().unwrap_or_default();
            // Closed when both ends hook down (the end point is not on the top line).
            let closed = (last.0 - b.2).abs() < 0.5 && (last.1 - first.1).abs() < 0.5;
            let number = (!digits.is_empty()).then(|| digits.join(", "));
            sys.endings.push((b.0, b.2, number, closed));
        }

        // Tempo: metronome note + "= N".
        for g in &page.glyphs {
            let Sym::MetNote(q) = smufl::classify(g.cp) else {
                continue;
            };
            let near = staff_of(staves, g.x, g.y, 14.0);
            if near.is_none_or(|k| !members.contains(&k)) || g.y > top.top {
                continue;
            }
            let dotted = page.glyphs.iter().any(|d| {
                matches!(d.cp, 0xE1E7 | 0xE1FC | 0xECB7)
                    && d.x > g.x
                    && d.x - g.x < g.size * 1.2
                    && (d.y - g.y).abs() < g.size * 0.5
            });
            let cs: Vec<&TextChar> = page
                .texts
                .iter()
                .filter(|c| {
                    c.x > g.x && c.x - g.x < g.size * 6.0 && (c.y - g.y).abs() < g.size * 0.6
                })
                .collect();
            // Only the word holding "=" (and the next one if the number is apart), so a
            // fingering or another mark nearby is not read as more digits.
            let ws = words(&cs, 0.35);
            let Some(i) = ws.iter().position(|w| w.3.contains('=')) else {
                continue;
            };
            let mut s = ws[i].3.clone();
            if s.ends_with('=') {
                if let Some(next) = ws.get(i + 1) {
                    s.push_str(&next.3);
                }
            }
            let Some(rest) = s.split_once('=').map(|p| p.1) else {
                continue;
            };
            let digits: String = rest
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = digits.parse::<f64>() {
                let factor = if dotted { 1.5 } else { 1.0 };
                sys.tempos.push((g.x, n * q * factor));
            }
        }
    }
}

/// Finds the run of events under a tuplet number and scales their durations.
fn apply_tuplet(regions: &mut [Reg], staff: usize, nx: f32, above: bool, n: u32, sp: f32) {
    let Some(ri) = regions.iter().position(|r| nx >= r.x0 && nx < r.x1) else {
        return;
    };
    let reg = &mut regions[ri];
    // One event per column, from the voice on the number's side.
    let mut idx: Vec<usize> = (0..reg.events.len())
        .filter(|&i| reg.events[i].staff == staff && reg.events[i].tuplet.is_none())
        .collect();
    idx.sort_by(|&a, &b| reg.events[a].x.total_cmp(&reg.events[b].x));
    let mut cols: Vec<usize> = Vec::new();
    for i in idx {
        match cols.last_mut() {
            Some(last) if (reg.events[*last].x - reg.events[i].x).abs() < 0.5 * sp => {
                let (a, b) = (&reg.events[*last], &reg.events[i]);
                let better = if above {
                    b.top_pos > a.top_pos
                } else {
                    b.top_pos < a.top_pos
                };
                if better {
                    *last = i;
                }
            }
            _ => cols.push(i),
        }
    }
    let mut best: Option<(usize, usize, f32)> = None;
    for i in 0..cols.len() {
        let mut total = 0i64;
        let mut unit = i64::MAX;
        for j in i..cols.len().min(i + 2 * n as usize) {
            let e = &reg.events[cols[j]];
            total += e.raw;
            unit = unit.min(e.raw);
            if unit <= 0 || total % unit != 0 {
                continue;
            }
            if total / unit == i64::from(n) {
                let (first, last) = (&reg.events[cols[i]], &reg.events[cols[j]]);
                let center = (first.x + last.right) / 2.0;
                let d = (center - nx).abs();
                if nx > first.x - sp && nx < last.right + sp && best.is_none_or(|b| d < b.2) {
                    best = Some((i, j, d));
                }
            }
        }
    }
    let Some((i, j, _)) = best else { return };
    let normal = match n {
        2 => 3,
        3 => 2,
        4 => 3,
        5..=7 => 4,
        _ => 8,
    };
    for (k, &c) in cols[i..=j].iter().enumerate() {
        let e = &mut reg.events[c];
        e.tuplet = Some((n, normal));
        e.tuplet_start = k == 0;
        e.tuplet_stop = c == cols[j];
        e.raw = e.raw * i64::from(normal) / i64::from(n);
        e.dur = e.raw;
    }
}

// ---- Rhythm ---------------------------------------------------------------------------

/// Splits one staff's events of a measure into voices and sets onsets. Returns the voices
/// (event indices in time order) and whether every voice fills `length`.
fn voices(events: &mut [Ev], idx: &[usize], length: i64, sp: f32) -> (Vec<Vec<usize>>, bool) {
    let mut order: Vec<usize> = idx.to_vec();
    order.sort_by(|&a, &b| events[a].x.total_cmp(&events[b].x));
    let shared = order
        .windows(2)
        .any(|w| (events[w[0]].x - events[w[1]].x).abs() < 0.5 * sp);

    let fill = |events: &mut [Ev], voices: &[Vec<usize>]| -> i64 {
        let mut err = 0;
        for v in voices {
            if v.len() == 1 && events[v[0]].rest == Some(0) {
                events[v[0]].dur = length;
                events[v[0]].measure_rest = true;
            }
            let mut t = 0;
            for &i in v {
                events[i].onset = t;
                t += events[i].dur;
            }
            err += (t - length).abs();
        }
        err
    };

    // a) One voice.
    let single = vec![order.clone()];
    if !shared {
        let err = fill(events, &single);
        if err == 0 {
            return (single, true);
        }
    }

    // b) Two voices by stem direction / height within shared columns.
    let mut v1 = Vec::new();
    let mut v2 = Vec::new();
    let mut i = 0;
    while i < order.len() {
        let mut j = i + 1;
        while j < order.len() && (events[order[j]].x - events[order[i]].x).abs() < 0.5 * sp {
            j += 1;
        }
        let mut col: Vec<usize> = order[i..j].to_vec();
        if col.len() >= 2 {
            col.sort_by_key(|&e| std::cmp::Reverse(events[e].top_pos));
            v1.push(col[0]);
            v2.extend(&col[1..]);
        } else {
            let e = &events[col[0]];
            let lower = match (e.stem_up, e.rest) {
                (Some(up), _) => !up,
                (None, Some(_)) => e.top_pos < 4,
                _ => false,
            };
            if lower {
                v2.push(col[0]);
            } else {
                v1.push(col[0]);
            }
        }
        i = j;
    }
    let two: Vec<Vec<usize>> = [v1, v2].into_iter().filter(|v| !v.is_empty()).collect();
    let err_two = fill(events, &two);
    if err_two == 0 {
        return (two, true);
    }

    // c) Columns: each new column starts when the earliest sounding event ends.
    let mut cols: Vec<Vec<usize>> = Vec::new();
    for &e in &order {
        match cols.last_mut() {
            Some(c) if (events[c[0]].x - events[e].x).abs() < 0.5 * sp => c.push(e),
            _ => cols.push(vec![e]),
        }
    }
    let mut t_col = vec![0i64; cols.len()];
    for c in 1..cols.len() {
        let prev = t_col[c - 1];
        let next = (0..c)
            .flat_map(|p| cols[p].iter().map(move |&e| (p, e)))
            .map(|(p, e)| t_col[p] + events[e].dur)
            .filter(|&end| end > prev)
            .min();
        t_col[c] = next.unwrap_or(prev + events[cols[c - 1][0]].dur);
    }
    let mut chains: Vec<(i64, Vec<usize>)> = Vec::new();
    for (c, members) in cols.iter().enumerate() {
        let mut members = members.clone();
        members.sort_by_key(|&e| std::cmp::Reverse(events[e].top_pos));
        for e in members {
            events[e].onset = t_col[c];
            let slot = chains.iter_mut().find(|ch| ch.0 == t_col[c]);
            match slot {
                Some(ch) => {
                    ch.0 += events[e].dur;
                    ch.1.push(e);
                }
                None => chains.push((t_col[c] + events[e].dur, vec![e])),
            }
        }
    }
    let err_cols: i64 = chains.iter().map(|c| (c.0 - length).abs()).sum();
    let col_voices: Vec<Vec<usize>> = chains.into_iter().map(|c| c.1).collect();
    let starts_at_zero = col_voices
        .iter()
        .all(|v| v.first().is_some_and(|&e| events[e].onset == 0));
    if err_cols == 0 && starts_at_zero {
        return (col_voices, true);
    }

    // Nothing adds up: keep the reading with the smallest error (the review flags it).
    let err_single = if shared {
        i64::MAX
    } else {
        fill(events, &single)
    };
    if err_single <= err_two {
        fill(events, &single);
        (single, false)
    } else {
        fill(events, &two);
        (two, false)
    }
}

/// Region of a system containing `x` (`None` past the last barline: courtesy signatures).
fn region_at(spans: &[(f32, f32)], x: f32) -> Option<usize> {
    let first = spans.first()?;
    if x < first.0 {
        return Some(0);
    }
    spans.iter().position(|r| x < r.1)
}

fn measure_rest(length: i64) -> Event {
    Event {
        onset: 0,
        dur: length,
        notes: Vec::new(),
        value: 4.0,
        dots: 0,
        tuplet: None,
        tuplet_start: false,
        tuplet_stop: false,
        measure_rest: true,
        stem_up: None,
        beams: Vec::new(),
        lyrics: Vec::new(),
        ottava: 0,
    }
}

fn to_event(e: &Ev, ottava: i32) -> Event {
    Event {
        onset: e.onset,
        dur: e.dur,
        notes: e
            .heads
            .iter()
            .map(|h| Note {
                step: 0,
                // Staff position for now; the clef turns it into step/octave.
                octave: h.pos,
                alter: 0,
                accidental: h.acc,
                tie_start: h.tie,
                tie_stop: false,
            })
            .collect(),
        value: e.value,
        dots: e.dots,
        tuplet: e.tuplet,
        tuplet_start: e.tuplet_start,
        tuplet_stop: e.tuplet_stop,
        measure_rest: e.measure_rest,
        stem_up: e.stem_up,
        beams: e.beams.clone(),
        lyrics: e.lyrics.clone(),
        ottava,
    }
}

// ---- Assembly ---------------------------------------------------------------------------

/// Recognizes the score of the given pages (in order).
#[allow(clippy::too_many_lines)]
pub fn recognize(pages: &[Page]) -> Result<Score> {
    let heads = pages
        .iter()
        .flat_map(|p| &p.glyphs)
        .filter(|g| matches!(smufl::classify(g.cp), Sym::Head(_) | Sym::Rest(_)))
        .count();
    if heads == 0 {
        return Err(ImportError::Pdf(
            "nenhuma nota em fonte musical SMuFL".into(),
        ));
    }
    let mut systems: Vec<Sys> = Vec::new();
    for (pi, page) in pages.iter().enumerate() {
        systems.extend(build_systems(pi, page));
    }
    systems.retain(|s| !s.regions.is_empty());
    let Some(first) = systems.first() else {
        return Err(ImportError::Pdf("nenhuma pauta encontrada".into()));
    };
    let nstaves = first.staves.len();
    if systems.iter().any(|s| s.staves.len() != nstaves) {
        return Err(ImportError::Pdf(
            "número de pautas muda entre os sistemas".into(),
        ));
    }

    // Parts: braced staves form one instrument.
    let mut parts: Vec<Part> = Vec::new();
    let mut k = 0;
    while k < nstaves {
        let span = first
            .braces
            .iter()
            .find(|b| b.0 == k)
            .map_or(1, |b| b.1 - b.0 + 1);
        parts.push(Part {
            name: String::new(),
            first_staff: k,
            staves: span,
        });
        k += span;
    }
    let only = parts.len() == 1;
    for (i, p) in parts.iter_mut().enumerate() {
        p.name = if p.staves == 2 {
            "Piano".into()
        } else if only {
            "Melodia".into()
        } else {
            format!("Pauta {}", i + 1)
        };
    }

    let mut report = Report {
        pages: pages.len(),
        systems: systems.len(),
        ..Report::default()
    };
    let mut measures: Vec<Measure> = Vec::new();
    let mut time = (4u32, 4u32);
    let mut key = 0i32;
    let mut last_page = usize::MAX;
    let nsys = systems.len();

    for (si, sys) in systems.iter_mut().enumerate() {
        let sp = sys.staves[0].sp;
        let spans: Vec<(f32, f32)> = sys.regions.iter().map(|r| (r.x0, r.x1)).collect();
        // Volta in progress within this system: (number, end x, closed).
        let mut ending: Option<(String, f32, bool)> = None;
        let nregions = sys.regions.len();
        for ri in 0..nregions {
            let reg = &mut sys.regions[ri];
            let mut m = Measure {
                new_system: ri == 0 && si > 0,
                new_page: ri == 0 && si > 0 && sys.page != last_page,
                ..Measure::default()
            };
            // Signatures that start this measure: in the header (first measure) or after
            // the barline, before any note.
            let first_x = reg.events.iter().map(|e| e.x).fold(f32::MAX, f32::min);
            let starts_here =
                |x: f32| (ri == 0 && x < first_x) || (x >= reg.x0 - 0.5 && x < first_x);
            if let Some(&(_, t)) = sys.times.iter().find(|(x, _)| starts_here(*x)) {
                if t != time {
                    m.time = Some(t);
                }
                time = t;
            }
            if let Some(&(_, kf)) = sys.keys.iter().find(|(x, _)| starts_here(*x)) {
                if kf != key {
                    m.key = Some(kf);
                }
                key = kf;
            }
            if measures.is_empty() {
                m.time = Some(time);
                m.key = Some(key);
            }
            m.tempo = sys
                .tempos
                .iter()
                .find(|(x, _)| region_at(&spans, *x) == Some(ri))
                .map(|t| t.1);
            m.length = i64::from(time.0) * 4 * Q / i64::from(time.1);
            m.repeat_start = reg.left.is_some_and(|b| b.dots_right);
            m.repeat_end = reg.right.is_some_and(|b| b.dots_left);
            m.bar = match reg.right {
                Some(b) if b.thick > 0 && b.thick_last => BarStyle::Final,
                Some(b) if b.thin >= 2 => BarStyle::Double,
                _ => BarStyle::Regular,
            };

            // Voices per staff.
            let mut closed = true;
            for staff in 0..nstaves {
                let idx: Vec<usize> = (0..reg.events.len())
                    .filter(|&i| reg.events[i].staff == staff)
                    .collect();
                if idx.is_empty() {
                    continue;
                }
                let (vs, ok) = voices(&mut reg.events, &idx, m.length, sp);
                closed &= ok;
                for (vi, v) in vs.iter().enumerate() {
                    for &e in v {
                        reg.events[e].voice = vi;
                    }
                }
            }
            if reg.multirest > 0 {
                closed = true;
            } else if !closed && (measures.is_empty() || (si + 1 == nsys && ri + 1 == nregions)) {
                // Pickup / closing measure: shorter, but every staff agrees on its length.
                let ends: Vec<i64> = (0..nstaves)
                    .filter_map(|s| {
                        reg.events
                            .iter()
                            .filter(|e| e.staff == s)
                            .map(|e| e.onset + e.dur)
                            .max()
                    })
                    .collect();
                if ends.windows(2).all(|w| w[0] == w[1])
                    && ends.first().is_some_and(|&e| e < m.length)
                {
                    m.implicit = measures.is_empty();
                    closed = true;
                }
            }
            let count = reg.multirest.max(1) as usize;
            report.measures += count;
            if closed {
                report.closed += count;
            }

            // Clefs: before the first note of their staff → at 0; between notes → at the
            // next note; after the last note → from the next measure.
            for &(staff, cx, clef) in &sys.clefs {
                let here = region_at(&spans, cx) == Some(ri);
                if !here {
                    continue;
                }
                let at = reg
                    .events
                    .iter()
                    .filter(|e| e.staff == staff && e.x > cx)
                    .map(|e| e.onset)
                    .min()
                    .unwrap_or(m.length);
                m.clefs.push((staff, at, clef));
            }

            // Voltas.
            for (bx0, bx1, number, closed_b) in &sys.endings {
                if region_at(&spans, *bx0 + sp) != Some(ri) {
                    continue;
                }
                let Some(num) = number.clone() else { continue };
                m.ending_start = Some(num.clone());
                ending = Some((num, *bx1, *closed_b));
            }
            if let Some((num, end_x, closed_b)) = ending.clone() {
                let last = ri + 1 == nregions;
                if region_at(&spans, end_x - sp) == Some(ri) || last {
                    m.ending_stop = Some((num, closed_b));
                    ending = None;
                }
            }

            // Events with pitches still as staff positions (resolved below).
            let length = m.length;
            let mut out: Vec<Voice> = Vec::new();
            for staff in 0..nstaves {
                let mut nv = 0;
                for e in reg.events.iter().filter(|e| e.staff == staff) {
                    nv = nv.max(e.voice + 1);
                }
                for v in 0..nv {
                    let mut evs: Vec<&Ev> = reg
                        .events
                        .iter()
                        .filter(|e| e.staff == staff && e.voice == v)
                        .collect();
                    evs.sort_by_key(|e| e.onset);
                    let events = evs
                        .iter()
                        .map(|e| {
                            let ottava = sys
                                .ottavas
                                .iter()
                                .find(|o| o.0 == staff && e.x >= o.1 - 0.5 && e.x <= o.2)
                                .map_or(0, |o| o.3);
                            to_event(e, ottava)
                        })
                        .collect();
                    out.push(Voice { staff, events });
                }
                if nv == 0 {
                    // Nothing written on this staff: a full-measure rest keeps it aligned.
                    out.push(Voice {
                        staff,
                        events: vec![measure_rest(length)],
                    });
                }
            }
            if reg.multirest > 0 {
                out = (0..nstaves)
                    .map(|staff| Voice {
                        staff,
                        events: vec![measure_rest(length)],
                    })
                    .collect();
            }
            m.voices = out;

            // Chord symbols at the onset of the nearest event of their staff.
            for (staff, hx, symbol, ch) in &sys.harmonies {
                if region_at(&spans, *hx) != Some(ri) {
                    continue;
                }
                let at = reg
                    .events
                    .iter()
                    .filter(|e| e.staff == *staff)
                    .min_by(|a, b| (a.x - hx).abs().total_cmp(&(b.x - hx).abs()))
                    .map_or(0, |e| e.onset);
                m.harmonies.push(Harmony {
                    at,
                    staff: *staff,
                    symbol: symbol.clone(),
                    chord: ch.clone(),
                });
            }
            m.harmonies.sort_by_key(|h| h.at);

            measures.push(m);
            // Multi-measure rests become that many empty measures.
            for _ in 1..count {
                let mut extra = measures[measures.len() - 1].clone();
                extra.time = None;
                extra.key = None;
                extra.tempo = None;
                extra.new_system = false;
                extra.new_page = false;
                extra.clefs.clear();
                extra.harmonies.clear();
                extra.ending_start = None;
                measures.push(extra);
            }
        }
        last_page = sys.page;
    }

    // Pitches: clef → step/octave. Clef changes at the end of a measure move to the next.
    let mut current: Vec<Clef> = vec![Clef::TREBLE; nstaves];
    let mut in_force: Vec<Option<Clef>> = vec![None; nstaves];
    let mut carry: Vec<(usize, i64, Clef)> = Vec::new();
    for m in &mut measures {
        let mut changes: Vec<(usize, i64, Clef)> = std::mem::take(&mut carry);
        for &c in &m.clefs {
            if c.1 >= m.length && m.voices.iter().any(|v| !v.events.is_empty()) {
                carry.push((c.0, 0, c.2));
            } else {
                changes.push(c);
            }
        }
        changes.sort_by_key(|c| c.1);
        for v in &mut m.voices {
            for e in &mut v.events {
                let clef = changes
                    .iter()
                    .rfind(|c| c.0 == v.staff && c.1 <= e.onset)
                    .map_or(current[v.staff], |c| c.2);
                for n in &mut e.notes {
                    // `octave` holds the staff position until here.
                    let d = clef.diatonic(n.octave) + 7 * e.ottava;
                    n.step = d.rem_euclid(7) as u8;
                    n.octave = d.div_euclid(7);
                }
            }
        }
        let mut kept = Vec::new();
        for c in changes {
            current[c.0] = c.2;
            if in_force[c.0] != Some(c.2) {
                in_force[c.0] = Some(c.2);
                kept.push(c);
            }
        }
        m.clefs = kept;
    }
    if let Some(m) = measures.first_mut() {
        for (s, c) in in_force.iter().enumerate() {
            if c.is_none() {
                m.clefs.push((s, 0, Clef::TREBLE));
            }
        }
    }

    link_ties(&mut measures, nstaves, &mut report);

    // Accidentals.
    let mut key = 0;
    for m in &mut measures {
        if let Some(k) = m.key {
            key = k;
        }
        for staff in 0..nstaves {
            let mut evs: Vec<(i64, usize, usize)> = Vec::new();
            for (vi, v) in m.voices.iter().enumerate() {
                if v.staff != staff {
                    continue;
                }
                for (ei, e) in v.events.iter().enumerate() {
                    evs.push((e.onset, vi, ei));
                }
            }
            evs.sort();
            let mut memory: Vec<((u8, i32), i32)> = Vec::new();
            for (_, vi, ei) in evs {
                for n in &mut m.voices[vi].events[ei].notes {
                    let k = (n.step, n.octave);
                    n.alter = if let Some(a) = n.accidental {
                        memory.retain(|m| m.0 != k);
                        memory.push((k, a));
                        a
                    } else if n.tie_stop {
                        n.alter // inherited from the tied note
                    } else if let Some(&(_, a)) = memory.iter().find(|m| m.0 == k) {
                        a
                    } else {
                        key_alter(key, n.step)
                    };
                }
            }
        }
        report.notes += m
            .voices
            .iter()
            .flat_map(|v| &v.events)
            .map(|e| e.notes.len())
            .sum::<usize>();
        report.chord_symbols += m.harmonies.len();
        report.lyrics += m
            .voices
            .iter()
            .flat_map(|v| &v.events)
            .map(|e| e.lyrics.len())
            .sum::<usize>();
        report.tuplets += m
            .voices
            .iter()
            .flat_map(|v| &v.events)
            .filter(|e| e.tuplet_start)
            .count();
    }
    // Tied notes keep the alteration of their first note (across barlines too).
    propagate_tie_alters(&mut measures);

    let (title, composer) = pages.first().map_or((None, None), title_and_composer);
    Ok(Score {
        title,
        composer,
        parts,
        measures,
        report,
    })
}

/// Marks `tie_stop` on the note a tie leads to: same staff and pitch, starting exactly
/// where the tied note ends (same voice first, then any voice).
fn link_ties(measures: &mut [Measure], nstaves: usize, report: &mut Report) {
    // Flatten: (measure, voice, event) with absolute onsets.
    let mut starts = vec![0i64; measures.len() + 1];
    for (i, m) in measures.iter().enumerate() {
        starts[i + 1] = starts[i] + m.length;
    }
    for staff in 0..nstaves {
        let mut list: Vec<(i64, usize, usize, usize)> = Vec::new();
        for (mi, m) in measures.iter().enumerate() {
            for (vi, v) in m.voices.iter().enumerate() {
                if v.staff != staff {
                    continue;
                }
                for (ei, e) in v.events.iter().enumerate() {
                    list.push((starts[mi] + e.onset, mi, vi, ei));
                }
            }
        }
        list.sort();
        for a in 0..list.len() {
            let (t, mi, vi, ei) = list[a];
            let e = &measures[mi].voices[vi].events[ei];
            let end = t + e.dur;
            let tied: Vec<(u8, i32)> = e
                .notes
                .iter()
                .filter(|n| n.tie_start)
                .map(|n| (n.step, n.octave))
                .collect();
            if tied.is_empty() {
                continue;
            }
            // Voice indices only mean something within a measure.
            let same_voice = |b: &(i64, usize, usize, usize)| b.1 != mi || b.2 == vi;
            let mut linked = vec![false; tied.len()];
            for pass in 0..2 {
                for b in list.iter().filter(|b| b.0 == end) {
                    if pass == 0 && !same_voice(b) {
                        continue;
                    }
                    let (_, m2, v2, e2) = *b;
                    for (ti, p) in tied.iter().enumerate() {
                        if linked[ti] {
                            continue;
                        }
                        if let Some(n) = measures[m2].voices[v2].events[e2]
                            .notes
                            .iter_mut()
                            .find(|n| (n.step, n.octave) == *p && !n.tie_stop)
                        {
                            n.tie_stop = true;
                            linked[ti] = true;
                            report.ties += 1;
                        }
                    }
                }
            }
            for (ti, p) in tied.iter().enumerate() {
                if !linked[ti] {
                    if let Some(n) = measures[mi].voices[vi].events[ei]
                        .notes
                        .iter_mut()
                        .find(|n| (n.step, n.octave) == *p)
                    {
                        n.tie_start = false;
                    }
                }
            }
        }
    }
}

fn propagate_tie_alters(measures: &mut [Measure]) {
    let mut starts = vec![0i64; measures.len() + 1];
    for (i, m) in measures.iter().enumerate() {
        starts[i + 1] = starts[i] + m.length;
    }
    let mut pending: Vec<(usize, i64, u8, i32, i32)> = Vec::new(); // staff, end, step, oct, alter
    for (mi, m) in measures.iter_mut().enumerate() {
        let mut evs: Vec<(i64, usize, usize)> = Vec::new();
        for (vi, v) in m.voices.iter().enumerate() {
            for (ei, e) in v.events.iter().enumerate() {
                evs.push((e.onset, vi, ei));
            }
        }
        evs.sort();
        for (_, vi, ei) in evs {
            let staff = m.voices[vi].staff;
            let e = &mut m.voices[vi].events[ei];
            let t = starts[mi] + e.onset;
            for n in &mut e.notes {
                if n.tie_stop && n.accidental.is_none() {
                    if let Some(p) = pending
                        .iter()
                        .find(|p| p.0 == staff && p.1 == t && p.2 == n.step && p.3 == n.octave)
                    {
                        n.alter = p.4;
                    }
                }
            }
            for n in &e.notes {
                if n.tie_start {
                    pending.push((staff, t + e.dur, n.step, n.octave, n.alter));
                }
            }
        }
        pending.retain(|p| p.1 >= starts[mi + 1]);
    }
}

/// Title (largest text above the music) and composer (right-aligned line near it).
fn title_and_composer(page: &Page) -> (Option<String>, Option<String>) {
    let staves = find_staves(page);
    let Some(first) = staves.first() else {
        return (None, None);
    };
    let head: Vec<&TextChar> = page
        .texts
        .iter()
        .filter(|c| c.y < first.top - 6.0 * first.sp)
        .collect();
    let lines = text_lines(&head);
    let join = |ws: &[Word]| {
        ws.iter()
            .map(|w| w.3.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let title = lines
        .iter()
        .max_by(|a, b| {
            let sa = a.1.iter().map(|w| w.4).fold(0.0, f32::max);
            let sb = b.1.iter().map(|w| w.4).fold(0.0, f32::max);
            sa.total_cmp(&sb)
        })
        .map(|l| join(&l.1));
    let composer = lines
        .iter()
        .filter(|l| {
            l.1.last().is_some_and(|w| w.1 > page.width * 0.7)
                && l.1.first().is_some_and(|w| w.0 > page.width * 0.4)
        })
        .map(|l| join(&l.1))
        .find(|t| Some(t) != title.as_ref());
    (title, composer)
}

#[cfg(test)]
mod tests {
    use super::super::{Glyph, Line, Page, Shape, TextChar};
    use super::*;

    const SP: f32 = 5.0;
    const TOP: f32 = 100.0;

    fn y(pos: i32) -> f32 {
        TOP + 4.0 * SP - pos as f32 * SP / 2.0
    }
    fn glyph(cp: u32, x: f32, pos: i32) -> Glyph {
        Glyph {
            cp,
            x,
            y: y(pos),
            size: 4.0 * SP,
        }
    }
    fn vline(x: f32, y0: f32, y1: f32) -> Line {
        Line {
            x0: x,
            y0,
            x1: x,
            y1,
            width: 0.5,
        }
    }
    /// Quarter-ish note with an up stem; returns the stem's x.
    fn note(p: &mut Page, cp: u32, x: f32, pos: i32) -> f32 {
        p.glyphs.push(glyph(cp, x, pos));
        let sx = x + 1.18 * SP;
        p.lines.push(vline(sx, y(pos), y(pos) - 3.5 * SP));
        sx
    }

    /// One staff in 3/4: E4 G4 (quarters), A4 B4 (beamed eighths) | C5 dotted half ‖
    fn page() -> Page {
        let mut p = Page {
            width: 200.0,
            height: 200.0,
            ..Page::default()
        };
        for k in 0..5 {
            let yy = TOP + k as f32 * SP;
            // Two pieces per line, as MuseScore draws them.
            p.lines.push(Line {
                x0: 10.0,
                y0: yy,
                x1: 100.0,
                y1: yy,
                width: 0.3,
            });
            p.lines.push(Line {
                x0: 100.0,
                y0: yy,
                x1: 162.0,
                y1: yy,
                width: 0.3,
            });
        }
        p.glyphs.push(glyph(0xE050, 12.0, 2)); // G clef
        p.glyphs.push(glyph(0xE083, 30.0, 6)); // 3
        p.glyphs.push(glyph(0xE084, 30.0, 2)); // 4
        note(&mut p, 0xE0A4, 45.0, 0);
        note(&mut p, 0xE0A4, 60.0, 2);
        let a = note(&mut p, 0xE0A4, 75.0, 3);
        let b = note(&mut p, 0xE0A4, 88.0, 4);
        let (ya, yb) = (y(3) - 3.5 * SP, y(4) - 3.5 * SP);
        p.shapes.push(Shape {
            points: vec![(a, ya), (b, yb), (b, yb + 2.5), (a, ya + 2.5), (a, ya)],
            curved: false,
            filled: true,
            stroked: false,
        });
        p.lines.push(vline(100.0, TOP, TOP + 4.0 * SP));
        note(&mut p, 0xE0A3, 110.0, 5);
        p.glyphs.push(glyph(0xE1E7, 118.0, 5));
        p.lines.push(vline(157.0, TOP, TOP + 4.0 * SP));
        p.shapes.push(Shape {
            points: vec![
                (159.0, TOP),
                (161.5, TOP),
                (161.5, TOP + 20.0),
                (159.0, TOP + 20.0),
            ],
            curved: false,
            filled: true,
            stroked: false,
        });
        p
    }

    fn pitches(m: &Measure) -> Vec<(u8, i32, i64)> {
        m.voices
            .iter()
            .flat_map(|v| &v.events)
            .flat_map(|e| e.notes.iter().map(move |n| (n.step, n.octave, e.dur)))
            .collect()
    }

    #[test]
    fn reads_a_simple_staff() {
        let s = recognize(&[page()]).unwrap();
        assert_eq!(s.measures.len(), 2);
        assert_eq!(s.report.closed, 2);
        let m = &s.measures[0];
        assert_eq!(m.time, Some((3, 4)));
        assert_eq!(m.key, Some(0));
        assert_eq!(
            pitches(m),
            vec![(2, 4, Q), (4, 4, Q), (5, 4, Q / 2), (6, 4, Q / 2)]
        );
        let e = &m.voices[0].events[2];
        assert_eq!(e.beams, vec![Beam::Begin]);
        assert_eq!(pitches(&s.measures[1]), vec![(0, 5, 3 * Q)]);
        assert_eq!(s.measures[1].bar, BarStyle::Final);
        let xml = super::super::write::musicxml(&s);
        let summary = crate::analyze::summarize(&xml).unwrap();
        assert_eq!(summary.measures, 2);
        assert_eq!(summary.time_signatures, vec!["3/4"]);
    }

    #[test]
    fn a_sharp_in_the_key_signature_alters_every_f() {
        let mut p = page();
        p.glyphs.push(glyph(0xE262, 22.0, 8)); // F♯ on the top line, after the clef
        p.glyphs.push(glyph(0xE0A4, 50.0, 1)); // F4 needs no stem for this check
        let s = recognize(&[p]).unwrap();
        assert_eq!(s.measures[0].key, Some(1));
        let f = s.measures[0]
            .voices
            .iter()
            .flat_map(|v| &v.events)
            .flat_map(|e| &e.notes)
            .find(|n| n.step == 3)
            .unwrap();
        assert_eq!(f.alter, 1);
    }

    fn chars(text: &str, x0: f32, size: f32, raised: &[usize]) -> Vec<TextChar> {
        text.chars()
            .enumerate()
            .map(|(i, ch)| {
                let sup = raised.contains(&i);
                TextChar {
                    ch,
                    x: x0 + i as f32 * size * 0.55,
                    y: if sup { 40.0 } else { 45.0 },
                    width: size * 0.5,
                    size: if sup { size * 0.75 } else { size },
                    italic: false,
                    bold: false,
                }
            })
            .collect()
    }

    #[test]
    fn adjacent_chord_symbols_come_apart() {
        let cs = chars("Am7B7", 10.0, 15.0, &[]);
        let refs: Vec<&TextChar> = cs.iter().collect();
        let got: Vec<String> = chord_symbols(&refs).into_iter().map(|c| c.1).collect();
        assert_eq!(got, vec!["Am7", "B7"]);
    }

    #[test]
    fn raised_extensions_become_parentheses_when_needed() {
        let cs = chars("EΔ7♯11", 10.0, 15.0, &[3, 4, 5]);
        let refs: Vec<&TextChar> = cs.iter().collect();
        let got = chord_symbols(&refs);
        assert_eq!(got.len(), 1);
        assert!(
            got[0].1 == "EΔ7♯11" || got[0].1 == "EΔ7(♯11)",
            "{}",
            got[0].1
        );
        assert!(got[0].2.extensions.iter().any(|e| e == "#11"));
    }
}
