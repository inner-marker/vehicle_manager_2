//! Users, role grants, passwords, and sessions in the database.
//!
//! - **Users and role grants** are records: they change only through commands, written by
//!   [`UserWriter`] and [`RoleGrantWriter`] inside the command's transaction.
//! - **Password hashes and sessions** are server-only and never records or synced. Sessions
//!   are stored by the SHA-256 of their token (the caller hashes it), never the token.

use domain::access::{ActiveMode, GrantTarget, Role, RoleGrant, RoleGrantId, RoleGrantPatch};
use domain::id::{DeviceId, Id};
use domain::time::UnixMillis;
use domain::user::{User, UserId, UserPatch, Username};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection};

use crate::commands::RecordWriter;
use crate::convert::{id_from_sql, id_to_sql, json_from_sql, required};
use crate::{Database, StorageError};

// --- Column forms of domain enums --------------------------------------------------------

fn role_to_sql(role: Role) -> &'static str {
    match role {
        Role::Viewer => "viewer",
        Role::Driver => "driver",
        Role::Maintainer => "maintainer",
        Role::Admin => "admin",
    }
}

fn role_from_sql(value: &str) -> Result<Role, StorageError> {
    match value {
        "viewer" => Ok(Role::Viewer),
        "driver" => Ok(Role::Driver),
        "maintainer" => Ok(Role::Maintainer),
        "admin" => Ok(Role::Admin),
        _ => Err(StorageError::InvalidValue { column: "role" }),
    }
}

pub(crate) fn mode_to_sql(mode: ActiveMode) -> &'static str {
    match mode {
        ActiveMode::Driver => "driver",
        ActiveMode::Maintainer => "maintainer",
        ActiveMode::Admin => "admin",
    }
}

fn mode_from_sql(value: &str) -> Result<ActiveMode, StorageError> {
    match value {
        "driver" => Ok(ActiveMode::Driver),
        "maintainer" => Ok(ActiveMode::Maintainer),
        "admin" => Ok(ActiveMode::Admin),
        _ => Err(StorageError::InvalidValue {
            column: "active_mode",
        }),
    }
}

/// A grant target as stored: its kind, and the asset or group it names.
struct TargetColumns {
    kind: &'static str,
    asset: Option<Vec<u8>>,
    group: Option<Vec<u8>>,
}

fn target_to_sql(target: GrantTarget) -> TargetColumns {
    match target {
        GrantTarget::AllAssets => TargetColumns {
            kind: "all-assets",
            asset: None,
            group: None,
        },
        GrantTarget::Asset(asset) => TargetColumns {
            kind: "asset",
            asset: Some(id_to_sql(asset)),
            group: None,
        },
        GrantTarget::Group(group) => TargetColumns {
            kind: "group",
            asset: None,
            group: Some(id_to_sql(group)),
        },
    }
}

fn target_from_row(row: &SqliteRow) -> Result<GrantTarget, StorageError> {
    let kind: String = row.try_get("target_kind")?;
    match kind.as_str() {
        "all-assets" => Ok(GrantTarget::AllAssets),
        "asset" => {
            let asset: &[u8] = row.try_get("target_asset")?;
            Ok(GrantTarget::Asset(id_from_sql(asset, "target_asset")?))
        }
        "group" => {
            let group: &[u8] = row.try_get("target_group")?;
            Ok(GrantTarget::Group(id_from_sql(group, "target_group")?))
        }
        _ => Err(StorageError::InvalidValue {
            column: "target_kind",
        }),
    }
}

// --- Users -------------------------------------------------------------------------------

/// Writes the `users` table for the command pipeline.
#[derive(Debug, Clone, Copy, Default)]
pub struct UserWriter;

