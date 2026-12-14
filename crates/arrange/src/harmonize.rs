//! Melody harmonization: a Viterbi search over candidate chords per slot.
//!
//! Emission = how well the slot's notes fit the chord (chord tones vs. non-chord tones,
//! weighted by duration and metric position) + the chord's prior in the style + cadence
//! terms. Transition = functional harmony (root motion, T→S→D→T, dominants resolving)
//! + harmonic rhythm. See docs/adr/0024.

use musiquinhas_core::harmony::{Function, Key, Relation};
use serde::{Deserialize, Serialize};

use crate::grid::{Density, Segment, Texture};
use crate::key;
use crate::reharm::{self, Substitution};
use crate::spell;
use crate::viterbi::best_path;
use crate::vocab::{self, Cand, Role};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// I, IV, V, vi.
    Simple,
    /// Diatonic triads and sevenths, secondary dominants, borrowed chords.
    Popular,
    /// Popular, then reharmonized (ii–V, tritone substitutes, passing diminished).
    Jazz,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub style: Style,
    pub density: Density,
    /// Forces the key (otherwise found from the notes, with modulations).
    pub key: Option<Key>,
    /// How many different harmonizations to propose (1..=3 is sensible).
    pub suggestions: usize,
}

/// How a chord follows the previous one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    Start,
    End,
    AuthenticCadence,
    PlagalCadence,
    HalfCadence,
    DeceptiveCadence,
    FifthDown,
    SecondaryResolution,
    TritoneResolution,
    Passing,
    KeyChange,
}

/// A melody note supporting a chord.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Support {
    pub pc: u8,
    pub name: String,
    pub role: Role,
    /// Share of the span's melodic weight (0..1).
    pub share: f32,
}

