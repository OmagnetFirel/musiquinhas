use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Entity identifier. UUID v7 so ids are time-ordered (nice for sync and indexes).
pub type Id = Uuid;

/// Metadata shared by every persisted entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityMeta {
    pub id: Id,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Soft delete marker. `Some` means the entity is in the trash.
    pub deleted_at: Option<DateTime<Utc>>,
}

impl EntityMeta {
    /// Creates metadata for a brand-new entity at the given instant.
    /// The clock is injected so the domain stays deterministic and testable.
    pub fn new_at(now: DateTime<Utc>) -> Self {
        Self {
            id: Uuid::now_v7(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }
    }

    pub fn touch(&mut self, now: DateTime<Utc>) {
        self.updated_at = now;
    }

    pub fn soft_delete(&mut self, now: DateTime<Utc>) {
        self.deleted_at = Some(now);
        self.updated_at = now;
    }

    pub fn restore(&mut self, now: DateTime<Utc>) {
        self.deleted_at = None;
        self.updated_at = now;
    }

    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn soft_delete_and_restore_update_timestamps() {
        let t0 = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let t1 = Utc.with_ymd_and_hms(2026, 1, 2, 0, 0, 0).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 1, 3, 0, 0, 0).unwrap();
        let mut m = EntityMeta::new_at(t0);
        assert_eq!(m.created_at, m.updated_at);
        assert!(!m.is_deleted());

        m.soft_delete(t1);
        assert!(m.is_deleted());
        assert_eq!(m.updated_at, t1);

        m.restore(t2);
        assert!(!m.is_deleted());
        assert_eq!(m.updated_at, t2);
        assert_eq!(m.created_at, t0);
    }
}