impl RecordWriter<User> for UserWriter {
    async fn create(
        &self,
        connection: &mut SqliteConnection,
        id: UserId,
        values: &UserPatch,
        sequence: i64,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO users (id, username, display_name, disabled, must_change_password, sequence)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id_to_sql(id))
        .bind(required(values.username.as_ref(), "username")?.as_str())
        .bind(required(values.display_name.as_deref(), "display_name")?)
        .bind(values.disabled.unwrap_or(false))
        .bind(values.must_change_password.unwrap_or(false))
        .bind(sequence)
        .execute(connection)
        .await?;
        Ok(())
    }

    async fn update(
        &self,
        connection: &mut SqliteConnection,
        id: UserId,
        patch: &UserPatch,
        sequence: i64,
    ) -> Result<(), StorageError> {
        // `coalesce` keeps a column as it is when its patch field is unset.
        sqlx::query(
            "UPDATE users SET
                 username = coalesce(?, username),
                 display_name = coalesce(?, display_name),
                 disabled = coalesce(?, disabled),
                 must_change_password = coalesce(?, must_change_password),
                 sequence = ?
             WHERE id = ?",
        )
        .bind(patch.username.as_ref().map(Username::as_str))
        .bind(patch.display_name.as_deref())
        .bind(patch.disabled)
        .bind(patch.must_change_password)
        .bind(sequence)
        .bind(id_to_sql(id))
        .execute(connection)
        .await?;
        Ok(())
    }

    async fn delete(
        &self,
        connection: &mut SqliteConnection,
        id: UserId,
        sequence: i64,
    ) -> Result<(), StorageError> {
        sqlx::query("UPDATE users SET deleted = 1, sequence = ? WHERE id = ?")
            .bind(sequence)
            .bind(id_to_sql(id))
            .execute(connection)
            .await?;
        Ok(())
    }
}

/// A user as stored, with its ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredUser {
    /// The user's ID.
    pub id: UserId,
    /// The user.
    pub user: User,
}

fn user_from_row(row: &SqliteRow) -> Result<StoredUser, StorageError> {
    let username: String = row.try_get("username")?;
    Ok(StoredUser {
        id: id_from_sql(row.try_get::<&[u8], _>("id")?, "users.id")?,
        user: User {
            username: Username::parse(&username)
                .map_err(|_| StorageError::InvalidValue { column: "username" })?,
            display_name: row.try_get("display_name")?,
            disabled: row.try_get("disabled")?,
            must_change_password: row.try_get("must_change_password")?,
        },
    })
}

impl Database {
    /// The user with `username` (not deleted), if any.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn user_by_username(
        &self,
        username: &Username,
    ) -> Result<Option<StoredUser>, StorageError> {
        sqlx::query(
            "SELECT id, username, display_name, disabled, must_change_password
             FROM users WHERE username = ? AND deleted = 0",
        )
        .bind(username.as_str())
        .fetch_optional(self.pool())
        .await?
        .as_ref()
        .map(user_from_row)
        .transpose()
    }

    /// The user with `id` (not deleted), if any.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn user(&self, id: UserId) -> Result<Option<StoredUser>, StorageError> {
        sqlx::query(
            "SELECT id, username, display_name, disabled, must_change_password
             FROM users WHERE id = ? AND deleted = 0",
        )
        .bind(id_to_sql(id))
        .fetch_optional(self.pool())
        .await?
        .as_ref()
        .map(user_from_row)
        .transpose()
    }

    /// Every ID and username used here, deleted people's too (a new account takes neither).
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn every_username(&self) -> Result<Vec<(UserId, Username)>, StorageError> {
        sqlx::query("SELECT id, username FROM users")
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(|row| {
                let id = id_from_sql(row.try_get("id")?, "users.id")?;
                let name: String = row.try_get("username")?;
                let username = Username::parse(&name).map_err(|_| StorageError::InvalidValue {
                    column: "users.username",
                })?;
                Ok((id, username))
            })
            .collect()
    }

    /// Every user, deleted ones too (records still name them), by username, each with
    /// whether they're deleted.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn every_user(&self) -> Result<Vec<(StoredUser, bool)>, StorageError> {
        sqlx::query(
            "SELECT id, username, display_name, disabled, must_change_password, deleted
             FROM users ORDER BY username",
        )
        .fetch_all(self.pool())
        .await?
        .iter()
        .map(|row| Ok((user_from_row(row)?, row.try_get::<bool, _>("deleted")?)))
        .collect()
    }

    /// Every user (not deleted), by username.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn users(&self) -> Result<Vec<StoredUser>, StorageError> {
        sqlx::query(
            "SELECT id, username, display_name, disabled, must_change_password
             FROM users WHERE deleted = 0 ORDER BY username",
        )
        .fetch_all(self.pool())
        .await?
        .iter()
        .map(user_from_row)
        .collect()
    }

    /// How many users exist (not deleted). Zero means the first Admin hasn't been set up.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn user_count(&self) -> Result<i64, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT count(*) FROM users WHERE deleted = 0")
                .fetch_one(self.pool())
                .await?,
        )
    }

    /// Stores (or replaces) a user's password hash.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails (e.g. the user doesn't exist).
    pub async fn set_password_hash(
        &self,
        user: UserId,
        password_hash: &str,
        now: UnixMillis,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO user_passwords (user_id, password_hash, changed_at_ms) VALUES (?, ?, ?)
             ON CONFLICT (user_id) DO UPDATE SET
                 password_hash = excluded.password_hash, changed_at_ms = excluded.changed_at_ms",
        )
        .bind(id_to_sql(user))
        .bind(password_hash)
        .bind(now.as_millis())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Sets (or with `None`, clears) the PIN hash a user enters Admin mode with (phaseplan-6.md
    /// 4e). Only for a user with a password.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails.
    pub async fn set_admin_pin_hash(
        &self,
        user: UserId,
        pin_hash: Option<&str>,
    ) -> Result<(), StorageError> {
        sqlx::query("UPDATE user_passwords SET admin_pin_hash = ? WHERE user_id = ?")
            .bind(pin_hash)
            .bind(id_to_sql(user))
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// The PIN hash a user enters Admin mode with, if they chose one.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails.
    pub async fn admin_pin_hash(&self, user: UserId) -> Result<Option<String>, StorageError> {
        Ok(sqlx::query_scalar::<_, Option<String>>(
            "SELECT admin_pin_hash FROM user_passwords WHERE user_id = ?",
        )
        .bind(id_to_sql(user))
        .fetch_optional(self.pool())
        .await?
        .flatten())
    }

    /// A user's password hash, if they have one.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn password_hash(&self, user: UserId) -> Result<Option<String>, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT password_hash FROM user_passwords WHERE user_id = ?")
                .bind(id_to_sql(user))
                .fetch_optional(self.pool())
                .await?,
        )
    }
}

