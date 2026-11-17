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
    pub file_hash: String,
    pub musicxml: String,
    pub review_status: ReviewStatus,
}

/// A chord chart (chords over lyrics, no rhythm in the source).
/// Fleshed out in phase 3; defined now so storage has a stable shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordChart {
    pub meta: EntityMeta,
    pub title: String,
    pub key: Option<String>,
    pub bpm: u16,
    /// Time signature as (beats, beat unit), e.g. (4, 4).
    pub time_signature: (u8, u8),
    pub sections: Vec<ChordSection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordSection {
    pub name: Option<String>,
    pub lines: Vec<ChordLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordLine {
    pub lyrics: String,
    pub chords: Vec<PlacedChord>,
}

/// A chord anchored at a character offset of the lyric line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedChord {
    pub symbol: String,
    pub char_offset: usize,
    /// Duration in beats, defined by the user.
    pub beats: f32,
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
            review_status: ReviewStatus::NeedsReview,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"music_xml\""));
        assert!(json.contains("\"needs_review\""));
        let back: Score = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }
}
