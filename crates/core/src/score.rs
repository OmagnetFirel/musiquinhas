use serde::{Deserialize, Serialize};

use crate::entity::EntityMeta;

/// Where a score came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreSource {
    Pdf,
    MusicXml,
    ChordChart,
}

/// Human review state after import (OMR is never trusted blindly).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    NeedsReview,
    Reviewed,
}

/// A notated score, stored as normalized MusicXML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub meta: EntityMeta,
    pub title: String,
    pub composer: Option<String>,
    pub source: ScoreSource,
    /// SHA-256 (hex) of the original imported file, used for de-duplication.
    /// For a page/region of a PDF it also encodes the selection (see [`Origin::dedup_key`]).
    pub file_hash: String,
    /// MusicXML as imported (or as produced by OMR). Never modified by review.
    pub musicxml: String,
    /// Reviewed/corrected version (MEI). When present it is what the player uses.
    pub mei: Option<String>,
    /// Where the score came from, for PDF imports (side-by-side review).
    pub origin: Option<Origin>,
    pub review_status: ReviewStatus,
}

impl Score {
    /// The notation the player and editor should load.
    pub fn current_notation(&self) -> &str {
        self.mei.as_deref().unwrap_or(&self.musicxml)
    }
}

/// The original document behind an imported score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    /// File name of the stored copy, relative to the app's `originals/` folder.
    pub file: String,
    pub page_count: u32,
    /// 0-based page when only one page (or a region of it) was recognized.
    pub page: Option<u32>,
    /// Page-relative crop `[x, y, w, h]` in 0..1, when a region was recognized.
    pub region: Option<[f32; 4]>,
}

impl Origin {
    /// Suffix that makes two different selections of the same PDF distinct scores.
    pub fn dedup_key(file_hash: &str, page: Option<u32>, region: Option<[f32; 4]>) -> String {
        match (page, region) {
            (None, _) => file_hash.to_owned(),
            (Some(p), None) => format!("{file_hash}#p{p}"),
            (Some(p), Some([x, y, w, h])) => {
                format!("{file_hash}#p{p}@{x:.3},{y:.3},{w:.3},{h:.3}")
            }
        }
    }
}

/// A chord chart (chords over lyrics, no rhythm in the source). The user defines tempo,
/// meter and each chord's length; the app plays an accompaniment pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordChart {
    pub meta: EntityMeta,
    pub title: String,
    pub composer: Option<String>,
    /// Key as a chord symbol of the tonic (`C`, `Am`), used for harmonic functions.
    pub key: Option<String>,
    pub bpm: u16,
    /// Time signature as (beats, beat unit), e.g. (4, 4).
    pub time_signature: (u8, u8),
    /// Accompaniment pattern id (`block`, `arpeggio`, `strum`, `baiao`).
    pub pattern: String,
    /// GM program of the accompaniment instrument.
    pub program: u8,
    pub file_hash: String,
    pub origin: Option<Origin>,
    pub review_status: ReviewStatus,
    pub sections: Vec<ChordSection>,
}

impl ChordChart {
    /// All chords in playing order.
    pub fn chords(&self) -> impl Iterator<Item = &PlacedChord> {
        self.sections
            .iter()
            .flat_map(|s| s.lines.iter())
            .flat_map(|l| l.chords.iter())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordSection {
    pub name: Option<String>,
    pub lines: Vec<ChordLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordLine {
    /// Lyrics as laid out in the source (monospaced columns), chords anchor to them.
    pub lyrics: String,
    pub chords: Vec<PlacedChord>,
}

/// A chord anchored at a character offset of the lyric line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedChord {
    /// Normalized symbol (or the raw text when it could not be understood).
    pub symbol: String,
    pub char_offset: usize,
    /// Duration in beats, defined by the user.
    pub beats: f32,
    /// True when OCR text could not be parsed as a chord (shown for review).
    #[serde(default)]
    pub unknown: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn score_roundtrips_through_json_with_snake_case_enums() {
        let s = Score {
            meta: EntityMeta::new_at(Utc::now()),
            title: "Teste".into(),
            composer: None,
            source: ScoreSource::MusicXml,
            file_hash: "abc".into(),
            musicxml: "<score-partwise/>".into(),
            mei: None,
            origin: Some(Origin {
                file: "abc.pdf".into(),
                page_count: 72,
                page: Some(4),
                region: Some([0.1, 0.2, 0.8, 0.3]),
            }),
            review_status: ReviewStatus::NeedsReview,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"music_xml\""));
        assert!(json.contains("\"needs_review\""));
        let back: Score = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }
}