// --- Role grants -------------------------------------------------------------------------

/// Writes the `role_grants` table for the command pipeline.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoleGrantWriter;

impl RecordWriter<RoleGrant> for RoleGrantWriter {
    async fn create(
        &self,
        connection: &mut SqliteConnection,
        id: Id<RoleGrant>,
        values: &RoleGrantPatch,
        sequence: i64,
    ) -> Result<(), StorageError> {
        let target = target_to_sql(required(values.target, "target")?);
        sqlx::query(
            "INSERT INTO role_grants
                 (id, user_id, target_kind, target_asset, target_group, role, custom_role,
                  sequence)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id_to_sql(id))
        .bind(id_to_sql(required(values.user, "user")?))
        .bind(target.kind)
        .bind(target.asset)
        .bind(target.group)
        .bind(role_to_sql(required(values.role, "role")?))
        .bind(values.custom_role.map(id_to_sql))
        .bind(sequence)
        .execute(connection)
        .await?;
        Ok(())
    }

    /// Grants aren't edited (a role change is a delete plus a create), but a create that
    /// arrives for an existing grant is applied field by field, like any record.
    async fn update(
        &self,
        connection: &mut SqliteConnection,
        id: Id<RoleGrant>,
        patch: &RoleGrantPatch,
        sequence: i64,
    ) -> Result<(), StorageError> {
        let target = patch.target.map(target_to_sql);
        sqlx::query(
            "UPDATE role_grants SET
                 user_id = coalesce(?, user_id),
                 target_kind = coalesce(?, target_kind),
                 target_asset = CASE WHEN ? THEN ? ELSE target_asset END,
                 target_group = CASE WHEN ? THEN ? ELSE target_group END,
                 role = coalesce(?, role),
                 custom_role = coalesce(?, custom_role),
                 sequence = ?
             WHERE id = ?",
        )
        .bind(patch.user.map(id_to_sql))
        .bind(target.as_ref().map(|target| target.kind))
        .bind(target.is_some())
        .bind(target.as_ref().and_then(|target| target.asset.clone()))
        .bind(target.is_some())
        .bind(target.and_then(|target| target.group))
        .bind(patch.role.map(role_to_sql))
        .bind(patch.custom_role.map(id_to_sql))
        .bind(sequence)
        .bind(id_to_sql(id))
        .execute(connection)
        .await?;
        Ok(())
    }

