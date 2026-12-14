//! MusicXML 4.0 (partwise) from the recognized score.

use std::fmt::Write as _;

use musiquinhas_core::chord::{Chord, Quality, Seventh};

use super::recognize::{BarStyle, Beam, Clef, Event, Measure, Part, Score, Syllabic, Q};
use super::smufl::ClefSign;

const STEPS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn type_name(value: f64) -> &'static str {
    const NAMES: [(f64, &str); 10] = [
        (16.0, "long"),
        (8.0, "breve"),
        (4.0, "whole"),
        (2.0, "half"),
        (1.0, "quarter"),
        (0.5, "eighth"),
        (0.25, "16th"),
        (0.125, "32nd"),
        (0.0625, "64th"),
        (0.03125, "128th"),
    ];
    NAMES
        .iter()
        .min_by(|a, b| (a.0 - value).abs().total_cmp(&(b.0 - value).abs()))
        .map_or("quarter", |n| n.1)
}

fn accidental_name(alter: i32) -> &'static str {
    match alter {
        -2 => "flat-flat",
        -1 => "flat",
        1 => "sharp",
        2 => "double-sharp",
        _ => "natural",
    }
}

fn clef_xml(staff: usize, c: Clef) -> String {
    let mut s = format!("<clef number=\"{staff}\">");
    match c.sign {
        ClefSign::Percussion => s.push_str("<sign>percussion</sign>"),
        sign => {
            let letter = match sign {
                ClefSign::F => "F",
                ClefSign::C => "C",
                _ => "G",
            };
            let _ = write!(s, "<sign>{letter}</sign><line>{}</line>", c.line);
            if c.octave != 0 {
                let _ = write!(s, "<clef-octave-change>{}</clef-octave-change>", c.octave);
            }
        }
    }
    s.push_str("</clef>");
    s
}

/// Root/bass spelled as "F#", "Bb" → (step, alter).
fn spelled(name: &str) -> (String, i32) {
    let mut chars = name.chars();
    let step = chars.next().map_or("C".into(), |c| c.to_string());
    let alter = chars
        .map(|c| match c {
            '#' => 1,
            'b' => -1,
            _ => 0,
        })
        .sum();
    (step, alter)
}

fn kind(ch: &Chord) -> &'static str {
    let has = |e: &str| ch.extensions.iter().any(|x| x == e);
    match (ch.quality, ch.seventh) {
        (Quality::Major, None) if has("6") => "major-sixth",
        (Quality::Major, None) => "major",
        (Quality::Major, Some(Seventh::Major)) => "major-seventh",
        (Quality::Major, Some(_)) if has("13") => "dominant-13th",
        (Quality::Major, Some(_)) if has("9") && ch.compact => "dominant-ninth",
        (Quality::Major, Some(_)) => "dominant",
        (Quality::Minor, None) if has("6") => "minor-sixth",
        (Quality::Minor, None) => "minor",
        (Quality::Minor, Some(Seventh::Major)) => "major-minor",
        (Quality::Minor, Some(_)) => "minor-seventh",
        (Quality::Diminished, Some(_)) => "diminished-seventh",
        (Quality::Diminished, None) => "diminished",
        (Quality::HalfDiminished, _) => "half-diminished",
        (Quality::Augmented, Some(_)) => "augmented-seventh",
        (Quality::Augmented, None) => "augmented",
        (Quality::Sus2, _) => "suspended-second",
        (Quality::Sus4, _) => "suspended-fourth",
        (Quality::Power, _) => "power",
    }
}

fn harmony_xml(symbol: &str, ch: &Chord, offset: i64, staff: usize) -> String {
    let (step, alter) = spelled(&ch.root_name);
    let mut s = String::from("<harmony print-frame=\"no\"><root>");
    let _ = write!(s, "<root-step>{step}</root-step>");
    if alter != 0 {
        let _ = write!(s, "<root-alter>{alter}</root-alter>");
    }
    // The printed suffix ("m7", "7(♭9)", "Δ7") as the kind's text.
    let body = symbol.split('/').next().unwrap_or(symbol);
    let root_chars = ch.root_name.chars().count();
    let suffix: String = body.chars().skip(root_chars).collect();
    let _ = write!(
        s,
        "</root><kind text=\"{}\">{}</kind>",
        esc(&suffix),
        kind(ch)
    );
    if let Some((_, name)) = &ch.bass {
        let (bstep, balter) = spelled(name);
        let _ = write!(s, "<bass><bass-step>{bstep}</bass-step>");
        if balter != 0 {
            let _ = write!(s, "<bass-alter>{balter}</bass-alter>");
        }
        s.push_str("</bass>");
    }
    if offset != 0 {
        let _ = write!(s, "<offset>{offset}</offset>");
    }
    let _ = write!(s, "<staff>{staff}</staff></harmony>");
    s
}

