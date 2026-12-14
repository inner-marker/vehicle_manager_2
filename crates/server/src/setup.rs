//! First-Admin setup with a one-time code (decision #028).
//!
//! While the server has no users, each start makes a new **setup code** and writes it to the
//! log, where only someone with access to the NAS can read it. The first person to enter it,
//! with a username and password, becomes the household's Admin (Admin on all assets). After
//! that the code stops working, and no new one is made.
//!
//! The code is 16 characters (`crate::codes`), shown in groups of 4: `K7QM-4XRT-9PWD-H2CN`. It's kept in memory only, so it never
//! reaches the database or a snapshot. Entry ignores case, dashes, and spaces.

use std::sync::Mutex;

use domain::access::{GrantTarget, Role, RoleGrant, RoleGrantPatch};
use domain::command::Change;
use domain::id::DeviceId;
use domain::log_area;
use domain::time::Clock;
use domain::user::{
    DisplayNameError, PasswordError, User, UserId, UserPatch, Username, UsernameError,
    check_display_name, check_new_password,
};
use storage::Database;
use storage::users::{RoleGrantWriter, UserWriter};
use subtle::ConstantTimeEq;

use crate::codes::{group_by_four, random_code};
use crate::commands::{ApplyError, issue};
use crate::health::Health;
use crate::ids::new_id;
use crate::passwords::hash_password;
use domain::secret::Secret;

/// Characters in a code.
const CODE_CHARS: usize = 16;

/// The current code (normalized: uppercase, no dashes), while setup is open.
static CODE: Mutex<Option<String>> = Mutex::new(None);

/// A code the app that started this server gave it (standalone mode, phaseplan-6.md 7b), used
/// in place of a random one, normalized.
static GIVEN_CODE: Mutex<Option<String>> = Mutex::new(None);

/// One setup at a time, so two people entering the code at once can't both become Admin.
static SETUP_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// What the person setting up the server entered.
#[derive(Clone)]
pub struct SetupRequest {
    /// The setup code from the server log.
    pub code: Secret,
    /// The Admin's username.
    pub username: String,
    /// The Admin's display name.
    pub display_name: String,
    /// The Admin's password.
    pub password: Secret,
}

// Never prints the code or password.
impl core::fmt::Debug for SetupRequest {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("SetupRequest")
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

/// Why setup failed.
#[derive(Debug)]
pub enum SetupError {
    /// A user already exists.
    AlreadySetUp,
    /// The code is wrong (or setup isn't open).
    WrongCode,
    /// The username breaks a rule.
    InvalidUsername(UsernameError),
    /// The display name breaks a rule.
    InvalidDisplayName(DisplayNameError),
    /// The password breaks a rule.
    InvalidPassword(PasswordError),
    /// The database, randomness, or hashing failed; see the log.
    Unavailable,
}

/// Why a code given by the app was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GivenCodeError {
    /// Not 16 characters from the codes' alphabet (`crate::codes::ALPHABET`).
    NotACode,
}

impl core::fmt::Display for GivenCodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotACode => {
                formatter.write_str("a setup code is 16 characters from the codes' alphabet")
            }
        }
    }
}

/// Uses `code` as the setup code from now on, in place of a random one (standalone mode: the
/// desktop app that starts this server gives it, so the person never reads a log). Case,
/// dashes, and spaces are ignored, as when it's typed.
///
/// # Errors
///
/// [`GivenCodeError::NotACode`] if it isn't a code this server would make.
pub fn give_code(code: &Secret) -> Result<(), GivenCodeError> {
    let normalized = normalize(code.expose());
    let is_code = normalized.len() == CODE_CHARS
        && normalized
            .bytes()
            .all(|byte| crate::codes::ALPHABET.contains(&byte));
    if !is_code {
        return Err(GivenCodeError::NotACode);
    }
    *GIVEN_CODE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(normalized);
    Ok(())
}