    async fn delete(
        &self,
        connection: &mut SqliteConnection,
        id: Id<RoleGrant>,
        sequence: i64,
    ) -> Result<(), StorageError> {
        sqlx::query("UPDATE role_grants SET deleted = 1, sequence = ? WHERE id = ?")
            .bind(sequence)
            .bind(id_to_sql(id))
            .execute(connection)
            .await?;
        Ok(())
    }
}

/// A grant, read with its custom role's permissions as they are now (#091; none if that role
/// has been removed). Each query writes out the same join (sqlx takes only literal SQL).
fn grant_from_row(row: &SqliteRow) -> Result<(RoleGrantId, RoleGrant), StorageError> {
    let role: String = row.try_get("role")?;
    let custom = match row.try_get::<Option<&[u8]>, _>("custom_role")? {
        Some(bytes) => Some(domain::access::CustomGrant {
            role: id_from_sql(bytes, "role_grants.custom_role")?,
            permissions: row
                .try_get::<Option<String>, _>("custom_permissions")?
                .map(|text| json_from_sql(&text, "custom_roles.permissions"))
                .transpose()?
                .unwrap_or_default(),
        }),
        None => None,
    };
    Ok((
        id_from_sql(row.try_get::<&[u8], _>("id")?, "role_grants.id")?,
        RoleGrant {
            user: id_from_sql(row.try_get::<&[u8], _>("user_id")?, "role_grants.user_id")?,
            target: target_from_row(row)?,
            role: role_from_sql(&role)?,
            custom,
        },
    ))
}

impl Database {
    /// One user's grants (not deleted).
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn grants_for(
        &self,
        user: UserId,
    ) -> Result<Vec<(RoleGrantId, RoleGrant)>, StorageError> {
        sqlx::query(
            "SELECT g.id, g.user_id, g.target_kind, g.target_asset, g.target_group, g.role,
                    g.custom_role, c.permissions AS custom_permissions
             FROM role_grants g
             LEFT JOIN custom_roles c ON c.id = g.custom_role AND c.deleted = 0
             WHERE g.user_id = ? AND g.deleted = 0",
        )
        .bind(id_to_sql(user))
        .fetch_all(self.pool())
        .await?
        .iter()
        .map(grant_from_row)
        .collect()
    }

    /// Everyone's grants (not deleted), e.g. for the always-one-Admin check.
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn all_grants(&self) -> Result<Vec<(RoleGrantId, RoleGrant)>, StorageError> {
        sqlx::query(
            "SELECT g.id, g.user_id, g.target_kind, g.target_asset, g.target_group, g.role,
                    g.custom_role, c.permissions AS custom_permissions
             FROM role_grants g
             LEFT JOIN custom_roles c ON c.id = g.custom_role AND c.deleted = 0
             WHERE g.deleted = 0",
        )
        .fetch_all(self.pool())
        .await?
        .iter()
        .map(grant_from_row)
        .collect()
    }
}

// --- Sessions ----------------------------------------------------------------------------

/// A signed-in session, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// SHA-256 of the session token.
    pub token_hash: [u8; 32],
    /// Who.
    pub user: UserId,
    /// The device it acts as.
    pub device: DeviceId,
    /// When it started.
    pub created_at: UnixMillis,
    /// When it was last used.
    pub last_used: UnixMillis,
    /// When it ends unless used again.
    pub expires_at: UnixMillis,
    /// The mode it's in.
    pub active_mode: ActiveMode,
}

/// Stores `session` on `connection` (a plain connection or a transaction's).
pub(crate) async fn insert_session_on(
    connection: &mut SqliteConnection,
    session: &Session,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO sessions
             (token_hash, user_id, device_id, created_at_ms, last_used_ms, expires_at_ms, active_mode)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(session.token_hash.to_vec())
    .bind(id_to_sql(session.user))
    .bind(id_to_sql(session.device))
    .bind(session.created_at.as_millis())
    .bind(session.last_used.as_millis())
    .bind(session.expires_at.as_millis())
    .bind(mode_to_sql(session.active_mode))
    .execute(connection)
    .await?;
    Ok(())
}

