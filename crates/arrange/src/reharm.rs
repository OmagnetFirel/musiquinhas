//! Jazz reharmonization of an existing progression, in levels:
//! 0 = color (7M, m7, 7(9)) + ii–V and secondary dominants before targets;
//! 1 = + tritone substitutes; 2 = + passing diminished chords (placed first).
//! A substitution is kept only if the melody still fits (see [`TOLERANCE`]).

use musiquinhas_core::chord::{self, Chord, Quality, Seventh};
use musiquinhas_core::harmony::{self, Function, Key, Relation};
use serde::Serialize;

use crate::grid::Texture;
use crate::harmonize::{motion, support, Event, Fun, Why};
use crate::key;
use crate::spell;
use crate::vocab;

/// A chord of the progression to reharmonize.
#[derive(Debug, Clone)]
pub struct Input {
    pub start: u64,
    pub end: u64,
    pub chord: Chord,
}

/// Why a chord differs from the original.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Substitution {
    /// Extensions added (C → C7M).
    Color { from: String },
    /// ii–V prepared before the target.
    #[serde(rename = "ii_v")]
    IiV { target: String },
    /// Secondary dominant leading to the target.
    SecondaryDominant { target: String },
    /// Tritone substitute of a dominant (same tritone, bass a half step above the target).
    Tritone { from: String },
    /// Diminished chord connecting two neighboring degrees.
    PassingDiminished { to: String },
}

/// How much worse (normalized fit) a substitute may fit the melody than the original.
const TOLERANCE: f32 = 0.15;

#[derive(Debug, Clone)]
struct Item {
    start: u64,
    end: u64,
    chord: Chord,
    sub: Option<Substitution>,
    tritone: bool,
    passing: bool,
}

/// Fit of a chord over `[start, end)` (same scale as the harmonizer's emission, no prior).
fn fit(tex: &Texture, start: u64, end: u64, c: &Chord, scale: u16) -> f32 {
    let p = tex.profile(start, end);
    if p.total <= 1e-6 {
        return 0.0;
    }
    let roles = vocab::roles(c.root, &c.intervals());
    let mut s = 0.0;
    for pc in 0..12 {
        let w = p.w[pc];
        if w <= 0.0 {
            continue;
        }
        match roles[pc] {
            Some(r) => s += w * r.support(),
            None => {
                s -= w * if scale >> pc & 1 == 1 { 0.4 } else { 1.0 };
                s -= 0.6 * p.strong[pc];
            }
        }
    }
    2.2 * s / p.total
}

fn make(root: &str, suffix: &str) -> Option<Chord> {
    chord::parse(&format!("{root}{suffix}"))
}

fn is_dominant7(c: &Chord) -> bool {
    c.quality == Quality::Major && c.seventh == Some(Seventh::Minor)
}

struct Ctx<'a> {
    tex: &'a Texture,
    keys: &'a [Key],
    fallback: Key,
}

impl Ctx<'_> {
    fn key_at(&self, tick: u64) -> Key {
        if self.keys.is_empty() {
            return self.fallback;
        }
        self.keys[self.tex.bar_at(tick).min(self.keys.len() - 1)]
    }

    fn scale(&self, tick: u64) -> u16 {
        key::scale_mask(self.key_at(tick))
    }

    fn fit(&self, start: u64, end: u64, c: &Chord) -> f32 {
        fit(self.tex, start, end, c, self.scale(start))
    }

    /// Accepts `new` over `old` on a span if the melody still fits.
    fn fits(&self, start: u64, end: u64, old: &Chord, new: &Chord) -> bool {
        self.fit(start, end, new) >= self.fit(start, end, old) - TOLERANCE
    }

    /// Split point of an item: the second half, on a beat (2+2, 2+1, 1+1).
    fn half(&self, it: &Item) -> Option<u64> {
        let beat = self.tex.beat_at(it.start).max(1);
        let beats = (it.end - it.start) / beat;
        (beats >= 2).then(|| it.start + (beats - beats / 2) * beat)
    }
}