fn note_xml(e: &Event, voice: usize, staff: Option<usize>, out: &mut String) {
    let rest = e.notes.is_empty();
    let count = if rest { 1 } else { e.notes.len() };
    for i in 0..count {
        out.push_str("<note>");
        if i > 0 {
            out.push_str("<chord/>");
        }
        if rest {
            out.push_str(if e.measure_rest {
                "<rest measure=\"yes\"/>"
            } else {
                "<rest/>"
            });
        } else {
            let n = &e.notes[i];
            let _ = write!(out, "<pitch><step>{}</step>", STEPS[n.step as usize % 7]);
            if n.alter != 0 {
                let _ = write!(out, "<alter>{}</alter>", n.alter);
            }
            let _ = write!(out, "<octave>{}</octave></pitch>", n.octave);
        }
        let _ = write!(out, "<duration>{}</duration>", e.dur);
        let note = e.notes.get(i);
        if note.is_some_and(|n| n.tie_stop) {
            out.push_str("<tie type=\"stop\"/>");
        }
        if note.is_some_and(|n| n.tie_start) {
            out.push_str("<tie type=\"start\"/>");
        }
        let _ = write!(out, "<voice>{voice}</voice>");
        if !e.measure_rest {
            let _ = write!(out, "<type>{}</type>", type_name(e.value));
            for _ in 0..e.dots {
                out.push_str("<dot/>");
            }
        }
        if let Some(a) = note.and_then(|n| n.accidental) {
            let _ = write!(out, "<accidental>{}</accidental>", accidental_name(a));
        }
        if let Some((actual, normal)) = e.tuplet {
            let _ = write!(
                out,
                "<time-modification><actual-notes>{actual}</actual-notes><normal-notes>{normal}</normal-notes></time-modification>"
            );
        }
        if let Some(up) = e.stem_up {
            out.push_str(if up {
                "<stem>up</stem>"
            } else {
                "<stem>down</stem>"
            });
        }
        if let Some(s) = staff {
            let _ = write!(out, "<staff>{s}</staff>");
        }
        if i == 0 {
            for (level, b) in e.beams.iter().enumerate() {
                let v = match b {
                    Beam::Begin => "begin",
                    Beam::Continue => "continue",
                    Beam::End => "end",
                    Beam::ForwardHook => "forward hook",
                    Beam::BackwardHook => "backward hook",
                };
                let _ = write!(out, "<beam number=\"{}\">{v}</beam>", level + 1);
            }
        }
        let mut notations = String::new();
        if note.is_some_and(|n| n.tie_stop) {
            notations.push_str("<tied type=\"stop\"/>");
        }
        if note.is_some_and(|n| n.tie_start) {
            notations.push_str("<tied type=\"start\"/>");
        }
        if i == 0 && e.tuplet_start {
            notations.push_str("<tuplet type=\"start\"/>");
        }
        if i == 0 && e.tuplet_stop {
            notations.push_str("<tuplet type=\"stop\"/>");
        }
        if !notations.is_empty() {
            let _ = write!(out, "<notations>{notations}</notations>");
        }
        if i == 0 {
            for l in &e.lyrics {
                let syl = match l.syllabic {
                    Syllabic::Single => "single",
                    Syllabic::Begin => "begin",
                    Syllabic::Middle => "middle",
                    Syllabic::End => "end",
                };
                let _ = write!(
                    out,
                    "<lyric number=\"{}\"><syllabic>{syl}</syllabic><text>{}</text></lyric>",
                    l.verse,
                    esc(&l.text)
                );
            }
        }
        out.push_str("</note>");
    }
}