fn session_from_row(row: &SqliteRow) -> Result<Session, StorageError> {
    let token_hash: &[u8] = row.try_get("token_hash")?;
    let mode: String = row.try_get("active_mode")?;
    Ok(Session {
        token_hash: token_hash
            .try_into()
            .map_err(|_| StorageError::InvalidValue {
                column: "token_hash",
            })?,
        user: id_from_sql(row.try_get::<&[u8], _>("user_id")?, "sessions.user_id")?,
        device: id_from_sql(row.try_get::<&[u8], _>("device_id")?, "sessions.device_id")?,
        created_at: UnixMillis::from_millis(row.try_get("created_at_ms")?),
        last_used: UnixMillis::from_millis(row.try_get("last_used_ms")?),
        expires_at: UnixMillis::from_millis(row.try_get("expires_at_ms")?),
        active_mode: mode_from_sql(&mode)?,
    })
}

impl Database {
    /// Stores a new session on a device that's already stored (a new device and its first
    /// session go together: [`Database::insert_device_with_session`]).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails (e.g. the device isn't stored).
    pub async fn insert_session(&self, session: &Session) -> Result<(), StorageError> {
        let mut connection = self.pool().acquire().await?;
        insert_session_on(&mut connection, session).await
    }

    /// The session with this token hash, if it exists (expired or not; the caller decides).
    ///
    /// # Errors
    ///
    /// [`StorageError`] if the query fails or a stored value is invalid.
    pub async fn session(&self, token_hash: [u8; 32]) -> Result<Option<Session>, StorageError> {
        sqlx::query(
            "SELECT token_hash, user_id, device_id, created_at_ms, last_used_ms, expires_at_ms, active_mode
             FROM sessions WHERE token_hash = ?",
        )
        .bind(token_hash.to_vec())
        .fetch_optional(self.pool())
        .await?
        .as_ref()
        .map(session_from_row)
        .transpose()
    }

    /// Records a use of the session (when, and its new end) and of its device.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn touch_session(
        &self,
        token_hash: [u8; 32],
        now: UnixMillis,
        expires_at: UnixMillis,
    ) -> Result<(), StorageError> {
        let mut transaction = self.pool().begin().await?;
        sqlx::query("UPDATE sessions SET last_used_ms = ?, expires_at_ms = ? WHERE token_hash = ?")
            .bind(now.as_millis())
            .bind(expires_at.as_millis())
            .bind(token_hash.to_vec())
            .execute(&mut *transaction)
            .await?;
        // Its device was used too (Settings -> Devices shows when).
        sqlx::query(
            "UPDATE devices SET last_seen_ms = ?
             WHERE id = (SELECT device_id FROM sessions WHERE token_hash = ?)",
        )
        .bind(now.as_millis())
        .bind(token_hash.to_vec())
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Changes the session's active mode.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn set_session_mode(
        &self,
        token_hash: [u8; 32],
        mode: ActiveMode,
    ) -> Result<(), StorageError> {
        sqlx::query("UPDATE sessions SET active_mode = ? WHERE token_hash = ?")
            .bind(mode_to_sql(mode))
            .bind(token_hash.to_vec())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Ends one session (sign out).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn delete_session(&self, token_hash: [u8; 32]) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(token_hash.to_vec())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Ends every session of a user (disabled, deleted, or password reset), and returns how
    /// many ended.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn delete_sessions_of(&self, user: UserId) -> Result<u64, StorageError> {
        Ok(sqlx::query("DELETE FROM sessions WHERE user_id = ?")
            .bind(id_to_sql(user))
            .execute(self.pool())
            .await?
            .rows_affected())
    }

    /// Ends every session of a user except one (e.g. after they change their password),
    /// and returns how many ended.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn delete_other_sessions_of(
        &self,
        user: UserId,
        keep: [u8; 32],
    ) -> Result<u64, StorageError> {
        Ok(
            sqlx::query("DELETE FROM sessions WHERE user_id = ? AND token_hash != ?")
                .bind(id_to_sql(user))
                .bind(keep.to_vec())
                .execute(self.pool())
                .await?
                .rows_affected(),
        )
    }

    /// Removes sessions that ended before `now`, and returns how many.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlx`] if the query fails.
    pub async fn delete_expired_sessions(&self, now: UnixMillis) -> Result<u64, StorageError> {
        Ok(sqlx::query("DELETE FROM sessions WHERE expires_at_ms <= ?")
            .bind(now.as_millis())
            .execute(self.pool())
            .await?
            .rows_affected())
    }
}
