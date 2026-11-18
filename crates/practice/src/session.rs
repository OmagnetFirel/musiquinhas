//! Builds a [`PracticeSession`] record from a finished practice run.

use chrono::{DateTime, Utc};
use musiquinhas_core::{EntityMeta, Id, MeasureResult, PracticeSession};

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
    /// Written tempo of the score.
    pub target_bpm: Option<f64>,
    /// From the beginning to the end without stopping.
    pub completed: bool,
    pub measures: Vec<MeasureResult>,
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
        target_bpm: r.target_bpm.map(|b| b.round().clamp(1.0, 999.0) as u16),
        completed: r.completed,
        measures: r.measures.clone(),
        simulated: false,
    }
}

/// Per-measure results from the judged notes: `(measure, right pitch?)` per note.
pub fn measure_results(notes: impl IntoIterator<Item = (u32, bool)>) -> Vec<MeasureResult> {
    let mut out: Vec<MeasureResult> = Vec::new();
    for (measure, right) in notes {
        let i = match out.binary_search_by_key(&measure, |m| m.measure) {
            Ok(i) => i,
            Err(i) => {
                out.insert(
                    i,
                    MeasureResult {
                        measure,
                        judged: 0,
                        right: 0,
                    },
                );
                i
            }
        };
        out[i].judged = out[i].judged.saturating_add(1);
        out[i].right = out[i].right.saturating_add(u16::from(right));
    }
    out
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
            target_bpm: Some(96.0),
            completed: true,
            measures: measure_results([(2, true), (1, false), (2, false), (1, true), (1, true)]),
        });
        assert_eq!(s.bpm, 88);
        assert_eq!(s.duration_secs(), Some(600));
        assert_eq!(s.accuracy, Some(0.9));
        assert_eq!(s.target_bpm, Some(96));
        assert_eq!(
            s.measures,
            vec![
                MeasureResult {
                    measure: 1,
                    judged: 3,
                    right: 2
                },
                MeasureResult {
                    measure: 2,
                    judged: 2,
                    right: 1
                },
            ]
        );
    }
}
