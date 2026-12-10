//! Limits failed sign-ins (phaseplan-2.md milestone 2; lasting lockouts in phaseplan-6.md 4f, sub-plan
//! 04 §5.1): after [`MAX_FAILURES`] failures within [`WINDOW_MILLIS`] for one key, the key is
//! **locked**: for [`FIRST_LOCKOUT_MILLIS`] the first time, then twice as long each time it
//! locks again, up to [`LONGEST_LOCKOUT_MILLIS`]. A day without failures or a lockout starts
//! the doubling over.
//!
//! Keys are the username tried (`user:…`) and the client (`client:…`, where the request came
//! from), so guessing one person's password and spraying one password across many usernames
//! are both slowed. Wrong Admin-mode passwords and PINs, setup codes, and recovery codes count
//! too. A successful sign-in clears its username's key.
//!
//! **Kept in the database** (`sign_in_lockouts`) when made with [`LoginLimiter::load`], so a
//! restart doesn't clear it; [`LoginLimiter::new`] keeps it in memory only (tests).
//!
//! **One fixed log line per failure**, for `fail2ban` or `CrowdSec` (`docs/deploying-internet.md`):
//! `auth-failure client=<address> user=<username>` (`-` for one not known), at `warn`.

use std::collections::HashMap;
use std::sync::Mutex;

use domain::log_area;
use domain::time::UnixMillis;
use storage::Database;
use storage::sign_in_lockouts::StoredLockout;

/// Failures allowed within the window before the key locks.
pub const MAX_FAILURES: usize = 5;

/// The window: 15 minutes.
pub const WINDOW_MILLIS: i64 = 15 * 60 * 1000;

/// The first lockout: 15 minutes.
pub const FIRST_LOCKOUT_MILLIS: i64 = 15 * 60 * 1000;

/// The longest lockout, and how long without failures before the doubling starts over: a day.
pub const LONGEST_LOCKOUT_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// How long the lockout after `earlier` lockouts in a row lasts: 15 minutes, 30, 1 hour, … up
/// to a day.
#[must_use]
pub fn lockout_millis(earlier: u32) -> i64 {
    let doublings = earlier.min(16);
    FIRST_LOCKOUT_MILLIS
        .saturating_mul(1_i64 << doublings)
        .min(LONGEST_LOCKOUT_MILLIS)
}

/// One key's state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct KeyState {
    /// Failure times still in the window.
    failures: Vec<i64>,
    /// Locked until then.
    locked_until: Option<i64>,
    /// Lockouts in a row.
    lockouts: u32,
    /// The last failure.
    last_failure: i64,
}

impl KeyState {
    fn stored(&self, key: &str) -> StoredLockout {
        StoredLockout {
            key: key.to_owned(),
            failures: self.failures.clone(),
            locked_until_ms: self.locked_until,
            lockouts: self.lockouts,
            last_failure_ms: self.last_failure,
        }
    }

    /// When it last failed or its last lockout ended, whichever is later.
    fn quiet_since(&self) -> i64 {
        self.last_failure.max(self.locked_until.unwrap_or(i64::MIN))
    }

    /// Nothing left to remember: a day without failures or a lockout.
    fn is_stale(&self, now: i64) -> bool {
        now - self.quiet_since() >= LONGEST_LOCKOUT_MILLIS
    }

    /// Records a failure at `now`; locks the key if it reaches the limit.
    fn fail(&mut self, now: i64) {
        if self.is_stale(now) {
            self.lockouts = 0;
        }
        self.failures.retain(|time| now - time < WINDOW_MILLIS);
        self.failures.push(now);
        self.last_failure = now;
        if self.failures.len() >= MAX_FAILURES {
            self.locked_until = Some(now + lockout_millis(self.lockouts));
            self.lockouts = self.lockouts.saturating_add(1);
            self.failures.clear();
        }
    }
}

