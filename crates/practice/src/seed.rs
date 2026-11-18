//! Deterministic simulated practice history, for developing and accepting the metrics
//! screen (phase 5). Sessions are marked `simulated` so they can be removed in one go.
//!
//! The history covers ~8 months: more practice on weekends, a two-week break (which the
//! metrics must not punish), tempo and accuracy improving over time, and two hard
//! passages per piece that stay weaker than the rest.

use chrono::{DateTime, Datelike, Duration, Utc, Weekday};
use musiquinhas_core::{EntityMeta, Id, MeasureResult, PracticeSession};

use crate::metrics::{local_date, PASSAGE_LEN};

/// A score to practice in the simulation.
#[derive(Debug, Clone)]
pub struct SeedScore {
    pub id: Id,
    pub title: String,
    /// Written tempo (quarter-note BPM).
    pub target_bpm: u16,
    pub measures: u32,
}

/// Days of history.
pub const DAYS: i64 = 240;
/// Days before `now` when the break starts, and how long it lasts.
const BREAK_START: i64 = 75;
const BREAK_DAYS: i64 = 14;
/// Days after picking up a piece until it is "learned" (tempo and accuracy at their best).
const LEARN_DAYS: f64 = 140.0;
/// Days between picking up one piece and the next.
const STAGGER_DAYS: i64 = 30;

/// xorshift64* — tiny, deterministic, good enough for test data.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in [0, 1).
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f()
    }
}

/// The two hard passages of a piece: (first measure, last measure), each inside one
/// passage group of [`PASSAGE_LEN`] measures.
pub fn hard_passages(measures: u32) -> [(u32, u32); 2] {
    let group = |frac: f64| {
        let m = ((f64::from(measures) * frac) as u32).max(1);
        (m - 1) / PASSAGE_LEN * PASSAGE_LEN + 1
    };
    let a = group(0.35);
    let b = group(0.7).max(a + PASSAGE_LEN);
    [(a + 1, a + 2), (b + 1, b + 3)]
}

