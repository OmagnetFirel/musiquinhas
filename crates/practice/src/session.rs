//! Builds a [`PracticeSession`] record from a finished practice run.

use chrono::{DateTime, Utc};
use musiquinhas_core::{EntityMeta, Id, PracticeSession};

use crate::follow::Stats;

pub struct RunSummary {
    pub score_id: Id,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    /// Average quarter-note BPM actually played.
    pub bpm: f64,
    pub instrument: String,
    pub loops: Vec<(u32, u32)>,
    /// `None` when the microphone was not used.
    pub stats: Option<Stats>,
}

pub fn to_session(r: &RunSummary) -> PracticeSession {
    PracticeSession {
        meta: EntityMeta::new_at(r.ended_at),
        score_id: r.score_id,
        started_at: r.started_at,
        ended_at: Some(r.ended_at),
        bpm: r.bpm.round().clamp(1.0, 999.0) as u16,
        instrument: r.instrument.clone(),
        repeated_ranges: r.loops.clone(),
        accuracy: r
            .stats
            .as_ref()
            .filter(|s| s.judged > 0)
            .map(|s| s.accuracy),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn session_from_run() {
        let now = Utc::now();
        let s = to_session(&RunSummary {
            score_id: EntityMeta::new_at(now).id,
            started_at: now - Duration::minutes(10),
            ended_at: now,
            bpm: 87.6,
            instrument: "Flauta".into(),
            loops: vec![(5, 8)],
            stats: Some(Stats {
                judged: 10,
                accuracy: 0.9,
                ..Stats::default()
            }),
        });
        assert_eq!(s.bpm, 88);
        assert_eq!(s.duration_secs(), Some(600));
        assert_eq!(s.accuracy, Some(0.9));
    }
}