/// Failed sign-ins, per key.
#[derive(Debug, Default)]
pub struct LoginLimiter {
    keys: Mutex<HashMap<String, KeyState>>,
    /// Where it's kept, if anywhere.
    database: Option<Database>,
}

impl LoginLimiter {
    /// A limiter kept in memory only, with no failures recorded.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The limiter kept in `database`, as it was left (keys with nothing left to remember are
    /// forgotten).
    pub async fn load(database: Database, now: UnixMillis) -> Self {
        let stored = match database.lockouts().await {
            Ok(stored) => stored,
            Err(error) => {
                tracing::error!(target: log_area::AUTH, %error, "can't read the sign-in lockouts; starting without them");
                Vec::new()
            }
        };
        let mut keys = HashMap::new();
        for lockout in stored {
            let state = KeyState {
                failures: lockout.failures,
                locked_until: lockout.locked_until_ms,
                lockouts: lockout.lockouts,
                last_failure: lockout.last_failure_ms,
            };
            if state.is_stale(now.as_millis()) {
                if let Err(error) = database.delete_lockout(&lockout.key).await {
                    tracing::warn!(target: log_area::AUTH, %error, "can't forget an old sign-in lockout");
                }
            } else {
                keys.insert(lockout.key, state);
            }
        }
        tracing::info!(target: log_area::AUTH, keys = keys.len(), "sign-in lockouts loaded");
        Self {
            keys: Mutex::new(keys),
            database: Some(database),
        }
    }

    /// `Ok` if an attempt with these keys may go ahead; otherwise how many milliseconds until
    /// it may (the longest wait among the keys).
    ///
    /// # Errors
    ///
    /// The wait in milliseconds, if any key is locked.
    pub fn check(&self, keys: &[&str], now: UnixMillis) -> Result<(), i64> {
        let states = self.lock();
        keys.iter()
            .filter_map(|key| states.get(*key)?.locked_until)
            .map(|until| until - now.as_millis())
            .filter(|wait| *wait > 0)
            .max()
            .map_or(Ok(()), Err)
    }

    /// Records a failed attempt against each key, logs the fixed `auth-failure` line, and
    /// keeps the new state.
    pub async fn record_failure(&self, keys: &[&str], now: UnixMillis) {
        let changed: Vec<StoredLockout> = {
            let mut states = self.lock();
            keys.iter()
                .map(|key| {
                    let state = states.entry((*key).to_owned()).or_default();
                    state.fail(now.as_millis());
                    state.stored(key)
                })
                .collect()
        };
        tracing::warn!(target: log_area::AUTH, "{}", failure_line(keys));
        if let Some(database) = &self.database {
            for lockout in &changed {
                if let Err(error) = database.save_lockout(lockout).await {
                    tracing::error!(target: log_area::AUTH, %error, "can't keep a sign-in lockout");
                }
            }
        }
    }