fn ottava_xml(shift: i32, stop: bool, staff: Option<usize>) -> String {
    let size = if shift.abs() >= 2 { 15 } else { 8 };
    // 8va: written an octave below what sounds → MusicXML type "down".
    let kind = if stop {
        "stop"
    } else if shift > 0 {
        "down"
    } else {
        "up"
    };
    let placement = if shift > 0 { "above" } else { "below" };
    let mut s = format!(
        "<direction placement=\"{placement}\"><direction-type><octave-shift type=\"{kind}\" size=\"{size}\" number=\"1\"/></direction-type>"
    );
    if let Some(st) = staff {
        let _ = write!(s, "<staff>{st}</staff>");
    }
    s.push_str("</direction>");
    s
}

fn write_measure(
    m: &Measure,
    number: usize,
    first: bool,
    part: &Part,
    part_index: usize,
    ottava: &mut [i32],
    out: &mut String,
) {
    let in_part = |s: usize| s >= part.first_staff && s < part.first_staff + part.staves;
    let staff_no = |s: usize| (part.staves > 1).then_some(s - part.first_staff + 1);
    let _ = write!(out, "<measure number=\"{number}\"");
    if m.implicit {
        out.push_str(" implicit=\"yes\"");
    }
    out.push('>');
    if m.new_page {
        out.push_str("<print new-page=\"yes\"/>");
    } else if m.new_system {
        out.push_str("<print new-system=\"yes\"/>");
    }
    if m.repeat_start || m.ending_start.is_some() {
        out.push_str("<barline location=\"left\">");
        if m.repeat_start {
            out.push_str("<bar-style>heavy-light</bar-style>");
        }
        if let Some(n) = &m.ending_start {
            let _ = write!(out, "<ending number=\"{}\" type=\"start\"/>", esc(n));
        }
        if m.repeat_start {
            out.push_str("<repeat direction=\"forward\"/>");
        }
        out.push_str("</barline>");
    }

    let clefs_at_zero: Vec<(usize, Clef)> = m
        .clefs
        .iter()
        .filter(|c| c.1 == 0 && in_part(c.0))
        .map(|c| (c.0, c.2))
        .collect();
    if first || m.key.is_some() || m.time.is_some() || !clefs_at_zero.is_empty() {
        out.push_str("<attributes>");
        if first {
            let _ = write!(out, "<divisions>{Q}</divisions>");
        }
        if let Some(k) = m.key {
            let _ = write!(out, "<key><fifths>{k}</fifths></key>");
        }
        if let Some((b, t)) = m.time {
            let _ = write!(
                out,
                "<time><beats>{b}</beats><beat-type>{t}</beat-type></time>"
            );
        }
        if first && part.staves > 1 {
            let _ = write!(out, "<staves>{}</staves>", part.staves);
        }
        for (s, c) in &clefs_at_zero {
            out.push_str(&clef_xml(s - part.first_staff + 1, *c));
        }
        out.push_str("</attributes>");
    }
    if let (Some(bpm), 0) = (m.tempo, part_index) {
        let bpm = (bpm * 100.0).round() / 100.0;
        let _ = write!(
            out,
            "<direction placement=\"above\"><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>{bpm}</per-minute></metronome></direction-type><sound tempo=\"{bpm}\"/></direction>"
        );
    }

    let mut voices: Vec<(usize, &super::recognize::Voice)> = Vec::new();
    let mut per_staff: Vec<usize> = vec![0; part.first_staff + part.staves];
    for v in m.voices.iter().filter(|v| in_part(v.staff)) {
        let local = per_staff[v.staff];
        per_staff[v.staff] += 1;
        let number = (v.staff - part.first_staff) * 4 + local + 1;
        voices.push((number, v));
    }
    voices.sort_by_key(|v| v.0);

    let mut harmonies: Vec<&super::recognize::Harmony> =
        m.harmonies.iter().filter(|h| in_part(h.staff)).collect();
    let mut first_of_staff: Vec<bool> = vec![true; part.first_staff + part.staves];
    let count = voices.len();
    for (vi, (number, v)) in voices.into_iter().enumerate() {
        let lead = first_of_staff[v.staff];
        first_of_staff[v.staff] = false;
        let mut pos = 0i64;
        for e in &v.events {
            if e.onset > pos {
                let _ = write!(
                    out,
                    "<forward><duration>{}</duration><voice>{number}</voice>",
                    e.onset - pos
                );
                if let Some(s) = staff_no(v.staff) {
                    let _ = write!(out, "<staff>{s}</staff>");
                }
                out.push_str("</forward>");
            }
            if vi == 0 {
                // Chord symbols due before this event ends, placed with an offset.
                let end = e.onset + e.dur;
                let due: Vec<_> = harmonies.iter().filter(|h| h.at < end).copied().collect();
                harmonies.retain(|h| h.at >= end);
                for h in due {
                    let st = staff_no(h.staff).unwrap_or(1);
                    out.push_str(&harmony_xml(&h.symbol, &h.chord, h.at - e.onset, st));
                }
            }
            if lead {
                for c in m
                    .clefs
                    .iter()
                    .filter(|c| c.0 == v.staff && c.1 > 0 && c.1 == e.onset)
                {
                    let _ = write!(
                        out,
                        "<attributes>{}</attributes>",
                        clef_xml(c.0 - part.first_staff + 1, c.2)
                    );
                }
                let cur = &mut ottava[v.staff];
                if e.ottava != *cur {
                    if *cur != 0 {
                        out.push_str(&ottava_xml(*cur, true, staff_no(v.staff)));
                    }
                    if e.ottava != 0 {
                        out.push_str(&ottava_xml(e.ottava, false, staff_no(v.staff)));
                    }
                    *cur = e.ottava;
                }
            }
            note_xml(e, number, staff_no(v.staff), out);
            pos = e.onset + e.dur;
        }
        if vi + 1 < count && pos > 0 {
            let _ = write!(out, "<backup><duration>{pos}</duration></backup>");
        }
    }
    for h in harmonies {
        let st = staff_no(h.staff).unwrap_or(1);
        out.push_str(&harmony_xml(&h.symbol, &h.chord, 0, st));
    }

    if m.repeat_end || m.bar != BarStyle::Regular || m.ending_stop.is_some() {
        out.push_str("<barline location=\"right\">");
        let style = if m.repeat_end || m.bar == BarStyle::Final {
            Some("light-heavy")
        } else if m.bar == BarStyle::Double {
            Some("light-light")
        } else {
            None
        };
        if let Some(s) = style {
            let _ = write!(out, "<bar-style>{s}</bar-style>");
        }
        if let Some((n, closed)) = &m.ending_stop {
            let _ = write!(
                out,
                "<ending number=\"{}\" type=\"{}\"/>",
                esc(n),
                if *closed { "stop" } else { "discontinue" }
            );
        }
        if m.repeat_end {
            out.push_str("<repeat direction=\"backward\"/>");
        }
        out.push_str("</barline>");
    }
    out.push_str("</measure>");
}