/// The code given by the app, if any.
fn given_code() -> Option<String> {
    GIVEN_CODE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Opens setup if there are no users: makes a new code, logs it, and returns it formatted.
/// Returns `None` (and closes setup) if users exist. A code the app gave ([`give_code`]) is
/// used instead, and not logged: the app's own log holds this server's output.
pub fn open_if_needed(user_count: i64) -> Option<String> {
    if user_count > 0 {
        set_code(None);
        return None;
    }
    if let Some(code) = given_code() {
        let shown = group_by_four(&code);
        set_code(Some(code));
        tracing::info!(target: log_area::AUTH, "no users yet: setup is open with the code the app gave");
        return Some(shown);
    }
    let code = match new_code() {
        Ok(code) => code,
        Err(error) => {
            tracing::error!(target: log_area::AUTH, %error, "can't make a setup code");
            return None;
        }
    };
    let shown = group_by_four(&code);
    set_code(Some(code));
    // Deliberately logged, to the console only (`docker logs`, never the log files): reading it
    // (NAS access) is what proves you may set it up.
    tracing::warn!(target: log_area::AUTH, console_only = true, setup_code = %shown, "no users yet: create the first Admin in the app with this setup code");
    Some(shown)
}

/// Whether setup is open (no Admin yet).
#[must_use]
pub fn is_open() -> bool {
    lock_code().is_some()
}

/// Creates the first Admin, if `code` is right and no user exists yet, and returns their ID.
/// The server makes the commands itself (`device` is its own device ID); `health` is the
/// server's current health (an unhealthy server writes nothing).
///
/// # Errors
///
/// [`SetupError`]; the code stays valid after a mistake in the username or password.
pub async fn create_first_admin(
    database: &Database,
    device: DeviceId,
    health: Health,
    clock: &(dyn Clock + Sync),
    request: SetupRequest,
) -> Result<UserId, SetupError> {
    let SetupRequest {
        code,
        username,
        display_name,
        password,
    } = request;
    let _one_at_a_time = SETUP_LOCK.lock().await;
    if database
        .user_count()
        .await
        .map_err(|_| SetupError::Unavailable)?
        > 0
    {
        return Err(SetupError::AlreadySetUp);
    }
    if !code_matches(code.expose()) {
        tracing::debug!(target: log_area::AUTH, "setup refused: wrong code");
        return Err(SetupError::WrongCode);
    }
    let username = Username::parse(&username).map_err(SetupError::InvalidUsername)?;
    let display_name = check_display_name(&display_name).map_err(SetupError::InvalidDisplayName)?;
    check_new_password(password.expose()).map_err(SetupError::InvalidPassword)?;
    let hash = hash_password(password)
        .await
        .map_err(|_| SetupError::Unavailable)?;

    let user_id: UserId = new_id(clock.now()).map_err(|_| SetupError::Unavailable)?;
    let user = User {
        username,
        display_name,
        disabled: false,
        must_change_password: false,
    };
    let grant = RoleGrant {
        custom: None,
        user: user_id,
        target: GrantTarget::AllAssets,
        role: Role::Admin,
    };
    let grant_id = new_id(clock.now()).map_err(|_| SetupError::Unavailable)?;
    let create_user = Change::Create {
        id: user_id,
        values: UserPatch::all(user),
    };
    let create_grant = Change::Create {
        id: grant_id,
        values: RoleGrantPatch::all(grant),
    };
    issue(
        database,
        &UserWriter,
        create_user,
        device,
        None,
        health,
        clock,
    )
    .await
    .map_err(|error| unavailable(&error))?;
    issue(
        database,
        &RoleGrantWriter,
        create_grant,
        device,
        None,
        health,
        clock,
    )
    .await
    .map_err(|error| unavailable(&error))?;
    database
        .set_password_hash(user_id, &hash, clock.now())
        .await
        .map_err(|_| SetupError::Unavailable)?;

    set_code(None);
    tracing::info!(target: log_area::AUTH, user = %user_id, "first Admin created; setup closed");
    Ok(user_id)
}

fn unavailable(error: &ApplyError) -> SetupError {
    tracing::error!(target: log_area::AUTH, %error, "setup failed");
    SetupError::Unavailable
}

/// Whether `entered` is the open setup code (setup step 1 checks it before asking for the
/// account; step 2 sends it again and [`create_first_admin`] checks it again).
#[must_use]
pub fn code_is_valid(entered: &str) -> bool {
    code_matches(entered)
}

/// Whether `entered` matches the open code: case, dashes, and spaces ignored; constant time.
fn code_matches(entered: &str) -> bool {
    let entered = normalize(entered);
    lock_code()
        .as_deref()
        .is_some_and(|code| bool::from(code.as_bytes().ct_eq(entered.as_bytes())))
}

/// Uppercase, without dashes or whitespace.
fn normalize(code: &str) -> String {
    code.chars()
        .filter(|character| *character != '-' && !character.is_whitespace())
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

/// A new random code (normalized form).
fn new_code() -> Result<String, getrandom::Error> {
    random_code(CODE_CHARS)
}

/// Closes setup (a rebuild brought the household's people in, 7b).
pub fn close() {
    set_code(None);
}

fn set_code(code: Option<String>) {
    *CODE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = code;
}

fn lock_code() -> std::sync::MutexGuard<'static, Option<String>> {
    CODE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_given_code_must_be_one_this_server_would_make() {
        assert_eq!(
            give_code(&Secret::new("K7QM-4XRT-9PWD".to_owned())),
            Err(GivenCodeError::NotACode)
        );
        // `0` and `O` look alike, so codes never use them.
        assert_eq!(
            give_code(&Secret::new("K7QM-4XRT-9PWD-H2C0".to_owned())),
            Err(GivenCodeError::NotACode)
        );
    }

    #[test]
    fn codes_are_entered_loosely() {
        assert_eq!(normalize(" k7qm-4xrt 9pwd-h2cn "), "K7QM4XRT9PWDH2CN");
        assert_eq!(new_code().unwrap().len(), CODE_CHARS);
    }
}