/// Adds sevenths/tensions according to the chord's function.
fn color(ctx: &Ctx<'_>, it: &Item, next: Option<&Item>) -> Option<Chord> {
    let c = &it.chord;
    if (c.seventh.is_some() && !is_dominant7(c)) || !c.extensions.is_empty() || c.bass.is_some() {
        return None;
    }
    let key = ctx.key_at(it.start);
    let a = harmony::analyse(c, key);
    let resolves = next.is_some_and(|n| n.chord.root == (c.root + 5) % 12);
    let dominant = a.as_ref().is_some_and(|a| a.function == Function::Dominant) || resolves;
    let p = ctx.tex.profile(it.start, it.end);
    let root_heavy = p.total > 0.0 && p.w[usize::from(c.root)] / p.total > 0.3;
    let options: &[&str] = match c.quality {
        Quality::Major if dominant => &["7(9)", "7(b9)", "7"],
        Quality::Major if root_heavy => &["6"],
        Quality::Major => &["7M", "6"],
        Quality::Minor => &["m7"],
        Quality::Diminished if key.minor => &["°7"],
        Quality::Diminished => &["m7(b5)"],
        _ => return None,
    };
    let mut best: Option<(f32, Chord)> = None;
    for s in options {
        let Some(new) = make(&c.root_name, s) else {
            continue;
        };
        let f = ctx.fit(it.start, it.end, &new);
        if best.as_ref().is_none_or(|b| f > b.0 + 1e-4) {
            best = Some((f, new));
        }
    }
    best.filter(|(f, _)| *f >= ctx.fit(it.start, it.end, c) - TOLERANCE)
        .map(|(_, ch)| ch)
}

fn colored(ctx: &Ctx<'_>, items: Vec<Item>) -> Vec<Item> {
    let mut out = items.clone();
    for i in 0..items.len() {
        if let Some(new) = color(ctx, &items[i], items.get(i + 1)) {
            let from = items[i].chord.symbol();
            out[i].chord = new;
            out[i].sub.get_or_insert(Substitution::Color { from });
        }
    }
    out
}

/// ii–V before targets (when the dominant is already there) and secondary dominants on
/// the second half of the previous chord. Runs backwards, so a chord prepares what its
/// successor became (C | G7 | C → C A7 | Dm7 G7 | C, never D7 → Dm7).
fn prepared(ctx: &Ctx<'_>, items: Vec<Item>) -> Vec<Item> {
    let mut tail: Vec<Item> = Vec::with_capacity(items.len() * 2);
    for it in items.iter().rev() {
        let group = prepare_one(ctx, it, tail.last());
        tail.extend(group.into_iter().rev());
    }
    tail.reverse();
    tail
}

fn prepare_one(ctx: &Ctx<'_>, it: &Item, next: Option<&Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(2);
    {
        let Some(next) = next else {
            return vec![it.clone()];
        };
        let target = &next.chord;
        let usable = matches!(target.quality, Quality::Major | Quality::Minor);
        let Some(split) = ctx.half(it).filter(|_| usable) else {
            return vec![it.clone()];
        };
        let letter = spell::letter_of(&target.root_name);
        let flats = spell::flat_key(ctx.key_at(next.start));
        let v_root = (target.root + 7) % 12;
        let v_name = spell::with_letter(letter + 4, v_root, flats);
        let target_name = target.symbol();
        if it.chord.root == v_root && it.chord.quality == Quality::Major {
            // V → I becomes ii–V → I.
            let ii_root = (target.root + 2) % 12;
            let ii_name = spell::with_letter(letter + 1, ii_root, flats);
            let suffix = if target.quality == Quality::Minor {
                "m7(b5)"
            } else {
                "m7"
            };
            if let Some(ii) = make(&ii_name, suffix) {
                if ctx.fits(it.start, split, &it.chord, &ii) {
                    out.push(Item {
                        start: it.start,
                        end: split,
                        chord: ii,
                        sub: Some(Substitution::IiV {
                            target: target_name.clone(),
                        }),
                        tritone: false,
                        passing: false,
                    });
                    let mut v = it.clone();
                    v.start = split;
                    if v.chord.seventh.is_none() {
                        if let Some(c) = make(&v_name, "7") {
                            v.chord = c;
                        }
                    }
                    v.sub = Some(Substitution::IiV {
                        target: target_name,
                    });
                    out.push(v);
                    return out;
                }
            }
            out.push(it.clone());
            return out;
        }
        if it.chord.root == target.root && it.chord.quality == target.quality {
            out.push(it.clone());
            return out;
        }
        // Secondary dominant of the target in the second half.
        if let Some(v) = make(&v_name, "7") {
            if ctx.fits(split, it.end, &it.chord, &v) {
                out.push(Item {
                    end: split,
                    ..it.clone()
                });
                out.push(Item {
                    start: split,
                    end: it.end,
                    chord: v,
                    sub: Some(Substitution::SecondaryDominant {
                        target: target_name,
                    }),
                    tritone: false,
                    passing: false,
                });
                return out;
            }
        }
        out.push(it.clone());
    }
    out
}