/// "Why this chord?"
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Why {
    pub key: String,
    pub degree: String,
    pub function: Option<Function>,
    pub relation: Option<Relation>,
    pub support: Vec<Support>,
    /// Share of the notes that are chord tones (0..1).
    pub fit: f32,
    pub motion: Option<Motion>,
    pub substitution: Option<Substitution>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub start: u64,
    pub end: u64,
    pub symbol: String,
    pub why: Why,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyAt {
    pub tick: u64,
    pub key: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Harmonization {
    pub keys: Vec<KeyAt>,
    pub suggestions: Vec<Vec<Event>>,
}

/// Penalty per earlier suggestion that already used a chord in a slot.
const DIVERSITY: f32 = 0.55;

/// Key of every bar (forced, or found from the notes).
pub fn bar_keys(tex: &Texture, forced: Option<Key>) -> Vec<Key> {
    if let Some(k) = forced {
        return vec![k; tex.bars.len()];
    }
    let hist: Vec<[f32; 12]> = tex
        .bars
        .iter()
        .map(|b| tex.profile(b.start, b.end).w)
        .collect();
    let last = tex
        .notes()
        .iter()
        .filter(|n| n.weight >= 1.0)
        .max_by_key(|n| n.start)
        .map(|n| n.pitch % 12);
    key::keys_per_bar(&hist, last)
}

/// Key changes as (bar start tick, name).
pub fn key_changes(tex: &Texture, keys: &[Key]) -> Vec<KeyAt> {
    let mut out: Vec<KeyAt> = Vec::new();
    let mut prev: Option<Key> = None;
    for (b, k) in tex.bars.iter().zip(keys) {
        if prev != Some(*k) {
            out.push(KeyAt {
                tick: b.start,
                key: spell::key_name(*k),
            });
            prev = Some(*k);
        }
    }
    out
}

fn emission(c: &Cand, seg: &Segment, scale: u16, first: bool, last: bool) -> f32 {
    let p = &seg.profile;
    let mut s = c.prior;
    if p.total > 1e-6 {
        let mut fit = 0.0;
        for pc in 0..12 {
            let w = p.w[pc];
            if w <= 0.0 {
                continue;
            }
            match c.roles[pc] {
                Some(r) => fit += w * r.support(),
                None => {
                    fit -= w * if scale >> pc & 1 == 1 { 0.4 } else { 1.0 };
                    fit -= 0.6 * p.strong[pc];
                }
            }
        }
        s += 2.2 * fit / p.total;
    }
    if first {
        s += if c.tonic {
            0.5
        } else if c.dominant {
            0.0
        } else {
            -0.15
        };
    }
    if last {
        s += if c.tonic { 2.0 } else { -1.0 };
    } else if seg.cadence > 0.0 {
        let k = seg.cadence;
        s += if c.tonic {
            0.45 * k
        } else if c.dominant {
            0.25 * k
        } else if c.relation == Relation::SecondaryDominant {
            -0.4 * k
        } else {
            -0.1 * k
        };
    }
    s
}

fn transition(a: &Cand, b: &Cand) -> f32 {
    use Function::*;
    if a.same_chord(b) {
        return 0.0;
    }
    let i = (b.root + 12 - a.root) % 12;
    let mut s: f32 = match i {
        5 => 0.35,
        7 => 0.05,
        2 => 0.1,
        10 | 11 => 0.0,
        8 | 9 => 0.1,
        3 | 4 => -0.05,
        1 => -0.1,
        6 => -0.35,
        _ => 0.05,
    };
    match (a.function, b.function) {
        (Dominant, Subdominant) => s -= 0.35,
        (Subdominant, Dominant) => s += 0.15,
        (Tonic, Subdominant) => s += 0.1,
        _ => {}
    }
    if let Some(target) = a.resolves_to {
        if b.root == target {
            s += 0.55;
        } else if a.root == b.root {
            // V → V7: same harmony, more color.
        } else if a.relation == Relation::SecondaryDominant {
            s -= 0.9;
        } else if a.dominant && b.function == Tonic {
            s += 0.1; // deceptive cadence
        } else {
            s -= 0.25;
        }
    }
    if b.relation == Relation::Borrowed {
        s -= 0.05;
    }
    if a.key != b.key {
        s -= 0.1;
    }
    s
}

/// Light description of a chord for naming motions (shared with the reharmonizer).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fun {
    pub root: u8,
    pub key: Key,
    pub function: Option<Function>,
    pub relation: Option<Relation>,
    pub resolves_to: Option<u8>,
    pub tonic: bool,
    pub dominant: bool,
    pub tritone: bool,
    pub passing: bool,
}

pub(crate) fn motion(prev: Option<&Fun>, cur: &Fun, last: bool, cadence: f32) -> Option<Motion> {
    let Some(p) = prev else {
        return Some(Motion::Start);
    };
    if p.key != cur.key {
        return Some(Motion::KeyChange);
    }
    if p.resolves_to == Some(cur.root) {
        return Some(if p.tritone {
            Motion::TritoneResolution
        } else if p.passing {
            Motion::Passing
        } else if p.relation == Some(Relation::SecondaryDominant) {
            Motion::SecondaryResolution
        } else if cur.tonic {
            Motion::AuthenticCadence
        } else {
            Motion::FifthDown
        });
    }
    let vi = (cur.root + 12 - cur.key.tonic) % 12 == if cur.key.minor { 8 } else { 9 };
    if p.dominant && vi {
        return Some(Motion::DeceptiveCadence);
    }
    if p.function == Some(Function::Subdominant) && cur.tonic {
        return Some(Motion::PlagalCadence);
    }
    if cur.dominant && cadence >= 0.4 {
        return Some(Motion::HalfCadence);
    }
    if last {
        return Some(Motion::End);
    }
    if (cur.root + 12 - p.root) % 12 == 5 {
        return Some(Motion::FifthDown);
    }
    None
}

/// Support list and fit of a chord (given by its roles) over `[start, end)`.
pub(crate) fn support(
    tex: &Texture,
    start: u64,
    end: u64,
    roles: &[Option<Role>; 12],
    flats: bool,
) -> (Vec<Support>, f32) {
    let p = tex.profile(start, end);
    if p.total <= 1e-6 {
        return (Vec::new(), 0.0);
    }
    let mut list: Vec<Support> = (0..12)
        .filter(|&pc| p.w[pc] > 0.0)
        .filter_map(|pc| {
            roles[pc].map(|role| Support {
                pc: pc as u8,
                name: spell::plain(pc as u8, flats).to_owned(),
                role,
                share: p.w[pc] / p.total,
            })
        })
        .collect();
    list.sort_by(|a, b| b.share.total_cmp(&a.share));
    let fit = list.iter().map(|s| s.share).sum::<f32>().min(1.0);
    (list, fit)
}

/// Harmonizes the texture. Returns up to `opts.suggestions` different harmonizations.
pub fn harmonize(tex: &Texture, opts: &Options) -> Harmonization {
    let keys = bar_keys(tex, opts.key);
    let mut out = Harmonization {
        keys: key_changes(tex, &keys),
        suggestions: Vec::new(),
    };
    let segs = tex.segments(opts.density);
    if segs.is_empty() {
        return out;
    }
    let style = if opts.style == Style::Jazz {
        Style::Popular
    } else {
        opts.style
    };
    let wanted = opts.suggestions.max(1);
    let paths = search(&segs, &keys, style, opts.density, wanted);
    let readings: Vec<Vec<Event>> = paths.iter().map(|p| events_of(tex, &segs, p)).collect();
    if opts.style != Style::Jazz {
        out.suggestions = readings;
        return out;
    }
    // Jazz: the best popular reading at growing reharmonization levels, then the
    // alternative readings at the deepest level; the first `wanted` distinct ones.
    let plan = (0..3u8)
        .map(|level| (0, level))
        .chain((1..readings.len()).map(|r| (r, 2)));
    for (r, level) in plan {
        if out.suggestions.len() >= wanted {
            break;
        }
        let input: Vec<reharm::Input> = readings[r]
            .iter()
            .filter_map(|e| {
                musiquinhas_core::chord::parse(&e.symbol).map(|chord| reharm::Input {
                    start: e.start,
                    end: e.end,
                    chord,
                })
            })
            .collect();
        let events = reharm::reharmonize(tex, &input, &keys, level);
        let same = |o: &Vec<Event>| {
            o.len() == events.len() && o.iter().zip(&events).all(|(a, b)| a.symbol == b.symbol)
        };
        if !out.suggestions.iter().any(same) {
            out.suggestions.push(events);
        }
    }
    out
}

/// The Viterbi search proper: `wanted` diverse best paths of (segment → candidate).
fn search(
    segs: &[Segment],
    keys: &[Key],
    style: Style,
    density: Density,
    wanted: usize,
) -> Vec<Vec<&'static Cand>> {
    // Vocabularies of the keys in use (leaked once per key and style: tiny, and it lets
    // paths borrow candidates without lifetimes tying them to this call).
    let seg_key: Vec<usize> = segs.iter().map(|s| key::index(keys[s.bar])).collect();
    let vocab = vocabularies(style);
    let n = segs.len();
    let states: Vec<usize> = seg_key.iter().map(|&k| vocab[k].len()).collect();
    let mut offsets = Vec::with_capacity(n);
    let mut total = 0;
    for &s in &states {
        offsets.push(total);
        total += s;
    }
    let mut emit = vec![0f32; total];
    for (t, seg) in segs.iter().enumerate() {
        let k = seg_key[t];
        let scale = key::scale_mask(key::from_index(k));
        for (j, c) in vocab[k].iter().enumerate() {
            emit[offsets[t] + j] = emission(c, seg, scale, t == 0, t + 1 == n);
        }
    }
    // Transition matrices for the key pairs that occur.
    let mut trans: Vec<Option<Vec<f32>>> = vec![None; 24 * 24];
    for t in 1..n {
        let (a, b) = (seg_key[t - 1], seg_key[t]);
        trans[a * 24 + b].get_or_insert_with(|| {
            let (va, vb) = (&vocab[a], &vocab[b]);
            let mut m = Vec::with_capacity(va.len() * vb.len());
            for x in va {
                for y in vb {
                    m.push(transition(x, y));
                }
            }
            m
        });
    }
    let change = match density {
        Density::Bar => 0.0,
        Density::Half => -0.25,
        Density::Beat => -0.12,
    };
    let mut used = vec![0u8; total];
    let mut paths: Vec<Vec<&'static Cand>> = Vec::new();
    for _ in 0..wanted {
        let path = best_path(
            &states,
            |t, j| {
                let i = offsets[t] + j;
                let penalty = if t == 0 || t + 1 == n {
                    0.0
                } else {
                    DIVERSITY * f32::from(used[i])
                };
                emit[i] - penalty
            },
            |t, i, j| {
                let (a, b) = (seg_key[t - 1], seg_key[t]);
                let m = trans[a * 24 + b].as_deref().unwrap_or(&[]);
                let base = m.get(i * states[t] + j).copied().unwrap_or(0.0);
                let same = vocab[a][i].same_chord(&vocab[b][j]);
                let seg = &segs[t];
                base + match (same, seg.bar_start) {
                    (true, _) if seg.profile.total <= 1e-6 => 0.4,
                    (true, false) => 0.2,
                    (false, false) => change,
                    _ => 0.0,
                }
            },
        );
        for (t, &j) in path.iter().enumerate() {
            used[offsets[t] + j] = used[offsets[t] + j].saturating_add(1);
        }
        let chords: Vec<&'static Cand> = path
            .iter()
            .enumerate()
            .map(|(t, &j)| &vocab[seg_key[t]][j])
            .collect();
        let symbols = |p: &[&Cand]| -> Vec<(u8, vocab::Kind)> {
            let mut v: Vec<(u8, vocab::Kind)> = p.iter().map(|c| (c.root, c.kind)).collect();
            v.dedup();
            v
        };
        let s = symbols(&chords);
        if !paths.iter().any(|p| symbols(p) == s) {
            paths.push(chords);
        }
    }
    paths
}

