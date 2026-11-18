//! Practice sessions (table from migration v1, metrics columns from v4).

use std::sync::Mutex;

use chrono::{DateTime, SecondsFormat, Utc};
use musiquinhas_core::{EntityMeta, Id, PracticeSession};
use rusqlite::{params, Connection};

use crate::{Result, StorageError};

pub trait PracticeRepository {
    fn insert(&self, s: &PracticeSession) -> Result<()>;
    /// Inserts many sessions in one transaction (the development seed).
    fn insert_many(&self, sessions: &[PracticeSession]) -> Result<()>;
    /// Non-deleted sessions, oldest first (optionally for one score).
    fn list(&self, score: Option<Id>) -> Result<Vec<PracticeSession>>;
    /// Hard-deletes the sessions made by the development seed; returns how many.
    fn delete_simulated(&self) -> Result<usize>;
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

fn parse_id(s: &str, column: &'static str) -> Result<Id> {
    Id::parse_str(s).map_err(|_| StorageError::InvalidValue {
        column,
        value: s.to_owned(),
    })
}

const INSERT: &str = "INSERT INTO practice_sessions (id, created_at, updated_at, deleted_at, \
     score_id, started_at, ended_at, bpm, instrument, repeated_ranges, accuracy, target_bpm, \
     completed, measures, simulated) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)";

const SELECT: &str = "SELECT id, created_at, updated_at, deleted_at, score_id, started_at, \
     ended_at, bpm, instrument, repeated_ranges, accuracy, target_bpm, completed, measures, \
     simulated FROM practice_sessions \
     WHERE deleted_at IS NULL AND (?1 IS NULL OR score_id = ?1) ORDER BY started_at";

fn insert_on(conn: &Connection, s: &PracticeSession) -> Result<()> {
    let ranges = serde_json::to_string(&s.repeated_ranges).unwrap_or_else(|_| "[]".into());
    let measures = serde_json::to_string(&s.measures).unwrap_or_else(|_| "[]".into());
    conn.prepare_cached(INSERT)?.execute(params![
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
        s.target_bpm.map(i64::from),
        s.completed,
        measures,
        s.simulated,
    ])?;
    Ok(())
}

/// Raw columns, converted once the statement is done.
struct Row {
    id: String,
    created: String,
    updated: String,
    deleted: Option<String>,
    score: String,
    started: String,
    ended: Option<String>,
    bpm: i64,
    instrument: String,
    ranges: String,
    accuracy: Option<f64>,
    target_bpm: Option<i64>,
    completed: bool,
    measures: String,
    simulated: bool,
}

impl Row {
    fn read(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            created: r.get(1)?,
            updated: r.get(2)?,
            deleted: r.get(3)?,
            score: r.get(4)?,
            started: r.get(5)?,
            ended: r.get(6)?,
            bpm: r.get(7)?,
            instrument: r.get(8)?,
            ranges: r.get(9)?,
            accuracy: r.get(10)?,
            target_bpm: r.get(11)?,
            completed: r.get(12)?,
            measures: r.get(13)?,
            simulated: r.get(14)?,
        })
    }

    fn into_session(self) -> Result<PracticeSession> {
        let opt_ts = |v: Option<String>, c| v.as_deref().map(|d| parse(d, c)).transpose();
        Ok(PracticeSession {
            meta: EntityMeta {
                id: parse_id(&self.id, "id")?,
                created_at: parse(&self.created, "created_at")?,
                updated_at: parse(&self.updated, "updated_at")?,
                deleted_at: opt_ts(self.deleted, "deleted_at")?,
            },
            score_id: parse_id(&self.score, "score_id")?,
            started_at: parse(&self.started, "started_at")?,
            ended_at: opt_ts(self.ended, "ended_at")?,
            bpm: u16::try_from(self.bpm).unwrap_or(0),
            instrument: self.instrument,
            repeated_ranges: serde_json::from_str(&self.ranges).unwrap_or_default(),
            accuracy: self.accuracy.map(|a| a as f32),
            target_bpm: self.target_bpm.and_then(|b| u16::try_from(b).ok()),
            completed: self.completed,
            measures: serde_json::from_str(&self.measures).unwrap_or_default(),
            simulated: self.simulated,
        })
    }
}

impl PracticeRepository for SqlitePracticeRepository {
    fn insert(&self, s: &PracticeSession) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        insert_on(&conn, s)
    }

    fn insert_many(&self, sessions: &[PracticeSession]) -> Result<()> {
        let mut conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let tx = conn.transaction()?;
        for s in sessions {
            insert_on(&tx, s)?;
        }
        tx.commit()?;
        Ok(())
    }

    fn list(&self, score: Option<Id>) -> Result<Vec<PracticeSession>> {
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let mut stmt = conn.prepare(SELECT)?;
        let rows: Vec<Row> = stmt
            .query_map([score.map(|s| s.to_string())], Row::read)?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(Row::into_session).collect()
    }

    fn delete_simulated(&self) -> Result<usize> {
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        Ok(conn.execute("DELETE FROM practice_sessions WHERE simulated = 1", [])?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ScoreRepository, SqliteScoreRepository};
    use chrono::Duration;
    use musiquinhas_core::{MeasureResult, ReviewStatus, Score, ScoreSource};

    #[test]
    fn insert_list_and_remove_simulated() {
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
            target_bpm: Some(104),
            completed: true,
            measures: vec![MeasureResult {
                measure: 3,
                judged: 8,
                right: 7,
            }],
            simulated: false,
        };
        repo.insert(&s).unwrap();
        assert_eq!(repo.list(None).unwrap(), vec![s.clone()]);
        assert_eq!(repo.list(Some(score.meta.id)).unwrap().len(), 1);

        let fakes: Vec<PracticeSession> = (0..2)
            .map(|_| PracticeSession {
                meta: EntityMeta::new_at(now),
                simulated: true,
                ..s.clone()
            })
            .collect();
        repo.insert_many(&fakes).unwrap();
        assert_eq!(repo.list(None).unwrap().len(), 3);
        assert_eq!(repo.delete_simulated().unwrap(), 2);
        assert_eq!(repo.list(None).unwrap(), vec![s]);
        drop(repo);
        drop(scores);
        let _ = std::fs::remove_file(&db);
    }
}
