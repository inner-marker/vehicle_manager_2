//! Archives imported or restored here (migration 0038; phaseplan-6.md 6d, #093): the server's
//! own list, never synced.

use domain::archive::{ArchiveId, ArchiveKind};
use domain::id::{DatabaseId, Id};
use domain::time::UnixMillis;
use domain::user::UserId;
use sqlx::SqliteConnection;

use crate::convert::id_to_sql;
use crate::{Database, StorageError};

/// One import, to list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveImport {
    /// The import's own ID.
    pub id: Id<ArchiveImport>,
    /// The file's ID (its manifest's).
    pub archive: ArchiveId,
    /// Vehicle file or backup.
    pub kind: ArchiveKind,
    /// The database it came from.
    pub from: DatabaseId,
    /// Whether it was imported as a copy.
    pub as_copy: bool,
    /// When.
    pub at: UnixMillis,
    /// Who.
    pub by: Option<UserId>,
    /// What was added (JSON).
    pub summary: String,
}

/// Lists `import`, on the connection of the transaction that writes its records.
///
/// # Errors
///
/// [`StorageError::Sqlx`] if the query fails.
pub async fn record_import(
    connection: &mut SqliteConnection,
    import: &ArchiveImport,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO archive_imports
            (id, archive_id, kind, from_database_id, as_copy, imported_ms, user_id, summary)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id_to_sql(import.id))
    .bind(id_to_sql(import.archive))
    .bind(match import.kind {
        ArchiveKind::Vehicle => "vehicle",
        ArchiveKind::Backup => "backup",
    })
    .bind(id_to_sql(import.from))
    .bind(import.as_copy)
    .bind(import.at.as_millis())
    .bind(import.by.map(id_to_sql))
    .bind(&import.summary)
    .execute(connection)
    .await?;
    Ok(())
}

/// Whether a record of `entity` with ID `record` is here, or was and was deleted: it has field
/// clocks or a tombstone.
///
/// # Errors
///
/// [`StorageError::Sqlx`] if the query fails.
pub async fn is_known(
    connection: &mut SqliteConnection,
    entity: &str,
    record: [u8; 16],
) -> Result<bool, StorageError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM field_clocks WHERE entity = ?1 AND record_id = ?2)
             OR EXISTS (SELECT 1 FROM tombstones WHERE entity = ?1 AND record_id = ?2)",
    )
    .bind(entity)
    .bind(record.to_vec())
    .fetch_one(connection)
    .await?)
}

impl Database {
    /// When `archive` was imported here as it is (not as a copy), if it was.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn imported_as_is(
        &self,
        archive: ArchiveId,
    ) -> Result<Option<UnixMillis>, StorageError> {
        let at: Option<i64> = sqlx::query_scalar(
            "SELECT min(imported_ms) FROM archive_imports WHERE archive_id = ? AND as_copy = 0",
        )
        .bind(id_to_sql(archive))
        .fetch_one(self.pool())
        .await?;
        Ok(at.map(UnixMillis::from_millis))
    }

    /// Whether a record of `entity` with ID `record` is here or was deleted ([`is_known`]).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn is_known(&self, entity: &str, record: [u8; 16]) -> Result<bool, StorageError> {
        let mut connection = self.pool().acquire().await?;
        is_known(&mut connection, entity, record).await
    }

    /// How many imports are listed (for tests and the history).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn import_count(&self) -> Result<i64, StorageError> {
        Ok(sqlx::query_scalar("SELECT count(*) FROM archive_imports")
            .fetch_one(self.pool())
            .await?)
    }
}
