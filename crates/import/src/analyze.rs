//! Structural summary of a MusicXML document, used by the OMR accuracy report and the
//! review screen ("what did the recognizer find?").

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::{ImportError, Result};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScoreSummary {
    pub parts: usize,
    /// Staves of the first part (2 for piano).
    pub staves: usize,
    /// Measures of the first part (a pickup counts as one).
    pub measures: usize,
    /// Distinct key signatures in order of appearance (circle-of-fifths value).
    pub keys: Vec<i32>,
    /// Time signatures in order of appearance, deduplicated consecutively ("4/4", "5/4"…).
    pub time_signatures: Vec<String>,
    /// Quarter-note BPMs from `<sound tempo>` in order of appearance.
    pub tempos: Vec<f64>,
    pub repeats: usize,
    pub endings: usize,
    pub tuplets: usize,
    pub chord_symbols: usize,
    pub lyrics: usize,
    pub notes: usize,
    pub octave_shifts: usize,
}

pub fn summarize(xml: &str) -> Result<ScoreSummary> {
    let mut r = Reader::from_str(xml);
    let mut s = ScoreSummary::default();
    let mut part_index = 0usize;
    let mut in_first_part = false;
    let mut path: Vec<Vec<u8>> = Vec::new();
    let mut beats = String::new();
    let mut beat_type = String::new();

    loop {
        let ev = r
            .read_event()
            .map_err(|e| ImportError::InvalidXml(e.to_string()))?;
        let (start, empty) = match &ev {
            Event::Start(e) => (Some(e.clone()), false),
            Event::Empty(e) => (Some(e.clone()), true),
            _ => (None, false),
        };
        if let Some(e) = start {
            let name = e.local_name().as_ref().to_vec();
            let attr = |k: &str| {
                e.try_get_attribute(k)
                    .ok()
                    .flatten()
                    .and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()))
            };
            match name.as_slice() {
                b"score-part" => s.parts += 1,
                b"part" => {
                    part_index += 1;
                    in_first_part = part_index == 1;
                }
                b"measure" if in_first_part => s.measures += 1,
                b"note" => s.notes += 1,
                b"repeat" if in_first_part => s.repeats += 1,
                b"ending" if in_first_part => {
                    if attr("type").as_deref() == Some("start") {
                        s.endings += 1;
                    }
                }
                b"tuplet" => {
                    if attr("type").as_deref() == Some("start") {
                        s.tuplets += 1;
                    }
                }
                b"harmony" => s.chord_symbols += 1,
                b"lyric" => s.lyrics += 1,
                b"octave-shift" => {
                    if attr("type").as_deref() != Some("stop") {
                        s.octave_shifts += 1;
                    }
                }
                b"sound" => {
                    if let Some(t) = attr("tempo").and_then(|t| t.parse::<f64>().ok()) {
                        if s.tempos.last() != Some(&t) {
                            s.tempos.push(t);
                        }
                    }
                }
                _ => {}
            }
            if !empty {
                path.push(name);
            }
            continue;
        }
        match ev {
            Event::Text(t) => {
                let text = t
                    .unescape()
                    .map_err(|e| ImportError::InvalidXml(e.to_string()))?;
                let text = text.trim();
                let leaf = path.last().map(Vec::as_slice);
                let parent = path.len().checked_sub(2).map(|i| path[i].as_slice());
                match (parent, leaf) {
                    (Some(b"key"), Some(b"fifths")) if in_first_part => {
                        if let Ok(k) = text.parse::<i32>() {
                            if s.keys.last() != Some(&k) {
                                s.keys.push(k);
                            }
                        }
                    }
                    (Some(b"time"), Some(b"beats")) => beats = text.to_owned(),
                    (Some(b"time"), Some(b"beat-type")) => beat_type = text.to_owned(),
                    (Some(b"attributes"), Some(b"staves")) if in_first_part => {
                        s.staves = s.staves.max(text.parse().unwrap_or(1));
                    }
                    _ => {}
                }
            }
            Event::End(e) => {
                if e.local_name().as_ref() == b"time" && in_first_part && !beats.is_empty() {
                    let sig = format!("{beats}/{beat_type}");
                    if s.time_signatures.last() != Some(&sig) {
                        s.time_signatures.push(sig);
                    }
                    beats.clear();
                    beat_type.clear();
                }
                if e.local_name().as_ref() == b"part" {
                    in_first_part = false;
                }
                path.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    s.staves = s.staves.max(usize::from(s.parts > 0));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarizes_generated_fixtures() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml");
        let ode = std::fs::read_to_string(format!("{dir}/ode-to-joy.musicxml")).unwrap();
        let s = summarize(&ode).unwrap();
        assert_eq!(s.parts, 2);
        assert_eq!(s.measures, 32);
        assert_eq!(s.keys, vec![0]);
        assert_eq!(s.time_signatures, vec!["4/4"]);
        assert_eq!(s.tempos, vec![100.0]);
        assert_eq!(s.repeats, 0);

        let tw = std::fs::read_to_string(format!("{dir}/twinkle-repeats.musicxml")).unwrap();
        let s = summarize(&tw).unwrap();
        assert_eq!(s.measures, 8);
        assert_eq!(s.repeats, 2);
        assert_eq!(s.endings, 2);
        assert_eq!(s.staves, 1);
    }
}
