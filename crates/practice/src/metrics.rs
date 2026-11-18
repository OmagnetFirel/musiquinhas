//! Metrics for the "Métricas" screen, computed from practice sessions: GitHub-style
//! heatmap, practice time per week and per score, tempo curve per piece, accuracy by
//! passage and progress milestones. Motivation is milestone-based: nothing here counts
//! consecutive days or penalizes days without practice.

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use musiquinhas_core::{Id, MilestoneKind, PracticeSession};
use serde::Serialize;

use crate::heatmap::level_for_minutes;

/// Weeks shown in the yearly heatmap (GitHub shows 53 columns).
pub const HEATMAP_WEEKS: i64 = 53;
/// Weeks shown in the "time per week" chart.
pub const RECENT_WEEKS: i64 = 26;
/// Measures grouped into one passage.
pub const PASSAGE_LEN: u32 = 4;
/// Accuracy by passage looks at this many recent microphone sessions.
pub const PASSAGE_SESSIONS: usize = 5;
/// Reaching 98% of the written tempo counts as the original tempo (rounding, rubato).
const TEMPO_REACHED: f64 = 0.98;
const HIGH_ACCURACY: f32 = 0.9;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    pub date: NaiveDate,
    pub minutes: u32,
    pub sessions: u32,
    /// 0 (no practice) ..= 4, see [`crate::heatmap::LEVEL_THRESHOLDS_MIN`].
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekTotal {
    /// Monday of the week.
    pub start: NaiveDate,
    pub minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreTotal {
    pub score_id: Id,
    pub minutes: u32,
    pub sessions: u32,
    pub last: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub minutes: u32,
    pub sessions: u32,
    pub days: u32,
    pub scores: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MilestoneView {
    pub score_id: Id,
    pub kind: MilestoneKind,
    pub date: NaiveDate,
    /// BPM for the tempo milestone, accuracy (0..1) for the accuracy one.
    pub value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub today: NaiveDate,
    /// First day of the heatmap (a Monday, [`HEATMAP_WEEKS`] weeks back).
    pub from: NaiveDate,
    /// Days with practice inside the heatmap range, oldest first.
    pub days: Vec<DayTotal>,
    /// The last [`RECENT_WEEKS`] weeks, including weeks without practice.
    pub weeks: Vec<WeekTotal>,
    /// Most practiced first.
    pub scores: Vec<ScoreTotal>,
    pub totals: Totals,
    /// Most recent first.
    pub milestones: Vec<MilestoneView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempoPoint {
    pub date: NaiveDate,
    /// Fastest tempo of the day (quarter-note BPM).
    pub bpm: u16,
    /// Notes right that day, when the microphone was used.
    pub accuracy: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Passage {
    /// First and last measure (written numbers).
    pub from: u32,
    pub to: u32,
    pub judged: u32,
    pub right: u32,
    pub accuracy: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreMetrics {
    pub score_id: Id,
    pub minutes: u32,
    pub sessions: u32,
    pub tempo: Vec<TempoPoint>,
    pub target_bpm: Option<u16>,
    pub first_bpm: Option<u16>,
    pub best_bpm: Option<u16>,
    /// Weakest passages are the ones to practice; in measure order.
    pub passages: Vec<Passage>,
    /// How many sessions the passages come from.
    pub passage_sessions: usize,
    pub milestones: Vec<MilestoneView>,
}

/// The local calendar day of an instant, for a fixed UTC offset in minutes (east positive).
pub fn local_date(t: DateTime<Utc>, offset_min: i32) -> NaiveDate {
    (t + Duration::minutes(i64::from(offset_min))).date_naive()
}

fn monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(i64::from(d.weekday().num_days_from_monday()))
}

fn minutes(s: &PracticeSession) -> u32 {
    s.duration_secs()
        .map_or(0, |x| u32::try_from(x / 60).unwrap_or(u32::MAX))
}

fn finished(sessions: &[PracticeSession]) -> impl Iterator<Item = &PracticeSession> {
    sessions
        .iter()
        .filter(|s| !s.meta.is_deleted() && s.ended_at.is_some())
}

pub fn overview(sessions: &[PracticeSession], now: DateTime<Utc>, offset_min: i32) -> Overview {
    let today = local_date(now, offset_min);
    let from = monday(today) - Duration::weeks(HEATMAP_WEEKS - 1);
    let weeks_from = monday(today) - Duration::weeks(RECENT_WEEKS - 1);

    let mut days: BTreeMap<NaiveDate, (u32, u32)> = BTreeMap::new();
    let mut weeks: BTreeMap<NaiveDate, u32> = (0..RECENT_WEEKS)
        .map(|i| (weeks_from + Duration::weeks(i), 0))
        .collect();
    let mut scores: BTreeMap<Id, ScoreTotal> = BTreeMap::new();
    let mut totals = Totals {
        minutes: 0,
        sessions: 0,
        days: 0,
        scores: 0,
    };
    let mut all_days = std::collections::BTreeSet::new();

    for s in finished(sessions) {
        let d = local_date(s.started_at, offset_min);
        let m = minutes(s);
        totals.minutes += m;
        totals.sessions += 1;
        all_days.insert(d);
        if d >= from && d <= today {
            let e = days.entry(d).or_default();
            e.0 += m;
            e.1 += 1;
        }
        if let Some(w) = weeks.get_mut(&monday(d)) {
            *w += m;
        }
        let t = scores.entry(s.score_id).or_insert(ScoreTotal {
            score_id: s.score_id,
            minutes: 0,
            sessions: 0,
            last: d,
        });
        t.minutes += m;
        t.sessions += 1;
        t.last = t.last.max(d);
    }
    totals.days = all_days.len() as u32;
    totals.scores = scores.len() as u32;

    let mut scores: Vec<ScoreTotal> = scores.into_values().collect();
    scores.sort_by(|a, b| b.minutes.cmp(&a.minutes).then(b.last.cmp(&a.last)));
    let mut milestones = derive_milestones(sessions, offset_min);
    milestones.sort_by_key(|m| std::cmp::Reverse(m.date));

    Overview {
        today,
        from,
        days: days
            .into_iter()
            .map(|(date, (minutes, sessions))| DayTotal {
                date,
                minutes,
                sessions,
                level: level_for_minutes(minutes),
            })
            .collect(),
        weeks: weeks
            .into_iter()
            .map(|(start, minutes)| WeekTotal { start, minutes })
            .collect(),
        scores,
        totals,
        milestones,
    }
}

/// First achievements per score, in chronological order.
pub fn derive_milestones(sessions: &[PracticeSession], offset_min: i32) -> Vec<MilestoneView> {
    let mut ordered: Vec<&PracticeSession> = finished(sessions).collect();
    ordered.sort_by_key(|s| s.started_at);
    let mut seen: std::collections::HashSet<(Id, MilestoneKind)> = Default::default();
    let mut out = Vec::new();
    for s in ordered {
        let date = local_date(s.started_at, offset_min);
        let mut hit = |kind, value| {
            if seen.insert((s.score_id, kind)) {
                out.push(MilestoneView {
                    score_id: s.score_id,
                    kind,
                    date,
                    value,
                });
            }
        };
        hit(MilestoneKind::FirstSession, None);
        if let Some(t) = s.target_bpm {
            if f64::from(s.bpm) >= f64::from(t) * TEMPO_REACHED {
                hit(MilestoneKind::ReachedOriginalTempo, Some(f64::from(s.bpm)));
            }
        }
        if s.completed {
            hit(MilestoneKind::FullRunThrough, None);
        }
        if let Some(a) = s.accuracy.filter(|a| *a >= HIGH_ACCURACY) {
            hit(MilestoneKind::HighAccuracy, Some(f64::from(a)));
        }
    }
    out
}

pub fn score_metrics(sessions: &[PracticeSession], score: Id, offset_min: i32) -> ScoreMetrics {
    let mut own: Vec<&PracticeSession> =
        finished(sessions).filter(|s| s.score_id == score).collect();
    own.sort_by_key(|s| s.started_at);

    // Tempo curve: fastest tempo of each day, with that day's weighted accuracy.
    let mut per_day: BTreeMap<NaiveDate, (u16, f64, f64)> = BTreeMap::new();
    for s in &own {
        let e = per_day
            .entry(local_date(s.started_at, offset_min))
            .or_insert((0, 0.0, 0.0));
        e.0 = e.0.max(s.bpm);
        if let Some(a) = s.accuracy {
            let w = f64::from(minutes(s).max(1));
            e.1 += f64::from(a) * w;
            e.2 += w;
        }
    }
    let tempo: Vec<TempoPoint> = per_day
        .into_iter()
        .map(|(date, (bpm, acc, w))| TempoPoint {
            date,
            bpm,
            accuracy: (w > 0.0).then(|| (acc / w) as f32),
        })
        .collect();

    // Accuracy by passage over the most recent microphone sessions.
    let recent: Vec<&&PracticeSession> = own
        .iter()
        .rev()
        .filter(|s| !s.measures.is_empty())
        .take(PASSAGE_SESSIONS)
        .collect();
    let mut groups: BTreeMap<u32, (u32, u32, u32)> = BTreeMap::new();
    for s in &recent {
        for m in &s.measures {
            let n = m.measure.max(1);
            let start = (n - 1) / PASSAGE_LEN * PASSAGE_LEN + 1;
            let g = groups.entry(start).or_insert((n, 0, 0));
            g.0 = g.0.max(n);
            g.1 += u32::from(m.judged);
            g.2 += u32::from(m.right);
        }
    }
    let passages = groups
        .into_iter()
        .filter(|(_, (_, judged, _))| *judged > 0)
        .map(|(from, (to, judged, right))| Passage {
            from,
            to,
            judged,
            right,
            accuracy: right as f32 / judged as f32,
        })
        .collect();

    let own_sessions: Vec<PracticeSession> = own.iter().map(|s| (*s).clone()).collect();
    ScoreMetrics {
        score_id: score,
        minutes: own.iter().map(|s| minutes(s)).sum(),
        sessions: own.len() as u32,
        target_bpm: own.iter().rev().find_map(|s| s.target_bpm),
        first_bpm: tempo.first().map(|p| p.bpm),
        best_bpm: tempo.iter().map(|p| p.bpm).max(),
        tempo,
        passages,
        passage_sessions: recent.len(),
        milestones: derive_milestones(&own_sessions, offset_min),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use musiquinhas_core::{EntityMeta, MeasureResult};
    use uuid::Uuid;

    fn session(score: Id, start: DateTime<Utc>, mins: i64, bpm: u16) -> PracticeSession {
        PracticeSession {
            meta: EntityMeta::new_at(start),
            score_id: score,
            started_at: start,
            ended_at: Some(start + Duration::minutes(mins)),
            bpm,
            instrument: "Flauta".into(),
            repeated_ranges: vec![],
            accuracy: None,
            target_bpm: Some(100),
            completed: false,
            measures: vec![],
            simulated: false,
        }
    }

    #[test]
    fn local_dates_follow_the_offset() {
        // 01:30 UTC is still the previous evening in Brazil (UTC−3).
        let t = Utc.with_ymd_and_hms(2026, 11, 18, 1, 30, 0).unwrap();
        assert_eq!(
            local_date(t, -180),
            NaiveDate::from_ymd_opt(2026, 11, 17).unwrap()
        );
        assert_eq!(
            local_date(t, 0),
            NaiveDate::from_ymd_opt(2026, 11, 18).unwrap()
        );
    }

    #[test]
    fn overview_sums_days_weeks_and_scores() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let now = Utc.with_ymd_and_hms(2026, 11, 18, 20, 0, 0).unwrap(); // a Wednesday
        let sessions = vec![
            session(a, now - Duration::days(1), 20, 70),
            session(a, now - Duration::days(1) + Duration::hours(1), 25, 72),
            session(b, now - Duration::days(9), 70, 90),
            // Out of the heatmap range but still in the totals.
            session(b, now - Duration::days(500), 10, 60),
        ];
        let o = overview(&sessions, now, 0);
        assert_eq!(o.from.weekday(), chrono::Weekday::Mon);
        assert_eq!(o.days.len(), 2);
        assert_eq!(
            (o.days[1].minutes, o.days[1].sessions, o.days[1].level),
            (45, 2, 3)
        );
        assert_eq!(o.days[0].level, 4);
        assert_eq!(o.weeks.len(), RECENT_WEEKS as usize);
        assert_eq!(o.weeks.last().unwrap().minutes, 45);
        assert_eq!(o.weeks[o.weeks.len() - 2].minutes, 70);
        assert_eq!(o.totals.minutes, 125);
        assert_eq!(
            (o.totals.days, o.totals.scores, o.totals.sessions),
            (3, 2, 4)
        );
        assert_eq!(o.scores[0].score_id, b);
    }

    #[test]
    fn milestones_are_first_achievements() {
        let a = Uuid::now_v7();
        let t = Utc.with_ymd_and_hms(2026, 6, 1, 18, 0, 0).unwrap();
        let mut s1 = session(a, t, 15, 80);
        s1.accuracy = Some(0.7);
        let mut s2 = session(a, t + Duration::days(3), 15, 98); // 98% of 100
        s2.accuracy = Some(0.92);
        let mut s3 = session(a, t + Duration::days(5), 15, 101);
        s3.completed = true;
        let m = derive_milestones(&[s3, s1, s2], 0);
        let kinds: Vec<_> = m.iter().map(|m| (m.kind, m.date.day())).collect();
        assert_eq!(
            kinds,
            vec![
                (MilestoneKind::FirstSession, 1),
                (MilestoneKind::ReachedOriginalTempo, 4),
                (MilestoneKind::HighAccuracy, 4),
                (MilestoneKind::FullRunThrough, 6),
            ]
        );
        assert_eq!(m[1].value, Some(98.0));
    }

    #[test]
    fn passages_group_measures_from_recent_sessions() {
        let a = Uuid::now_v7();
        let t = Utc.with_ymd_and_hms(2026, 6, 1, 18, 0, 0).unwrap();
        let mr = |measure, judged, right| MeasureResult {
            measure,
            judged,
            right,
        };
        let mut old = session(a, t, 15, 80);
        old.measures = vec![mr(1, 10, 0)]; // pushed out by the 5 newer ones
        let mut sessions = vec![old];
        for i in 1..=5 {
            let mut s = session(a, t + Duration::days(i), 15, 80);
            s.measures = vec![mr(0, 2, 2), mr(3, 4, 4), mr(5, 4, 1), mr(6, 4, 3)];
            sessions.push(s);
        }
        let m = score_metrics(&sessions, a, 0);
        assert_eq!(m.passage_sessions, 5);
        assert_eq!(
            m.passages,
            vec![
                Passage {
                    from: 1,
                    to: 3,
                    judged: 30,
                    right: 30,
                    accuracy: 1.0
                },
                Passage {
                    from: 5,
                    to: 6,
                    judged: 40,
                    right: 20,
                    accuracy: 0.5
                },
            ]
        );
        assert_eq!(
            (m.first_bpm, m.best_bpm, m.target_bpm),
            (Some(80), Some(80), Some(100))
        );
        assert_eq!(m.tempo.len(), 6);
    }
}
