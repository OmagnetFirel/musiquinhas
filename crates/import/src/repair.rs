//! Fixes for systematic OMR mistakes in MusicXML (docs/adr/0022).
//!
//! Audiveris sometimes misses the time signature (jazz fonts, compound meters). Without
//! it, playback, metronome and count-in fall back to 4/4. A missed `x/8` signature also
//! tends to leave its "8" glued to the treble clef as an octave-down mark, with every
//! pitch written an octave low to match. Both are repaired here from the notes themselves.

use quick_xml::events::Event;
use quick_xml::Reader;

/// What [`repair_omr`] changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Repairs {
    /// Time signature added because none was recognized: (beats, beat type).
    pub time: Option<(u32, u32)>,
    /// An octave-down mark on a treble clef was removed (it was the "8" of `x/8`).
    pub clef_octave: bool,
}

impl Repairs {
    pub fn any(&self) -> bool {
        self.time.is_some() || self.clef_octave
    }
}

#[derive(Default)]
struct Scan {
    has_time: bool,
    /// Byte offset where a `<time>` goes in each part's first measure, and whether it
    /// must be wrapped in a new `<attributes>`.
    time_at: Vec<(usize, bool)>,
    /// Byte range of each `<clef-octave-change>-1</…>` on a G clef in a first measure,
    /// with the index of its part.
    clef_octave: Vec<(usize, usize, usize)>,
    /// Every pitch octave: (part index, byte range of the text, value).
    octaves: Vec<(usize, usize, usize, i32)>,
    /// Length of every measure in eighth notes.
    lengths: Vec<f64>,
    /// Sizes of eighth-note beam groups.
    beam_groups: Vec<u32>,
}

