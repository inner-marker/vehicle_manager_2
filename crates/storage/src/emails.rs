//! People's email addresses and the links sent by email (phaseplan-6.md 4h; sub-plan 03): the
//! `user_emails` and `email_links` tables. The server's own; never synced.

use domain::email::EmailAddress;
use domain::user::UserId;
use sqlx::Row;

use crate::convert::{id_from_sql, id_to_sql};
use crate::{Database, StorageError};

/// What a link sent by email is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkPurpose {
    /// Choosing a new password after asking for a reset.
    Reset,
    /// A new person choosing their first password (4i).
    NewUser,
}

impl LinkPurpose {
    const fn to_sql(self) -> &'static str {
        match self {
            Self::Reset => "reset",
            Self::NewUser => "new-user",
        }
    }
}

/// An open link: by the SHA-256 of its token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEmailLink {
    /// The token's SHA-256, in hex.
    pub token_hash: String,
    /// Whose.
    pub user: UserId,
    /// What for.
    pub purpose: LinkPurpose,
    /// When it was made, in Unix milliseconds.
    pub created_ms: i64,
    /// When it stops working.
    pub expires_ms: i64,
}

impl Database {
    /// Sets or clears (`None`) a person's email address.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails, including when someone else has the address.
    pub async fn set_user_email(
        &self,
        user: UserId,
        email: Option<&EmailAddress>,
    ) -> Result<(), StorageError> {
        match email {
            Some(email) => {
                sqlx::query(
                    "INSERT INTO user_emails (user_id, email, email_key) VALUES (?, ?, ?)
                     ON CONFLICT (user_id) DO UPDATE SET
                         email = excluded.email, email_key = excluded.email_key",
                )
                .bind(id_to_sql(user))
                .bind(email.as_str())
                .bind(email.key())
                .execute(self.pool())
                .await?;
            }
            None => {
                sqlx::query("DELETE FROM user_emails WHERE user_id = ?")
                    .bind(id_to_sql(user))
                    .execute(self.pool())
                    .await?;
            }
        }
        Ok(())
    }

    /// A person's email address, if they have one.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails.
    pub async fn user_email(&self, user: UserId) -> Result<Option<String>, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT email FROM user_emails WHERE user_id = ?")
                .bind(id_to_sql(user))
                .fetch_optional(self.pool())
                .await?,
        )
    }

    /// Everyone's email addresses.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn user_emails(&self) -> Result<Vec<(UserId, String)>, StorageError> {
        sqlx::query("SELECT user_id, email FROM user_emails")
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(|row| {
                let id: Vec<u8> = row.try_get("user_id")?;
                Ok((
                    id_from_sql(&id, "user_emails.user_id")?,
                    row.try_get("email")?,
                ))
            })
            .collect()
    }

    /// Who has `email` (compared ignoring case), if anyone.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn user_with_email(
        &self,
        email: &EmailAddress,
    ) -> Result<Option<UserId>, StorageError> {
        let id: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT user_id FROM user_emails WHERE email_key = ?")
                .bind(email.key())
                .fetch_optional(self.pool())
                .await?;
        id.map(|id| id_from_sql(&id, "user_emails.user_id"))
            .transpose()
    }

    /// Saves a new link, replacing the person's open links of the same kind.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails.
    pub async fn replace_email_link(&self, link: &StoredEmailLink) -> Result<(), StorageError> {
        let mut transaction = self.pool().begin().await?;
        sqlx::query("DELETE FROM email_links WHERE user_id = ? AND purpose = ?")
            .bind(id_to_sql(link.user))
            .bind(link.purpose.to_sql())
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "INSERT INTO email_links (token_hash, user_id, purpose, created_ms, expires_ms)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&link.token_hash)
        .bind(id_to_sql(link.user))
        .bind(link.purpose.to_sql())
        .bind(link.created_ms)
        .bind(link.expires_ms)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// When the person's open link of this kind was made, if they have one.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails.
    pub async fn email_link_made(
        &self,
        user: UserId,
        purpose: LinkPurpose,
    ) -> Result<Option<i64>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT MAX(created_ms) FROM email_links WHERE user_id = ? AND purpose = ?",
        )
        .bind(id_to_sql(user))
        .bind(purpose.to_sql())
        .fetch_one(self.pool())
        .await?)
    }

    /// Uses up a link: deletes it and returns whose it was and when it stops working, if
    /// there's one of this kind with this token hash. Expired or not: the caller checks.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn take_email_link(
        &self,
        token_hash: &str,
        purpose: LinkPurpose,
    ) -> Result<Option<(UserId, i64)>, StorageError> {
        let row = sqlx::query(
            "DELETE FROM email_links WHERE token_hash = ? AND purpose = ?
             RETURNING user_id, expires_ms",
        )
        .bind(token_hash)
        .bind(purpose.to_sql())
        .fetch_optional(self.pool())
        .await?;
        row.map(|row| {
            let id: Vec<u8> = row.try_get("user_id")?;
            Ok((
                id_from_sql(&id, "email_links.user_id")?,
                row.try_get("expires_ms")?,
            ))
        })
        .transpose()
    }

    /// Deletes links that stopped working before `now`; returns how many.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails.
    pub async fn delete_expired_email_links(&self, now_ms: i64) -> Result<u64, StorageError> {
        Ok(sqlx::query("DELETE FROM email_links WHERE expires_ms < ?")
            .bind(now_ms)
            .execute(self.pool())
            .await?
            .rows_affected())
    }
}