/// Simulated sessions for `scores`, ending at `now`. Same `seed` → same history.
pub fn simulated_sessions(
    scores: &[SeedScore],
    now: DateTime<Utc>,
    offset_min: i32,
    seed: u64,
) -> Vec<PracticeSession> {
    let mut rng = Rng(seed.max(1));
    let mut out = Vec::new();
    if scores.is_empty() {
        return out;
    }
    for back in (0..DAYS).rev() {
        if (BREAK_START - BREAK_DAYS..BREAK_START).contains(&back) {
            continue;
        }
        let day = now - Duration::days(back);
        let weekend = matches!(
            local_date(day, offset_min).weekday(),
            Weekday::Sat | Weekday::Sun
        );
        if rng.f() > if weekend { 0.7 } else { 0.4 } {
            continue;
        }
        // Pieces are picked up one after another, a few weeks apart.
        let available: Vec<usize> = (0..scores.len())
            .filter(|&i| back <= DAYS - 1 - (i as i64) * STAGGER_DAYS)
            .collect();
        if available.is_empty() {
            continue;
        }
        let n_sessions = if rng.f() < 0.3 { 2 } else { 1 };
        // Evening practice, local time.
        let midnight = local_date(day, offset_min)
            .and_hms_opt(0, 0, 0)
            .unwrap_or_default()
            .and_utc()
            - Duration::minutes(i64::from(offset_min));
        let mut start = midnight + Duration::minutes(18 * 60 + rng.range(0.0, 150.0) as i64);
        for _ in 0..n_sessions {
            let i = available[(rng.next() % available.len() as u64) as usize];
            let sc = &scores[i];
            let since = (DAYS - 1 - (i as i64) * STAGGER_DAYS - back) as f64;
            let progress = (since / LEARN_DAYS).min(1.0);
            let mins = rng.range(6.0, if weekend { 75.0 } else { 40.0 }).round() as i64;
            let target = f64::from(sc.target_bpm);
            let bpm = (target * (0.6 + 0.42 * progress) + rng.range(-3.0, 3.0))
                .clamp(30.0, target * 1.05)
                .round() as u16;
            let mic = rng.f() < 0.8;
            let base_acc = (0.6 + 0.35 * progress + rng.range(-0.04, 0.04)).clamp(0.3, 0.98);
            let hard = hard_passages(sc.measures);
            // Hard passages improve too, more slowly than the rest.
            let hard_gap = 0.3 * (1.0 - 0.6 * progress);
            let measures: Vec<MeasureResult> = if mic {
                (1..=sc.measures)
                    .map(|m| {
                        let is_hard = hard.iter().any(|(a, b)| (*a..=*b).contains(&m));
                        let acc = (base_acc - if is_hard { hard_gap } else { 0.0 }
                            + rng.range(-0.05, 0.05))
                        .clamp(0.0, 1.0);
                        let judged = 4 + (rng.next() % 5) as u16;
                        MeasureResult {
                            measure: m,
                            judged,
                            right: (f64::from(judged) * acc).round() as u16,
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let accuracy = mic.then(|| {
                let (j, r) = measures.iter().fold((0u32, 0u32), |(j, r), m| {
                    (j + u32::from(m.judged), r + u32::from(m.right))
                });
                r as f32 / j.max(1) as f32
            });
            let ended = start + Duration::minutes(mins);
            if ended > now {
                break;
            }
            out.push(PracticeSession {
                meta: EntityMeta::new_at(ended),
                score_id: sc.id,
                started_at: start,
                ended_at: Some(ended),
                bpm,
                instrument: "Flauta (simulado)".into(),
                repeated_ranges: Vec::new(),
                accuracy,
                target_bpm: Some(sc.target_bpm),
                completed: progress > 0.45 && rng.f() < 0.45,
                measures,
                simulated: true,
            });
            start = ended + Duration::minutes(rng.range(20.0, 90.0) as i64);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::{overview, score_metrics};
    use chrono::TimeZone;
    use musiquinhas_core::MilestoneKind;
    use uuid::Uuid;

    fn scores() -> Vec<SeedScore> {
        [
            ("Bella Ciao", 120, 32),
            ("Asa Branca", 92, 24),
            ("Ode", 100, 16),
        ]
        .iter()
        .map(|(t, bpm, m)| SeedScore {
            id: Uuid::now_v7(),
            title: (*t).into(),
            target_bpm: *bpm,
            measures: *m,
        })
        .collect()
    }

    #[test]
    fn same_seed_same_history() {
        let sc = scores();
        let now = Utc.with_ymd_and_hms(2026, 11, 18, 22, 0, 0).unwrap();
        let a = simulated_sessions(&sc, now, -180, 7);
        let b = simulated_sessions(&sc, now, -180, 7);
        assert_eq!(a.len(), b.len());
        assert!(a
            .iter()
            .zip(&b)
            .all(|(x, y)| (x.started_at, x.bpm, x.accuracy) == (y.started_at, y.bpm, y.accuracy)));
        assert!(a.iter().all(|s| s.simulated && s.ended_at.unwrap() <= now));
    }

    /// Acceptance data for phase 5: every chart has something meaningful to show.
    #[test]
    fn seeded_history_feeds_every_metric() {
        let sc = scores();
        let now = Utc.with_ymd_and_hms(2026, 11, 18, 22, 0, 0).unwrap();
        let sessions = simulated_sessions(&sc, now, -180, 42);
        assert!(sessions.len() > 80, "{} sessions", sessions.len());

        let o = overview(&sessions, now, -180);
        let levels: std::collections::BTreeSet<u8> = o.days.iter().map(|d| d.level).collect();
        assert_eq!(levels, (1..=4).collect(), "all heat levels appear");
        // The break is a stretch without practice, and nothing counts it against the musician.
        let break_days = (BREAK_START - BREAK_DAYS..BREAK_START)
            .map(|b| local_date(now - Duration::days(b), -180))
            .collect::<Vec<_>>();
        assert!(o.days.iter().all(|d| !break_days.contains(&d.date)));
        assert!(o.weeks.iter().any(|w| w.minutes == 0));
        assert!(o.weeks.iter().filter(|w| w.minutes > 0).count() > 15);
        assert_eq!(o.totals.scores, 3);

        for s in &sc {
            let m = score_metrics(&sessions, s.id, -180);
            let first = m.first_bpm.unwrap();
            let best = m.best_bpm.unwrap();
            assert!(
                f64::from(first) < f64::from(s.target_bpm) * 0.7,
                "{}: starts slow",
                s.title
            );
            assert!(
                best >= s.target_bpm,
                "{}: reaches the written tempo",
                s.title
            );
            // The two weakest passages contain the simulated hard measures.
            let mut by_acc = m.passages.clone();
            by_acc.sort_by(|a, b| a.accuracy.total_cmp(&b.accuracy));
            for (a, _) in hard_passages(s.measures) {
                assert!(
                    by_acc[..2].iter().any(|p| (p.from..=p.to).contains(&a)),
                    "{}: hard measure {a} among the weakest passages {by_acc:?}",
                    s.title
                );
            }
            let kinds: Vec<_> = m.milestones.iter().map(|m| m.kind).collect();
            for k in [
                MilestoneKind::FirstSession,
                MilestoneKind::ReachedOriginalTempo,
                MilestoneKind::FullRunThrough,
                MilestoneKind::HighAccuracy,
            ] {
                assert!(kinds.contains(&k), "{}: {k:?}", s.title);
            }
        }
    }
}
