//! GitHub-style practice heatmap: daily minutes -> level 0 (none) ..= 4.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use musiquinhas_core::PracticeSession;

/// Minutes thresholds for levels 1..=4. Anything >= 1 minute is at least level 1.
pub const LEVEL_THRESHOLDS_MIN: [u32; 4] = [1, 15, 30, 60];

pub fn level_for_minutes(minutes: u32) -> u8 {
    LEVEL_THRESHOLDS_MIN
        .iter()
        .rposition(|t| minutes >= *t)
        .map_or(0, |i| i as u8 + 1)
}

/// Sums finished, non-deleted session minutes per local day.
/// `to_local_date` is injected so the domain stays timezone-agnostic.
pub fn minutes_per_day(
    sessions: &[PracticeSession],
    to_local_date: impl Fn(DateTime<Utc>) -> NaiveDate,
) -> BTreeMap<NaiveDate, u32> {
    let mut out = BTreeMap::new();
    for s in sessions.iter().filter(|s| !s.meta.is_deleted()) {
        if let Some(secs) = s.duration_secs() {
            *out.entry(to_local_date(s.started_at)).or_insert(0) += (secs / 60) as u32;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};
    use musiquinhas_core::EntityMeta;
    use uuid::Uuid;

    #[test]
    fn levels() {
        assert_eq!(level_for_minutes(0), 0);
        assert_eq!(level_for_minutes(1), 1);
        assert_eq!(level_for_minutes(14), 1);
        assert_eq!(level_for_minutes(15), 2);
        assert_eq!(level_for_minutes(45), 3);
        assert_eq!(level_for_minutes(600), 4);
    }

    #[test]
    fn aggregates_per_day_and_skips_deleted_and_running() {
        let d = Utc.with_ymd_and_hms(2026, 5, 10, 18, 0, 0).unwrap();
        let mk = |start: DateTime<Utc>, mins: Option<i64>| PracticeSession {
            meta: EntityMeta::new_at(start),
            score_id: Uuid::now_v7(),
            started_at: start,
            ended_at: mins.map(|m| start + Duration::minutes(m)),
            bpm: 90,
            instrument: "Piano".into(),
            repeated_ranges: vec![],
            accuracy: None,
            target_bpm: None,
            completed: false,
            measures: vec![],
            simulated: false,
        };
        let mut deleted = mk(d, Some(100));
        deleted.meta.soft_delete(d);
        let sessions = vec![
            mk(d, Some(20)),
            mk(d + Duration::hours(1), Some(25)),
            mk(d + Duration::days(1), None),
            deleted,
        ];
        let m = minutes_per_day(&sessions, |t| t.date_naive());
        assert_eq!(m.len(), 1);
        assert_eq!(m[&d.date_naive()], 45);
    }
}