fn scan(xml: &str) -> Option<Scan> {
    let mut r = Reader::from_str(xml);
    let mut s = Scan::default();
    let mut path: Vec<String> = Vec::new();
    let mut measure_index = 0usize;
    let mut part = 0usize;
    let mut text_span = (0usize, 0usize);
    let mut divisions = 1.0f64;
    let (mut pos, mut max) = (0.0f64, 0.0f64);
    // Current note.
    let (mut chord, mut duration, mut eighth) = (false, 0.0f64, false);
    let mut beam: Option<String> = None;
    let mut group = 0u32;
    // First measure bookkeeping.
    let mut attrs_seen = false;
    let mut insert: Option<usize> = None;
    let mut measure_start = 0usize;
    let mut clef_g = false;
    let mut octave_start = 0usize;
    let mut text = String::new();

    loop {
        let before = r.buffer_position() as usize;
        let ev = r.read_event().ok()?;
        let after = r.buffer_position() as usize;
        match ev {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                match name.as_str() {
                    "part" => {
                        measure_index = 0;
                        part += 1;
                    }
                    "measure" => {
                        measure_index += 1;
                        pos = 0.0;
                        max = 0.0;
                        measure_start = after;
                        attrs_seen = false;
                        insert = None;
                    }
                    "note" => {
                        chord = false;
                        duration = 0.0;
                        eighth = false;
                        beam = None;
                    }
                    "time" => s.has_time = true,
                    "clef" => clef_g = false,
                    "clef-octave-change" => octave_start = before,
                    "attributes" if measure_index == 1 && !attrs_seen => {
                        attrs_seen = true;
                        insert = Some(after);
                    }
                    "beam" => {
                        let first = e
                            .try_get_attribute("number")
                            .ok()
                            .flatten()
                            .is_none_or(|a| a.value.as_ref() == b"1");
                        beam = first.then(String::new);
                    }
                    _ => {}
                }
                path.push(name);
                text.clear();
            }
            Event::Empty(e) => match e.local_name().as_ref() {
                b"chord" => chord = true,
                b"time" => s.has_time = true,
                _ => {}
            },
            Event::Text(t) => {
                if text.is_empty() {
                    text_span = (before, after);
                }
                text.push_str(&t.unescape().ok()?);
            }
            Event::End(_) => {
                let name = path.pop()?;
                let parent = path.last().map(String::as_str);
                let value = text.trim();
                match (name.as_str(), parent) {
                    ("divisions", _) => {
                        divisions = value.parse().unwrap_or(divisions).max(1.0);
                        // `<time>` goes after `<divisions>` and `<key>` (schema order).
                        if measure_index == 1 && insert.is_some() {
                            insert = Some(after);
                        }
                    }
                    ("duration", Some("note")) => duration = value.parse().unwrap_or(0.0),
                    ("duration", Some("backup")) => {
                        pos -= value.parse::<f64>().unwrap_or(0.0) / divisions;
                    }
                    ("duration", Some("forward")) => {
                        pos += value.parse::<f64>().unwrap_or(0.0) / divisions;
                        max = max.max(pos);
                    }
                    ("type", Some("note")) => eighth = value == "eighth",
                    ("beam", _) => {
                        if beam.is_some() {
                            beam = Some(value.to_owned());
                        }
                    }
                    ("note", _) => {
                        if !chord {
                            pos += duration / divisions;
                            max = max.max(pos);
                        }
                        if eighth && !chord {
                            match beam.as_deref() {
                                Some("begin") => group = 1,
                                Some("continue") => group += 1,
                                Some("end") => {
                                    s.beam_groups.push(group + 1);
                                    group = 0;
                                }
                                _ => {}
                            }
                        }
                    }
                    ("sign", Some("clef")) => clef_g = value == "G",
                    ("octave", Some("pitch")) => {
                        if let Ok(o) = value.parse() {
                            s.octaves.push((part, text_span.0, text_span.1, o));
                        }
                    }
                    ("clef-octave-change", _) => {
                        if measure_index == 1 && clef_g && value == "-1" {
                            s.clef_octave.push((part, octave_start, after));
                        }
                    }
                    ("key", Some("attributes")) if measure_index == 1 => {
                        if insert.is_some() {
                            insert = Some(after);
                        }
                    }
                    ("measure", _) => {
                        if measure_index == 1 {
                            s.time_at.push(match insert {
                                Some(at) => (at, false),
                                None => (measure_start, true),
                            });
                        }
                        // Quarter notes → eighth notes.
                        s.lengths.push(max * 2.0);
                    }
                    _ => {}
                }
                text.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Some(s)
}

/// The meter that best fits the measures: compound (`x/8`) when the eighths are beamed
/// in threes or the clef carried a stray "8", simple (`x/4`) otherwise.
fn infer_time(s: &Scan, compound_hint: bool) -> Option<(u32, u32)> {
    let mut lengths: Vec<f64> = s.lengths.iter().copied().filter(|l| *l > 0.0).collect();
    if lengths.len() < 2 {
        return None;
    }
    lengths.sort_by(f64::total_cmp);
    let median = lengths[lengths.len() / 2];
    let threes = s.beam_groups.iter().filter(|g| **g == 3).count();
    let compound =
        compound_hint || (s.beam_groups.len() >= 3 && threes * 10 >= s.beam_groups.len() * 6);
    let candidates: &[(u32, u32, f64)] = if compound {
        &[(6, 8, 6.0), (9, 8, 9.0), (12, 8, 12.0)]
    } else {
        &[(2, 4, 4.0), (3, 4, 6.0), (4, 4, 8.0)]
    };
    candidates
        .iter()
        .min_by(|a, b| (a.2 - median).abs().total_cmp(&(b.2 - median).abs()))
        .map(|&(n, d, _)| (n, d))
}

/// Repairs a MusicXML file produced by OMR. Files that already have a time signature
/// are returned unchanged.
pub fn repair_omr(xml: &str) -> (String, Repairs) {
    let Some(s) = scan(xml) else {
        return (xml.to_owned(), Repairs::default());
    };
    if s.has_time {
        return (xml.to_owned(), Repairs::default());
    }
    let clef_octave = !s.clef_octave.is_empty();
    let Some((beats, beat_type)) = infer_time(&s, clef_octave) else {
        return (xml.to_owned(), Repairs::default());
    };
    let time = format!("<time><beats>{beats}</beats><beat-type>{beat_type}</beat-type></time>");
    // (offset, removed bytes, inserted text), applied back to front.
    let mut edits: Vec<(usize, usize, String)> = s
        .time_at
        .iter()
        .map(|&(at, wrap)| {
            let t = if wrap {
                format!("<attributes>{time}</attributes>")
            } else {
                time.clone()
            };
            (at, 0, t)
        })
        .collect();
    for &(part, a, b) in &s.clef_octave {
        edits.push((a, b - a, String::new()));
        // Pitches were written for the octave-down clef: lift them back.
        edits.extend(
            s.octaves
                .iter()
                .filter(|o| o.0 == part)
                .map(|&(_, a, b, o)| (a, b - a, (o + 1).to_string())),
        );
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = xml.to_owned();
    for (at, len, text) in edits {
        out.replace_range(at..at + len, &text);
    }
    (
        out,
        Repairs {
            time: Some((beats, beat_type)),
            clef_octave,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(attrs: &str, measures: &[&str]) -> String {
        let mut m = String::new();
        for (i, body) in measures.iter().enumerate() {
            let a = if i == 0 { attrs } else { "" };
            m.push_str(&format!(
                "<measure number=\"{}\">{a}{body}</measure>",
                i + 1
            ));
        }
        format!("<score-partwise><part-list/><part id=\"P1\">{m}</part></score-partwise>")
    }

    fn note(dur: u32, beam: Option<&str>) -> String {
        let b = beam.map_or(String::new(), |b| format!("<beam number=\"1\">{b}</beam>"));
        let t = if dur == 1 { "eighth" } else { "quarter" };
        format!("<note><pitch><step>E</step><octave>4</octave></pitch><duration>{dur}</duration><type>{t}</type>{b}</note>")
    }

    fn triplet_bar() -> String {
        // Four groups of three beamed eighths: 12/8.
        let mut s = String::new();
        for _ in 0..4 {
            s += &note(1, Some("begin"));
            s += &note(1, Some("continue"));
            s += &note(1, Some("end"));
        }
        s
    }

    const G8VB: &str = "<attributes><divisions>2</divisions><key><fifths>1</fifths></key><clef><sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change></clef></attributes>";

    #[test]
    fn restores_a_missed_compound_meter_and_the_clef() {
        let bar = triplet_bar();
        // One measure a bit too long, as OMR leaves them.
        let long = format!("{bar}{}", note(1, None));
        let xml = score(G8VB, &[&bar, &long, &bar]);
        let (out, r) = repair_omr(&xml);
        assert_eq!(r.time, Some((12, 8)));
        assert!(r.clef_octave);
        assert!(out.contains("</key><time><beats>12</beats><beat-type>8</beat-type></time><clef>"));
        assert!(!out.contains("clef-octave-change"));
        // Notes written an octave low for the "8vb" clef are lifted back.
        assert!(out.contains("<octave>5</octave>"));
        assert!(!out.contains("<octave>4</octave>"));
        // Still well-formed: the metadata reader accepts it.
        assert!(scan(&out).unwrap().has_time);
    }

    #[test]
    fn infers_simple_meters_and_wraps_attributes_when_missing() {
        // No <divisions>: one division per quarter note.
        let bar = format!("{}{}{}", note(1, None), note(1, None), note(1, None));
        let xml = score("", &[&bar, &bar, &bar]);
        let (out, r) = repair_omr(&xml);
        assert_eq!(r.time, Some((3, 4)));
        assert!(!r.clef_octave);
        assert!(out.contains(
            "<measure number=\"1\"><attributes><time><beats>3</beats><beat-type>4</beat-type></time></attributes>"
        ));
    }

    #[test]
    fn leaves_scores_with_a_time_signature_alone() {
        let attrs = "<attributes><divisions>2</divisions><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change></clef></attributes>";
        let bar = format!("{}{}", note(4, None), note(4, None));
        let xml = score(attrs, &[&bar, &bar]);
        let (out, r) = repair_omr(&xml);
        assert_eq!(out, xml);
        assert!(!r.any());
    }
}
