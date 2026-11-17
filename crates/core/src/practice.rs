use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::entity::{EntityMeta, Id};

/// One practice session on a score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PracticeSession {
    pub meta: EntityMeta,
    pub score_id: Id,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    /// Tempo actually used, in quarter-note BPM.
    pub bpm: u16,
    pub instrument: String,
    /// Measure ranges (inclusive, 1-based) that were looped.
    pub repeated_ranges: Vec<(u32, u32)>,
    /// 0.0..=1.0, only when the microphone was used.
    pub accuracy: Option<f32>,
}

impl PracticeSession {
    pub fn duration_secs(&self) -> Option<i64> {
        self.ended_at
            .map(|end| (end - self.started_at).num_seconds().max(0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MilestoneKind {
    /// Reached the score's original tempo.
    ReachedOriginalTempo,
    /// Played start to finish without stopping.
    FullRunThrough,
    /// First session on a score.
    FirstSession,
}

/// Progress achievement. Motivation is milestone-based, never streak-based.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Milestone {
    pub meta: EntityMeta,
    pub score_id: Id,
    pub kind: MilestoneKind,
    pub achieved_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use uuid::Uuid;

    #[test]
    fn duration_is_none_while_running_and_never_negative() {
        let now = Utc::now();
        let mut s = PracticeSession {
            meta: EntityMeta::new_at(now),
            score_id: Uuid::now_v7(),
            started_at: now,
            ended_at: None,
            bpm: 80,
            instrument: "Piano".into(),
            repeated_ranges: vec![],
            accuracy: None,
        };
        assert_eq!(s.duration_secs(), None);
        s.ended_at = Some(now + Duration::minutes(15));
        assert_eq!(s.duration_secs(), Some(900));
        s.ended_at = Some(now - Duration::seconds(5));
        assert_eq!(s.duration_secs(), Some(0));
    }
}