    /// Forgets one key (after a successful sign-in).
    pub async fn clear(&self, key: &str) {
        let known = self.lock().remove(key).is_some();
        if known
            && let Some(database) = &self.database
            && let Err(error) = database.delete_lockout(key).await
        {
            tracing::error!(target: log_area::AUTH, %error, "can't clear a sign-in lockout");
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, KeyState>> {
        // A panic while holding the lock leaves plain data behind; keep using it.
        self.keys
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The fixed log line for a failure with these keys: `auth-failure client=… user=…`.
#[must_use]
pub fn failure_line(keys: &[&str]) -> String {
    let part = |prefix: &str| {
        keys.iter()
            .find_map(|key| key.strip_prefix(prefix))
            .map_or_else(|| "-".to_owned(), log_safe)
    };
    format!(
        "auth-failure client={} user={}",
        part("client:"),
        part("user:")
    )
}

/// A typed value made safe for one log line: letters, digits, and `.:_-@[]` kept, anything
/// else `?`, at most 64 characters (a username tried may be anything).
fn log_safe(value: &str) -> String {
    let safe: String = value
        .chars()
        .take(64)
        .map(|character| {
            if character.is_ascii_alphanumeric() || ".:_-@[]".contains(character) {
                character
            } else {
                '?'
            }
        })
        .collect();
    if safe.is_empty() {
        "-".to_owned()
    } else {
        safe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: UnixMillis = UnixMillis::from_millis(1_700_000_000_000);
    const MINUTE: i64 = 60_000;

    fn at(offset_millis: i64) -> UnixMillis {
        UnixMillis::from_millis(NOW.as_millis() + offset_millis)
    }

    #[tokio::test]
    async fn five_failures_lock_the_key_for_15_minutes() {
        let limiter = LoginLimiter::new();
        for minute in 0..5 {
            assert_eq!(limiter.check(&["user:jordan"], at(minute * MINUTE)), Ok(()));
            limiter
                .record_failure(&["user:jordan"], at(minute * MINUTE))
                .await;
        }
        // Locked from the fifth failure (minute 4) for 15 minutes.
        assert_eq!(
            limiter.check(&["user:jordan"], at(10 * MINUTE)),
            Err(9 * MINUTE)
        );
        assert_eq!(limiter.check(&["user:jordan"], at(19 * MINUTE)), Ok(()));
    }

    #[tokio::test]
    async fn each_lockout_doubles_up_to_a_day_and_a_quiet_day_starts_over() {
        let limiter = LoginLimiter::new();
        let mut now = 0;
        let mut lengths = Vec::new();
        for _ in 0..9 {
            for _ in 0..MAX_FAILURES {
                limiter.record_failure(&["client:phone"], at(now)).await;
            }
            let wait = limiter.check(&["client:phone"], at(now)).unwrap_err();
            lengths.push(wait / MINUTE);
            now += wait;
        }
        assert_eq!(lengths, [15, 30, 60, 120, 240, 480, 960, 1440, 1440]);
        // A day after the last lockout ends, it starts at 15 minutes again.
        now += LONGEST_LOCKOUT_MILLIS;
        for _ in 0..MAX_FAILURES {
            limiter.record_failure(&["client:phone"], at(now)).await;
        }
        assert_eq!(
            limiter.check(&["client:phone"], at(now)),
            Err(FIRST_LOCKOUT_MILLIS)
        );
    }

    #[tokio::test]
    async fn keys_are_independent_and_the_longest_wait_wins() {
        let limiter = LoginLimiter::new();
        for _ in 0..5 {
            limiter
                .record_failure(&["user:jordan", "client:phone"], NOW)
                .await;
        }

        assert!(limiter.check(&["user:other", "client:laptop"], NOW).is_ok());
        assert!(
            limiter.check(&["user:other", "client:phone"], NOW).is_err(),
            "same client"
        );
        assert!(
            limiter
                .check(&["user:jordan", "client:laptop"], NOW)
                .is_err(),
            "same user"
        );
    }

    #[tokio::test]
    async fn a_successful_sign_in_clears_that_users_failures() {
        let limiter = LoginLimiter::new();
        for _ in 0..5 {
            limiter.record_failure(&["user:jordan"], NOW).await;
        }
        limiter.clear("user:jordan").await;
        assert_eq!(limiter.check(&["user:jordan"], NOW), Ok(()));
    }

    #[test]
    fn the_log_line_has_a_fixed_form_and_nothing_unsafe() {
        assert_eq!(
            failure_line(&["user:jordan", "client:203.0.113.7"]),
            "auth-failure client=203.0.113.7 user=jordan"
        );
        assert_eq!(
            failure_line(&["client:direct"]),
            "auth-failure client=direct user=-"
        );
        assert_eq!(
            failure_line(&["user:bad name\nauth-failure client=1.2.3.4", "client:[::1]"]),
            "auth-failure client=[::1] user=bad?name?auth-failure?client?1.2.3.4"
        );
        assert_eq!(
            failure_line(&[&format!("user:{}", "a".repeat(100))]).len(),
            "auth-failure client=- user=".len() + 64
        );
    }
}
