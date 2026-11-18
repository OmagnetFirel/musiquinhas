//! Practice sessions (table from migration v1).

use std::sync::Mutex;

use chrono::{DateTime, SecondsFormat, Utc};
use musiquinhas_core::{EntityMeta, Id, PracticeSession};
use rusqlite::{params, Connection};

use crate::{Result, StorageError};

pub trait PracticeRepository {
    fn insert(&self, s: &PracticeSession) -> Result<()>;
    /// Non-deleted sessions, oldest first (optionally for one score).
    fn list(&self, score: Option<Id>) -> Result<Vec<PracticeSession>>;
}

pub struct SqlitePracticeRepository {
    conn: Mutex<Connection>,
}

impl SqlitePracticeRepository {
    pub fn new(conn: Connection) -> Self {
        Self {
            conn: Mutex::new(conn),
        }
    }
}

fn ts(d: DateTime<Utc>) -> String {
    d.to_rfc3339_opts(SecondsFormat::Nanos, true)
}

fn parse(s: &str, column: &'static str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|_| StorageError::InvalidValue {
            column,
            value: s.to_owned(),
        })
}

type Row = (
    String,
    String,
    String,
    Option<String>,
    String,
    String,
    Option<String>,
    i64,
    String,
    String,
    Option<f64>,
);

impl PracticeRepository for SqlitePracticeRepository {
    fn insert(&self, s: &PracticeSession) -> Result<()> {
        let ranges = serde_json::to_string(&s.repeated_ranges).unwrap_or_else(|_| "[]".into());
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        conn.execute(
            "INSERT INTO practice_sessions (id, created_at, updated_at, deleted_at, score_id, \
             started_at, ended_at, bpm, instrument, repeated_ranges, accuracy) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                s.meta.id.to_string(),
                ts(s.meta.created_at),
                ts(s.meta.updated_at),
                s.meta.deleted_at.map(ts),
                s.score_id.to_string(),
                ts(s.started_at),
                s.ended_at.map(ts),
                i64::from(s.bpm),
                s.instrument,
                ranges,
                s.accuracy.map(f64::from),
            ],
        )?;
        Ok(())
    }

    fn list(&self, score: Option<Id>) -> Result<Vec<PracticeSession>> {
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let sql = "SELECT id, created_at, updated_at, deleted_at, score_id, started_at, ended_at, \
                   bpm, instrument, repeated_ranges, accuracy FROM practice_sessions \
                   WHERE deleted_at IS NULL AND (?1 IS NULL OR score_id = ?1) ORDER BY started_at";
        let mut stmt = conn.prepare(sql)?;
        let rows: Vec<Row> = stmt
            .query_map([score.map(|s| s.to_string())], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter()
            .map(|r| {
                let id = |s: &str, c| {
                    Id::parse_str(s).map_err(|_| StorageError::InvalidValue {
                        column: c,
                        value: s.to_owned(),
                    })
                };
                Ok(PracticeSession {
                    meta: EntityMeta {
                        id: id(&r.0, "id")?,
                        created_at: parse(&r.1, "created_at")?,
                        updated_at: parse(&r.2, "updated_at")?,
                        deleted_at: r.3.as_deref().map(|d| parse(d, "deleted_at")).transpose()?,
                    },
                    score_id: id(&r.4, "score_id")?,
                    started_at: parse(&r.5, "started_at")?,
                    ended_at: r.6.as_deref().map(|d| parse(d, "ended_at")).transpose()?,
                    bpm: u16::try_from(r.7).unwrap_or(0),
                    instrument: r.8,
                    repeated_ranges: serde_json::from_str(&r.9).unwrap_or_default(),
                    accuracy: r.10.map(|a| a as f32),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ScoreRepository, SqliteScoreRepository};
    use chrono::Duration;
    use musiquinhas_core::{ReviewStatus, Score, ScoreSource};

    #[test]
    fn insert_and_list() {
        let db = std::env::temp_dir().join(format!("mq-practice-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&db);
        let scores = SqliteScoreRepository::new(crate::open(&db).unwrap());
        let now = Utc::now();
        let score = Score {
            meta: EntityMeta::new_at(now),
            title: "Bella Ciao".into(),
            composer: None,
            source: ScoreSource::MusicXml,
            file_hash: "h".into(),
            musicxml: "<score-partwise/>".into(),
            mei: None,
            origin: None,
            review_status: ReviewStatus::Reviewed,
        };
        scores.insert(&score).unwrap();
        let repo = SqlitePracticeRepository::new(crate::open(&db).unwrap());
        let s = PracticeSession {
            meta: EntityMeta::new_at(now),
            score_id: score.meta.id,
            started_at: now - Duration::minutes(5),
            ended_at: Some(now),
            bpm: 96,
            instrument: "Flauta".into(),
            repeated_ranges: vec![(1, 4)],
            accuracy: Some(0.875),
        };
        repo.insert(&s).unwrap();
        let all = repo.list(None).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].repeated_ranges, vec![(1, 4)]);
        assert_eq!(all[0].accuracy, Some(0.875));
        assert_eq!(repo.list(Some(score.meta.id)).unwrap().len(), 1);
        drop(repo);
        drop(scores);
        let _ = std::fs::remove_file(&db);
    }
}