pub fn musicxml(score: &Score) -> String {
    let mut out = String::with_capacity(64 * 1024);
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n");
    out.push_str("<score-partwise version=\"4.0\">");
    if let Some(t) = &score.title {
        let _ = write!(out, "<work><work-title>{}</work-title></work>", esc(t));
    }
    out.push_str("<identification>");
    if let Some(c) = &score.composer {
        let _ = write!(out, "<creator type=\"composer\">{}</creator>", esc(c));
    }
    out.push_str("<encoding><software>Musiquinhas (importador vetorial)</software></encoding></identification>");
    out.push_str("<part-list>");
    for (i, p) in score.parts.iter().enumerate() {
        let _ = write!(
            out,
            "<score-part id=\"P{}\"><part-name>{}</part-name></score-part>",
            i + 1,
            esc(&p.name)
        );
    }
    out.push_str("</part-list>");
    let nstaves = score.parts.last().map_or(1, |p| p.first_staff + p.staves);
    for (pi, part) in score.parts.iter().enumerate() {
        let _ = write!(out, "<part id=\"P{}\">", pi + 1);
        let mut ottava = vec![0; nstaves];
        for (mi, m) in score.measures.iter().enumerate() {
            // A pickup is measure 0, as notation programs number it.
            let first_implicit = score.measures.first().is_some_and(|m| m.implicit);
            let number = if first_implicit { mi } else { mi + 1 };
            write_measure(m, number, mi == 0, part, pi, &mut ottava, &mut out);
        }
        out.push_str("</part>");
    }
    out.push_str("</score-partwise>\n");
    out
}
