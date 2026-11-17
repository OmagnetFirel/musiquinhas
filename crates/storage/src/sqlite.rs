use std::path::Path;
use std::sync::Mutex;

use chrono::{DateTime, SecondsFormat, Utc};
use musiquinhas_core::{EntityMeta, Id, ReviewStatus, Score, ScoreSource};
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::{migrations, repo::ScoreRepository, Result, StorageError};

/// Opens (or creates) the database file and runs pending migrations.
pub fn open(path: &Path) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrations::run(&mut conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrations::run(&mut conn)?;
    Ok(conn)
}

pub struct SqliteScoreRepository {
    conn: Mutex<Connection>,
}

impl SqliteScoreRepository {
    pub fn new(conn: Connection) -> Self {
        Self {
            conn: Mutex::new(conn),
        }
    }

    fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let guard = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        f(&guard)
    }
}

const COLUMNS: &str = "id, created_at, updated_at, deleted_at, title, composer, source, \
                       file_hash, musicxml, review_status, mei, origin";

fn source_str(s: ScoreSource) -> &'static str {
    match s {
        ScoreSource::Pdf => "pdf",
        ScoreSource::MusicXml => "musicxml",
        ScoreSource::ChordChart => "chord_chart",
    }
}

fn parse_source(s: &str) -> Result<ScoreSource> {
    Ok(match s {
        "pdf" => ScoreSource::Pdf,
        "musicxml" => ScoreSource::MusicXml,
        "chord_chart" => ScoreSource::ChordChart,
        other => return Err(invalid("source", other)),
    })
}

fn review_str(s: ReviewStatus) -> &'static str {
    match s {
        ReviewStatus::NeedsReview => "needs_review",
        ReviewStatus::Reviewed => "reviewed",
    }
}

fn parse_review(s: &str) -> Result<ReviewStatus> {
    Ok(match s {
        "needs_review" => ReviewStatus::NeedsReview,
        "reviewed" => ReviewStatus::Reviewed,
        other => return Err(invalid("review_status", other)),
    })
}

fn origin_json(s: &Score) -> Option<String> {
    s.origin
        .as_ref()
        .and_then(|o| serde_json::to_string(o).ok())
}

fn invalid(column: &'static str, value: &str) -> StorageError {
    StorageError::InvalidValue {
        column,
        value: value.to_owned(),
    }
}

fn ts(s: &str, column: &'static str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|_| invalid(column, s))
}

struct RawScore {
    id: String,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
    title: String,
    composer: Option<String>,
    source: String,
    file_hash: String,
    musicxml: String,
    review_status: String,
    mei: Option<String>,
    origin: Option<String>,
}

impl RawScore {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            created_at: r.get(1)?,
            updated_at: r.get(2)?,
            deleted_at: r.get(3)?,
            title: r.get(4)?,
            composer: r.get(5)?,
            source: r.get(6)?,
            file_hash: r.get(7)?,
            musicxml: r.get(8)?,
            review_status: r.get(9)?,
            mei: r.get(10)?,
            origin: r.get(11)?,
        })
    }

    fn into_score(self) -> Result<Score> {
        Ok(Score {
            meta: EntityMeta {
                id: Id::parse_str(&self.id).map_err(|_| invalid("id", &self.id))?,
                created_at: ts(&self.created_at, "created_at")?,
                updated_at: ts(&self.updated_at, "updated_at")?,
                deleted_at: self
                    .deleted_at
                    .as_deref()
                    .map(|d| ts(d, "deleted_at"))
                    .transpose()?,
            },
            title: self.title,
            composer: self.composer,
            source: parse_source(&self.source)?,
            file_hash: self.file_hash,
            musicxml: self.musicxml,
            mei: self.mei,
            origin: self
                .origin
                .as_deref()
                .map(|o| serde_json::from_str(o).map_err(|_| invalid("origin", o)))
                .transpose()?,
            review_status: parse_review(&self.review_status)?,
        })
    }
}

fn query_one(conn: &Connection, where_sql: &str, arg: &str) -> Result<Option<Score>> {
    let sql = format!("SELECT {COLUMNS} FROM scores WHERE {where_sql}");
    conn.query_row(&sql, [arg], RawScore::from_row)
        .optional()?
        .map(RawScore::into_score)
        .transpose()
}

