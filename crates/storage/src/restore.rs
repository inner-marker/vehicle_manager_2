//! Restoring a household backup (phaseplan-6.md 6e, decision #093): the bookkeeping.
//! `server::archive::restore` decides who may and when, and writes the backup's records.
//!
//! A restore replaces everything: inside the transaction that writes the backup's records,
//! [`clear_for_restore`] first removes every record, its field clocks and tombstones, every
//! session and paired device, and the passwords of people the backup doesn't keep; then
//! [`set_database_id`] gives the database a new ID, so every desktop sees "the server
//! changed" (#078) and starts its copy again.

use std::collections::BTreeSet;

use domain::email::EmailAddress;
use domain::id::DatabaseId;
use domain::user::UserId;
use sqlx::{AssertSqlSafe, SqliteConnection};

use crate::convert::{id_from_sql, id_to_sql};
use crate::sync::{EVENT_CHILD_TABLES, RECORD_TABLES};
use crate::{Database, StorageError};

/// What a restore removes besides the records: who's signed in, their devices, links and
/// lockouts, and the rebuild's bookkeeping (none of which a backup holds).
const SERVER_TABLES: [&str; 8] = [
    "sessions",
    "devices",
    "email_links",
    "sign_in_lockouts",
    "user_emails",
    "field_clocks",
    "tombstones",
    "rebuild_state",
];

/// Removes everything a restore replaces, on `connection` (inside the restore's transaction,
/// with foreign keys checked at its end): every record and its parts, the tables in
/// `SERVER_TABLES`, and the passwords and PINs of everyone not in `keep`.
///
/// # Errors
///
/// [`StorageError::Sqlx`] if a query fails.
pub async fn clear_for_restore(
    connection: &mut SqliteConnection,
    keep: &BTreeSet<UserId>,
) -> Result<(), StorageError> {
    for table in EVENT_CHILD_TABLES
        .iter()
        .chain(RECORD_TABLES.iter())
        .chain(SERVER_TABLES.iter())
    {
        // The table names are this crate's own constants, never input.
        let sql = format!("DELETE FROM {table}");
        sqlx::query(AssertSqlSafe(sql.as_str()))
            .execute(&mut *connection)
            .await?;
    }
    let passwords: Vec<Vec<u8>> = sqlx::query_scalar("SELECT user_id FROM user_passwords")
        .fetch_all(&mut *connection)
        .await?;
    for user in passwords {
        let id: UserId = id_from_sql(&user, "user_passwords.user_id")?;
        if !keep.contains(&id) {
            sqlx::query("DELETE FROM user_passwords WHERE user_id = ?")
                .bind(user)
                .execute(&mut *connection)
                .await?;
        }
    }
    Ok(())
}

/// Gives the database a new ID, on `connection`.
///
/// # Errors
///
/// [`StorageError::Sqlx`] if the query fails.
pub async fn set_database_id(
    connection: &mut SqliteConnection,
    id: DatabaseId,
) -> Result<(), StorageError> {
    sqlx::query("UPDATE database_meta SET database_id = ? WHERE id = 1")
        .bind(id_to_sql(id))
        .execute(connection)
        .await?;
    Ok(())
}

/// Sets a restored person's password hash, on `connection`.
///
/// # Errors
///
/// [`StorageError::Sqlx`] if the query fails.
pub async fn set_password_on(
    connection: &mut SqliteConnection,
    user: UserId,
    password_hash: &str,
    now: domain::time::UnixMillis,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO user_passwords (user_id, password_hash, changed_at_ms) VALUES (?, ?, ?)
         ON CONFLICT (user_id) DO UPDATE SET
             password_hash = excluded.password_hash, changed_at_ms = excluded.changed_at_ms,
             admin_pin_hash = NULL",
    )
    .bind(id_to_sql(user))
    .bind(password_hash)
    .bind(now.as_millis())
    .execute(connection)
    .await?;
    Ok(())
}

/// Sets a restored person's email address, on `connection`.
///
/// # Errors
///
/// [`StorageError::Sqlx`] if the query fails (another person has the address).
pub async fn set_email_on(
    connection: &mut SqliteConnection,
    user: UserId,
    email: &EmailAddress,
) -> Result<(), StorageError> {
    sqlx::query("INSERT INTO user_emails (user_id, email, email_key) VALUES (?, ?, ?)")
        .bind(id_to_sql(user))
        .bind(email.as_str())
        .bind(email.key())
        .execute(connection)
        .await?;
    Ok(())
}

impl Database {
    /// Everyone with a password here (whose password and PIN a restore keeps if the backup
    /// holds them).
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored ID is invalid.
    pub async fn people_with_passwords(&self) -> Result<BTreeSet<UserId>, StorageError> {
        sqlx::query_scalar::<_, Vec<u8>>("SELECT user_id FROM user_passwords")
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(|id| id_from_sql(id, "user_passwords.user_id"))
            .collect()
    }

    /// Every record (event) here that isn't deleted, for what a restore would lose.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored ID is invalid.
    pub async fn every_event_id(&self) -> Result<BTreeSet<domain::event::EventId>, StorageError> {
        sqlx::query_scalar::<_, Vec<u8>>("SELECT id FROM events WHERE deleted = 0")
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(|id| id_from_sql(id, "events.id"))
            .collect()
    }
}
