//! Versioned, forward-only migrations tracked with `PRAGMA user_version`.

use rusqlite::Connection;

use crate::Result;

/// Ordered list of migrations. Index + 1 is the schema version.
/// Never edit a released migration: append a new one.
const MIGRATIONS: &[&str] = &[
    // v1 — initial schema
    r"
    CREATE TABLE scores (
        id            TEXT PRIMARY KEY,
        created_at    TEXT NOT NULL,
        updated_at    TEXT NOT NULL,
        deleted_at    TEXT,
        title         TEXT NOT NULL,
        composer      TEXT,
        source        TEXT NOT NULL,
        file_hash     TEXT NOT NULL,
        musicxml      TEXT NOT NULL,
        review_status TEXT NOT NULL
    );
    CREATE INDEX scores_file_hash ON scores(file_hash);

    CREATE TABLE practice_sessions (
        id              TEXT PRIMARY KEY,
        created_at      TEXT NOT NULL,
        updated_at      TEXT NOT NULL,
        deleted_at      TEXT,
        score_id        TEXT NOT NULL REFERENCES scores(id),
        started_at      TEXT NOT NULL,
        ended_at        TEXT,
        bpm             INTEGER NOT NULL,
        instrument      TEXT NOT NULL,
        repeated_ranges TEXT NOT NULL DEFAULT '[]',
        accuracy        REAL
    );
    CREATE INDEX practice_sessions_score ON practice_sessions(score_id);

    CREATE TABLE milestones (
        id          TEXT PRIMARY KEY,
        created_at  TEXT NOT NULL,
        updated_at  TEXT NOT NULL,
        deleted_at  TEXT,
        score_id    TEXT NOT NULL REFERENCES scores(id),
        kind        TEXT NOT NULL,
        achieved_at TEXT NOT NULL
    );
    ",
    // v2 — PDF imports: original document + reviewed MEI
    r"
    ALTER TABLE scores ADD COLUMN mei TEXT;
    ALTER TABLE scores ADD COLUMN origin TEXT;
    ",
    // v3 — chord charts (document stored as JSON; indexed columns for queries)
    r"
    CREATE TABLE chord_charts (
        id         TEXT PRIMARY KEY,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        deleted_at TEXT,
        title      TEXT NOT NULL,
        file_hash  TEXT NOT NULL,
        data       TEXT NOT NULL
    );
    CREATE INDEX chord_charts_file_hash ON chord_charts(file_hash);
    ",
    // v4 — metrics: written tempo, run-throughs, per-measure results, simulated sessions
    r"
    ALTER TABLE practice_sessions ADD COLUMN target_bpm INTEGER;
    ALTER TABLE practice_sessions ADD COLUMN completed INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE practice_sessions ADD COLUMN measures TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE practice_sessions ADD COLUMN simulated INTEGER NOT NULL DEFAULT 0;
    CREATE INDEX practice_sessions_started ON practice_sessions(started_at);
    ",
];

pub fn latest_version() -> u32 {
    MIGRATIONS.len() as u32
}

pub fn current_version(conn: &Connection) -> Result<u32> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Applies every pending migration inside its own transaction.
pub fn run(conn: &mut Connection) -> Result<()> {
    let current = current_version(conn)? as usize;
    for (idx, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (idx + 1) as u32)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent() {
        let mut c = Connection::open_in_memory().unwrap();
        run(&mut c).unwrap();
        assert_eq!(current_version(&c).unwrap(), latest_version());
        run(&mut c).unwrap();
        assert_eq!(current_version(&c).unwrap(), latest_version());
    }
}