impl ScoreRepository for SqliteScoreRepository {
    fn insert(&self, s: &Score) -> Result<()> {
        self.with(|c| {
            c.execute(
                &format!("INSERT INTO scores ({COLUMNS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)"),
                params![
                    s.meta.id.to_string(),
                    s.meta
                        .created_at
                        .to_rfc3339_opts(SecondsFormat::Nanos, true),
                    s.meta
                        .updated_at
                        .to_rfc3339_opts(SecondsFormat::Nanos, true),
                    s.meta
                        .deleted_at
                        .map(|d| d.to_rfc3339_opts(SecondsFormat::Nanos, true)),
                    s.title,
                    s.composer,
                    source_str(s.source),
                    s.file_hash,
                    s.musicxml,
                    review_str(s.review_status),
                    s.mei,
                    origin_json(s),
                ],
            )?;
            Ok(())
        })
    }

    fn update(&self, s: &Score) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE scores SET updated_at=?2, deleted_at=?3, title=?4, composer=?5, \
                 source=?6, file_hash=?7, musicxml=?8, review_status=?9, mei=?10, origin=?11 \n                 WHERE id=?1",
                params![
                    s.meta.id.to_string(),
                    s.meta
                        .updated_at
                        .to_rfc3339_opts(SecondsFormat::Nanos, true),
                    s.meta
                        .deleted_at
                        .map(|d| d.to_rfc3339_opts(SecondsFormat::Nanos, true)),
                    s.title,
                    s.composer,
                    source_str(s.source),
                    s.file_hash,
                    s.musicxml,
                    review_str(s.review_status),
                    s.mei,
                    origin_json(s),
                ],
            )?;
            Ok(())
        })
    }

    fn get(&self, id: Id) -> Result<Option<Score>> {
        self.with(|c| query_one(c, "id = ?1", &id.to_string()))
    }

    fn list(&self) -> Result<Vec<Score>> {
        self.with(|c| {
            let sql = format!(
                "SELECT {COLUMNS} FROM scores WHERE deleted_at IS NULL ORDER BY updated_at DESC"
            );
            let mut stmt = c.prepare(&sql)?;
            let raws = stmt
                .query_map([], RawScore::from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            raws.into_iter().map(RawScore::into_score).collect()
        })
    }

    fn find_by_hash(&self, file_hash: &str) -> Result<Option<Score>> {
        self.with(|c| query_one(c, "file_hash = ?1 AND deleted_at IS NULL", file_hash))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    fn sample(title: &str, at: DateTime<Utc>) -> Score {
        Score {
            meta: EntityMeta::new_at(at),
            title: title.into(),
            composer: Some("Tradicional".into()),
            source: ScoreSource::MusicXml,
            file_hash: format!("hash-{title}"),
            musicxml: "<score-partwise/>".into(),
            mei: None,
            origin: None,
            review_status: ReviewStatus::NeedsReview,
        }
    }

    #[test]
    fn insert_get_list_and_soft_delete() {
        let repo = SqliteScoreRepository::new(open_in_memory().unwrap());
        let t0 = Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap();

        let a = sample("Asa Branca", t0);
        let mut b = sample("Bella Ciao", t0 + Duration::hours(1));
        repo.insert(&a).unwrap();
        repo.insert(&b).unwrap();

        assert_eq!(repo.get(a.meta.id).unwrap().as_ref(), Some(&a));
        let titles: Vec<_> = repo.list().unwrap().into_iter().map(|s| s.title).collect();
        assert_eq!(titles, ["Bella Ciao", "Asa Branca"]);

        b.meta.soft_delete(t0 + Duration::hours(2));
        repo.update(&b).unwrap();
        assert_eq!(repo.list().unwrap().len(), 1);
        assert!(repo.find_by_hash("hash-Bella Ciao").unwrap().is_none());
        // Soft-deleted rows are still retrievable by id (trash / sync).
        assert!(repo.get(b.meta.id).unwrap().unwrap().meta.is_deleted());
    }
}