fn tritone_subs(ctx: &Ctx<'_>, items: Vec<Item>) -> Vec<Item> {
    let mut out = items.clone();
    for i in 0..items.len() {
        let (it, Some(next)) = (&items[i], items.get(i + 1)) else {
            continue;
        };
        if !is_dominant7(&it.chord) || next.chord.root != (it.chord.root + 5) % 12 {
            continue;
        }
        let root = (next.chord.root + 1) % 12;
        let name = spell::with_letter(spell::letter_of(&next.chord.root_name) + 1, root, true);
        let suffix = if it.chord.extensions.iter().any(|e| e == "9") {
            "7(9)"
        } else {
            "7"
        };
        let Some(sub) = make(&name, suffix) else {
            continue;
        };
        if ctx.fits(it.start, it.end, &it.chord, &sub) {
            out[i].sub = Some(Substitution::Tritone {
                from: it.chord.symbol(),
            });
            out[i].chord = sub;
            out[i].tritone = true;
        }
    }
    out
}

fn passing_dims(ctx: &Ctx<'_>, items: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(items.len() * 2);
    for (i, it) in items.iter().enumerate() {
        let next = items.get(i + 1);
        let beat = ctx.tex.beat_at(it.start).max(1);
        let ok = next.is_some_and(|n| {
            n.chord.root == (it.chord.root + 2) % 12
                && matches!(n.chord.quality, Quality::Major | Quality::Minor)
        }) && it.end - it.start >= 2 * beat;
        if !ok {
            out.push(it.clone());
            continue;
        }
        let next = next.unwrap_or(it);
        let split = it.end - beat;
        let name = spell::with_letter(
            spell::letter_of(&it.chord.root_name),
            (it.chord.root + 1) % 12,
            false,
        );
        match make(&name, "°7") {
            Some(dim) if ctx.fits(split, it.end, &it.chord, &dim) => {
                out.push(Item {
                    end: split,
                    ..it.clone()
                });
                out.push(Item {
                    start: split,
                    end: it.end,
                    chord: dim,
                    sub: Some(Substitution::PassingDiminished {
                        to: next.chord.symbol(),
                    }),
                    tritone: false,
                    passing: true,
                });
            }
            _ => out.push(it.clone()),
        }
    }
    out
}

/// Reharmonizes `chords` at `level` (0..=2). `keys` is the key of each bar of `tex`.
pub fn reharmonize(tex: &Texture, chords: &[Input], keys: &[Key], level: u8) -> Vec<Event> {
    let all: Vec<Chord> = chords.iter().map(|c| c.chord.clone()).collect();
    let ctx = Ctx {
        tex,
        keys,
        fallback: harmony::guess_key(&all).unwrap_or(Key {
            tonic: 0,
            minor: false,
        }),
    };
    let mut items: Vec<Item> = chords
        .iter()
        .filter(|c| c.end > c.start)
        .map(|c| Item {
            start: c.start,
            end: c.end,
            chord: c.chord.clone(),
            sub: None,
            tritone: false,
            passing: false,
        })
        .collect();
    // Passing diminished chords first: they already lead into their neighbor, so the
    // secondary dominant pass leaves those spots alone.
    if level >= 2 {
        items = passing_dims(&ctx, items);
    }
    items = prepared(&ctx, items);
    items = colored(&ctx, items);
    if level >= 1 {
        items = tritone_subs(&ctx, items);
    }
    // Two substitutions may land on the same chord side by side (… Dm7 | Dm7 …).
    let mut merged: Vec<Item> = Vec::with_capacity(items.len());
    for it in items {
        match merged.last_mut() {
            Some(m) if m.chord == it.chord && m.end == it.start => m.end = it.end,
            _ => merged.push(it),
        }
    }
    explain(&ctx, &merged)
}