/// Candidate lists of the 24 keys for a style, built once per process.
fn vocabularies(style: Style) -> &'static [Vec<Cand>; 24] {
    use std::sync::OnceLock;
    static SIMPLE: OnceLock<[Vec<Cand>; 24]> = OnceLock::new();
    static POPULAR: OnceLock<[Vec<Cand>; 24]> = OnceLock::new();
    let cell = if style == Style::Simple {
        &SIMPLE
    } else {
        &POPULAR
    };
    cell.get_or_init(|| std::array::from_fn(|k| vocab::vocabulary(key::from_index(k), style)))
}

fn fun_of(c: &Cand) -> Fun {
    Fun {
        root: c.root,
        key: c.key,
        function: Some(c.function),
        relation: Some(c.relation),
        resolves_to: c.resolves_to,
        tonic: c.tonic,
        dominant: c.dominant,
        tritone: false,
        passing: false,
    }
}

/// Merges equal consecutive chords into events with their explanation.
fn events_of(tex: &Texture, segs: &[Segment], path: &[&Cand]) -> Vec<Event> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for (t, c) in path.iter().enumerate() {
        match spans.last_mut() {
            Some(s) if path[s.0].same_chord(c) => s.1 = t,
            _ => spans.push((t, t)),
        }
    }
    let mut out = Vec::with_capacity(spans.len());
    let mut prev: Option<Fun> = None;
    let n = spans.len();
    for (k, &(a, b)) in spans.iter().enumerate() {
        let c = path[a];
        let (start, end) = (segs[a].start, segs[b].end);
        let fun = fun_of(c);
        let (support, fit) = support(tex, start, end, &c.roles, spell::flat_key(c.key));
        out.push(Event {
            start,
            end,
            symbol: c.symbol(),
            why: Why {
                key: spell::key_name(c.key),
                degree: c.degree.to_owned(),
                function: Some(c.function),
                relation: Some(c.relation),
                support,
                fit,
                motion: motion(prev.as_ref(), &fun, k + 1 == n, segs[b].cadence),
                substitution: None,
            },
        });
        prev = Some(fun);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Bar;

    const Q: u64 = 480;

    fn bars(n: usize) -> Vec<Bar> {
        (0..n as u64)
            .map(|i| Bar {
                start: i * 4 * Q,
                end: (i + 1) * 4 * Q,
                numerator: 4,
                denominator: 4,
            })
            .collect()
    }

    /// Melody from (MIDI pitch, quarters) pairs.
    fn melody(notes: &[(u8, f32)]) -> Vec<(u64, u64, u8)> {
        let mut t = 0u64;
        notes
            .iter()
            .map(|&(p, q)| {
                let d = (q * Q as f32) as u64;
                let n = (t, t + d, p);
                t += d;
                n
            })
            .collect()
    }

    /// "Ode to Joy" (public domain), in C.
    fn ode() -> Texture {
        let (c, d, e, f, g) = (60, 62, 64, 65, 67);
        let notes = melody(&[
            (e, 1.),
            (e, 1.),
            (f, 1.),
            (g, 1.),
            (g, 1.),
            (f, 1.),
            (e, 1.),
            (d, 1.),
            (c, 1.),
            (c, 1.),
            (d, 1.),
            (e, 1.),
            (e, 1.5),
            (d, 0.5),
            (d, 2.),
            (e, 1.),
            (e, 1.),
            (f, 1.),
            (g, 1.),
            (g, 1.),
            (f, 1.),
            (e, 1.),
            (d, 1.),
            (c, 1.),
            (c, 1.),
            (d, 1.),
            (e, 1.),
            (d, 1.5),
            (c, 0.5),
            (c, 2.),
        ]);
        Texture::new(&notes, bars(8), Q as u32)
    }

    fn symbols(events: &[Event]) -> Vec<(u64, String)> {
        events
            .iter()
            .map(|e| (e.start / (4 * Q), e.symbol.clone()))
            .collect()
    }

    #[test]
    fn harmonizes_ode_to_joy_simply() {
        let h = harmonize(
            &ode(),
            &Options {
                style: Style::Simple,
                density: Density::Half,
                key: None,
                suggestions: 1,
            },
        );
        assert_eq!(h.keys[0].key, "C");
        let s = &h.suggestions[0];
        let names = symbols(s);
        assert_eq!(names.first().map(|x| x.1.as_str()), Some("C"), "{names:?}");
        assert_eq!(names.last().map(|x| x.1.as_str()), Some("C"), "{names:?}");
        // Half cadence on the dominant at bar 4, authentic cadence at the end.
        assert!(names.iter().any(|(b, n)| *b == 3 && n == "G"), "{names:?}");
        let last = s.last().unwrap();
        assert_eq!(last.why.motion, Some(Motion::AuthenticCadence), "{names:?}");
        assert!(last.why.fit > 0.6);
    }

    #[test]
    fn popular_style_uses_sevenths_and_offers_alternatives() {
        let h = harmonize(
            &ode(),
            &Options {
                style: Style::Popular,
                density: Density::Half,
                key: None,
                suggestions: 3,
            },
        );
        assert!(h.suggestions.len() >= 2);
        let first: Vec<String> = h.suggestions[0].iter().map(|e| e.symbol.clone()).collect();
        assert!(first.iter().any(|s| s == "G7"), "{first:?}");
        assert_ne!(
            h.suggestions[0]
                .iter()
                .map(|e| &e.symbol)
                .collect::<Vec<_>>(),
            h.suggestions[1]
                .iter()
                .map(|e| &e.symbol)
                .collect::<Vec<_>>()
        );
        for s in &h.suggestions {
            assert_eq!(s.last().unwrap().symbol.chars().next(), Some('C'));
        }
    }

    #[test]
    fn jazz_reharmonizes_the_popular_reading() {
        let h = harmonize(
            &ode(),
            &Options {
                style: Style::Jazz,
                density: Density::Half,
                key: None,
                suggestions: 3,
            },
        );
        assert_eq!(h.suggestions.len(), 3);
        let subs = h.suggestions[2]
            .iter()
            .filter(|e| e.why.substitution.is_some())
            .count();
        assert!(subs > 0);
    }

    #[test]
    fn a_minor_melody_gets_a_minor_key() {
        // A natural minor tune ending on A with a G# leading tone.
        let (a, b, c, d, e, gs) = (69, 71, 72, 74, 76, 68);
        let notes = melody(&[
            (a, 1.),
            (c, 1.),
            (e, 2.),
            (d, 1.),
            (c, 1.),
            (b, 2.),
            (c, 1.),
            (b, 1.),
            (a, 1.),
            (gs, 1.),
            (a, 4.),
        ]);
        let tex = Texture::new(&notes, bars(4), Q as u32);
        let h = harmonize(
            &tex,
            &Options {
                style: Style::Popular,
                density: Density::Bar,
                key: None,
                suggestions: 1,
            },
        );
        assert_eq!(h.keys[0].key, "Am");
        let s = &h.suggestions[0];
        assert_eq!(s.last().unwrap().symbol, "Am");
    }

    #[test]
    fn is_fast_on_long_pieces() {
        // 400 bars of a scale-wise tune, four quarter notes per bar.
        let steps = [0u8, 2, 4, 5, 7, 9, 11, 12, 11, 9, 7, 5, 4, 2];
        let notes: Vec<(u64, u64, u8)> = (0..1600u64)
            .map(|i| (i * Q, (i + 1) * Q, 60 + steps[i as usize % steps.len()]))
            .collect();
        let tex = Texture::new(&notes, bars(400), Q as u32);
        let opts = Options {
            style: Style::Popular,
            density: Density::Half,
            key: None,
            suggestions: 3,
        };
        let _ = harmonize(&tex, &opts); // warm the vocabularies
        let t = std::time::Instant::now();
        let h = harmonize(&tex, &opts);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(!h.suggestions.is_empty());
        // Generous bound for debug builds on slow CI; release is ~1 ms.
        assert!(ms < 400.0, "{ms} ms");
        eprintln!("harmonize 400 bars × 3 suggestions: {ms:.2} ms");
    }
}
