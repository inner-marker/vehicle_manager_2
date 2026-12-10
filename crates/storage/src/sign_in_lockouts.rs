//! The `sign_in_lockouts` table (phaseplan-6.md 4f; sub-plan 04 §5.1): the sign-in limiter's state
//! per key, kept so a restart doesn't clear it. The server's own; never synced.

use sqlx::Row;

use crate::convert::{json_from_sql, json_to_sql};
use crate::{Database, StorageError};

/// One key's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredLockout {
    /// `user:<username>` or `client:<address>`.
    pub key: String,
    /// Failure times still in the window, in Unix milliseconds.
    pub failures: Vec<i64>,
    /// Locked until then, if it is.
    pub locked_until_ms: Option<i64>,
    /// Lockouts in a row.
    pub lockouts: u32,
    /// The last failure.
    pub last_failure_ms: i64,
}

impl Database {
    /// Saves one key's state.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails.
    pub async fn save_lockout(&self, lockout: &StoredLockout) -> Result<(), StorageError> {
        let failures = json_to_sql(&lockout.failures, "sign_in_lockouts.failures")?;
        sqlx::query(
            "INSERT INTO sign_in_lockouts (key, failures, locked_until_ms, lockouts, last_failure_ms)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (key) DO UPDATE SET
                 failures = excluded.failures,
                 locked_until_ms = excluded.locked_until_ms,
                 lockouts = excluded.lockouts,
                 last_failure_ms = excluded.last_failure_ms",
        )
        .bind(&lockout.key)
        .bind(failures)
        .bind(lockout.locked_until_ms)
        .bind(i64::from(lockout.lockouts))
        .bind(lockout.last_failure_ms)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Forgets one key (a good sign-in).
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails.
    pub async fn delete_lockout(&self, key: &str) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM sign_in_lockouts WHERE key = ?")
            .bind(key)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Every key's state.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn lockouts(&self) -> Result<Vec<StoredLockout>, StorageError> {
        sqlx::query("SELECT * FROM sign_in_lockouts ORDER BY key")
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(|row| {
                let failures: String = row.try_get("failures")?;
                let lockouts: i64 = row.try_get("lockouts")?;
                Ok(StoredLockout {
                    key: row.try_get("key")?,
                    failures: json_from_sql(&failures, "sign_in_lockouts.failures")?,
                    locked_until_ms: row.try_get("locked_until_ms")?,
                    lockouts: u32::try_from(lockouts).unwrap_or(u32::MAX),
                    last_failure_ms: row.try_get("last_failure_ms")?,
                })
            })
            .collect()
    }
}