fn explain(ctx: &Ctx<'_>, items: &[Item]) -> Vec<Event> {
    let mut out = Vec::with_capacity(items.len());
    let mut prev: Option<Fun> = None;
    for (i, it) in items.iter().enumerate() {
        let key = ctx.key_at(it.start);
        let c = &it.chord;
        let next = items.get(i + 1);
        let a = harmony::analyse(c, key);
        let target_degree = || {
            next.and_then(|n| harmony::analyse(&n.chord, ctx.key_at(n.start)))
                .map_or_else(|| "?".to_owned(), |a| a.degree)
        };
        let degree = if it.tritone {
            format!("subV7/{}", target_degree())
        } else if it.passing {
            format!("°7/{}", target_degree())
        } else {
            a.as_ref()
                .map_or_else(|| "?".to_owned(), |a| a.degree.clone())
        };
        let special = it.tritone || it.passing;
        let function = if special {
            Some(Function::Dominant)
        } else {
            a.as_ref().map(|a| a.function)
        };
        let relation = if special {
            Some(Relation::SecondaryDominant)
        } else {
            a.as_ref().map(|a| a.relation)
        };
        let resolves_to = if it.tritone {
            Some((c.root + 11) % 12)
        } else if it.passing || c.quality == Quality::Diminished {
            Some((c.root + 1) % 12)
        } else if c.quality == Quality::Major
            && (c.seventh == Some(Seventh::Minor) || function == Some(Function::Dominant))
        {
            Some((c.root + 5) % 12)
        } else {
            None
        };
        let fun = Fun {
            root: c.root,
            key,
            function,
            relation,
            resolves_to,
            tonic: matches!(degree.as_str(), "I" | "i"),
            dominant: degree == "V" && relation == Some(Relation::Diatonic),
            tritone: it.tritone,
            passing: it.passing,
        };
        let roles = vocab::roles(c.root, &c.intervals());
        let (support, fit) = support(ctx.tex, it.start, it.end, &roles, spell::flat_key(key));
        out.push(Event {
            start: it.start,
            end: it.end,
            symbol: c.symbol(),
            why: Why {
                key: spell::key_name(key),
                degree,
                function,
                relation,
                support,
                fit,
                motion: motion(prev.as_ref(), &fun, i + 1 == items.len(), 0.0),
                substitution: it.sub.clone(),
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

    fn tex(notes: &[(u64, u64, u8)], n: usize) -> Texture {
        let bars = (0..n as u64)
            .map(|i| Bar {
                start: i * 4 * Q,
                end: (i + 1) * 4 * Q,
                numerator: 4,
                denominator: 4,
            })
            .collect();
        Texture::new(notes, bars, Q as u32)
    }

    fn input(spec: &[(&str, u64)]) -> Vec<Input> {
        let mut t = 0;
        spec.iter()
            .map(|&(s, beats)| {
                let i = Input {
                    start: t,
                    end: t + beats * Q,
                    chord: chord::parse(s).unwrap(),
                };
                t += beats * Q;
                i
            })
            .collect()
    }

    fn names(e: &[Event]) -> Vec<String> {
        e.iter().map(|e| e.symbol.clone()).collect()
    }

    #[test]
    fn prepares_targets_and_colors_chords() {
        // Melody: long chord tones (C E | D F | E G… ) so substitutions fit.
        let notes = [
            (0, 4 * Q, 64),
            (4 * Q, 6 * Q, 62),
            (6 * Q, 8 * Q, 65),
            (8 * Q, 12 * Q, 64),
        ];
        let t = tex(&notes, 3);
        let key = [Key {
            tonic: 0,
            minor: false,
        }; 3];
        let e = reharmonize(&t, &input(&[("C", 4), ("G", 4), ("C", 4)]), &key, 0);
        let n = names(&e);
        assert_eq!(n, vec!["C7M", "Dm7", "G7(9)", "C7M"], "{n:?}");
        assert!(matches!(
            e[1].why.substitution,
            Some(Substitution::IiV { .. })
        ));
        let last = e.last().unwrap();
        assert_eq!(last.why.motion, Some(crate::Motion::AuthenticCadence));
    }

    #[test]
    fn tritone_substitute_resolves_down_a_half_step() {
        let notes = [(0, 4 * Q, 65), (4 * Q, 8 * Q, 64)]; // F over the dominant, then E
        let t = tex(&notes, 2);
        let key = [Key {
            tonic: 0,
            minor: false,
        }; 2];
        let e = reharmonize(&t, &input(&[("G7", 4), ("C", 4)]), &key, 1);
        let n = names(&e);
        assert!(n.iter().any(|s| s.starts_with("Db7")), "{n:?}");
        let sub = e.iter().find(|x| x.symbol.starts_with("Db7")).unwrap();
        assert_eq!(sub.why.degree, "subV7/I");
        let after = e.iter().position(|x| x.symbol.starts_with("Db7")).unwrap() + 1;
        assert_eq!(e[after].why.motion, Some(crate::Motion::TritoneResolution));
    }

    #[test]
    fn passing_diminished_between_neighbors() {
        let notes = [(0, 4 * Q, 67), (4 * Q, 8 * Q, 65)];
        let t = tex(&notes, 2);
        let key = [Key {
            tonic: 0,
            minor: false,
        }; 2];
        let e = reharmonize(&t, &input(&[("C", 4), ("Dm", 4)]), &key, 2);
        let n = names(&e);
        assert!(n.iter().any(|s| s == "C#°7"), "{n:?}");
    }
}
