//! SQLite repository for chord charts. The chart body (sections, settings) is stored as
//! JSON; id/timestamps/title/hash are real columns for listing and de-duplication.

use std::sync::Mutex;

use chrono::{DateTime, SecondsFormat, Utc};
use musiquinhas_core::{ChordChart, EntityMeta, Id};
use rusqlite::{params, Connection, OptionalExtension};

use crate::{Result, StorageError};

pub trait ChordChartRepository {
    fn insert(&self, chart: &ChordChart) -> Result<()>;
    fn update(&self, chart: &ChordChart) -> Result<()>;
    fn get(&self, id: Id) -> Result<Option<ChordChart>>;
    /// Non-deleted charts, most recently updated first.
    fn list(&self) -> Result<Vec<ChordChart>>;
    fn find_by_hash(&self, file_hash: &str) -> Result<Option<ChordChart>>;
}

pub struct SqliteChordChartRepository {
    conn: Mutex<Connection>,
}

impl SqliteChordChartRepository {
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

fn ts(d: DateTime<Utc>) -> String {
    d.to_rfc3339_opts(SecondsFormat::Nanos, true)
}

type MetaCols = (String, String, String, Option<String>);

fn decode(data: String, meta: MetaCols) -> Result<ChordChart> {
    let mut chart: ChordChart =
        serde_json::from_str(&data).map_err(|_| StorageError::InvalidValue {
            column: "data",
            value: data.chars().take(80).collect(),
        })?;
    let parse = |s: &str, column: &'static str| {
        DateTime::parse_from_rfc3339(s)
            .map(|d| d.with_timezone(&Utc))
            .map_err(|_| StorageError::InvalidValue {
                column,
                value: s.to_owned(),
            })
    };
    chart.meta = EntityMeta {
        id: Id::parse_str(&meta.0).map_err(|_| StorageError::InvalidValue {
            column: "id",
            value: meta.0.clone(),
        })?,
        created_at: parse(&meta.1, "created_at")?,
        updated_at: parse(&meta.2, "updated_at")?,
        deleted_at: meta
            .3
            .as_deref()
            .map(|d| parse(d, "deleted_at"))
            .transpose()?,
    };
    Ok(chart)
}

const SELECT: &str = "SELECT id, created_at, updated_at, deleted_at, data FROM chord_charts";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<(String, MetaCols)> {
    Ok((r.get(4)?, (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
}

fn encode(c: &ChordChart) -> Result<String> {
    serde_json::to_string(c).map_err(|e| StorageError::InvalidValue {
        column: "data",
        value: e.to_string(),
    })
}

impl ChordChartRepository for SqliteChordChartRepository {
    fn insert(&self, c: &ChordChart) -> Result<()> {
        let data = encode(c)?;
        self.with(|conn| {
            conn.execute(
                "INSERT INTO chord_charts (id, created_at, updated_at, deleted_at, title, file_hash, data) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![
                    c.meta.id.to_string(),
                    ts(c.meta.created_at),
                    ts(c.meta.updated_at),
                    c.meta.deleted_at.map(ts),
                    c.title,
                    c.file_hash,
                    data
                ],
            )?;
            Ok(())
        })
    }

    fn update(&self, c: &ChordChart) -> Result<()> {
        let data = encode(c)?;
        self.with(|conn| {
            conn.execute(
                "UPDATE chord_charts SET updated_at=?2, deleted_at=?3, title=?4, file_hash=?5, data=?6 WHERE id=?1",
                params![c.meta.id.to_string(), ts(c.meta.updated_at), c.meta.deleted_at.map(ts), c.title, c.file_hash, data],
            )?;
            Ok(())
        })
    }

    fn get(&self, id: Id) -> Result<Option<ChordChart>> {
        self.with(|conn| {
            conn.query_row(&format!("{SELECT} WHERE id = ?1"), [id.to_string()], row)
                .optional()?
                .map(|(d, m)| decode(d, m))
                .transpose()
        })
    }

    fn list(&self) -> Result<Vec<ChordChart>> {
        self.with(|conn| {
            let mut stmt = conn.prepare(&format!(
                "{SELECT} WHERE deleted_at IS NULL ORDER BY updated_at DESC"
            ))?;
            let rows = stmt
                .query_map([], row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows.into_iter().map(|(d, m)| decode(d, m)).collect()
        })
    }

    fn find_by_hash(&self, file_hash: &str) -> Result<Option<ChordChart>> {
        self.with(|conn| {
            conn.query_row(
                &format!("{SELECT} WHERE file_hash = ?1 AND deleted_at IS NULL"),
                [file_hash],
                row,
            )
            .optional()?
            .map(|(d, m)| decode(d, m))
            .transpose()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musiquinhas_core::{ChordLine, ChordSection, PlacedChord, ReviewStatus};

    #[test]
    fn roundtrip_and_soft_delete() {
        let repo = SqliteChordChartRepository::new(crate::open_in_memory().unwrap());
        let mut c = ChordChart {
            meta: EntityMeta::new_at(Utc::now()),
            title: "Asa Branca".into(),
            composer: Some("Luiz Gonzaga".into()),
            key: Some("C".into()),
            bpm: 90,
            time_signature: (2, 4),
            pattern: "baiao".into(),
            program: 21,
            file_hash: "h1".into(),
            origin: None,
            review_status: ReviewStatus::NeedsReview,
            sections: vec![ChordSection {
                name: None,
                lines: vec![ChordLine {
                    lyrics: "Quando olhei a terra ardendo".into(),
                    chords: vec![PlacedChord {
                        symbol: "C".into(),
                        char_offset: 3,
                        beats: 2.0,
                        unknown: false,
                    }],
                }],
            }],
        };
        repo.insert(&c).unwrap();
        let got = repo.get(c.meta.id).unwrap().unwrap();
        assert_eq!(got.sections, c.sections);
        assert_eq!(got.meta.id, c.meta.id);
        assert_eq!(
            repo.find_by_hash("h1").unwrap().unwrap().title,
            "Asa Branca"
        );

        c.bpm = 120;
        c.meta.soft_delete(Utc::now());
        repo.update(&c).unwrap();
        assert!(repo.list().unwrap().is_empty());
        assert_eq!(repo.get(c.meta.id).unwrap().unwrap().bpm, 120);
    }
}
