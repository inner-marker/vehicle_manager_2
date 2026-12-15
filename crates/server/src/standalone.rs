//! Standalone mode (phaseplan-6.md 7b, decision #094): this server program, started by a
//! desktop app on the same computer, serving only that app.
//!
//! The desktop app starts it with `VEHICLEMANAGER_STANDALONE=1` and its data folder, and:
//! - **Listens on 127.0.0.1 only** ([`check_listen_address`]): any other address is refused at
//!   start, so nothing beyond this computer can reach it.
//! - **Takes its setup code from the app** ([`take_setup_code`]), as the first line on its
//!   input: never an environment variable, which other programs on the computer can read.
//!   The person sets up without reading a log.
//! - **Exits when its input closes** ([`exit_when_closed`]): the app quit or crashed, so no
//!   server is left running without it.
//! - **Snapshots before an update** ([`snapshot_before_update`]): the build that last opened
//!   the database is kept in [`LAST_BUILD_FILE_NAME`] beside it; another build means a snapshot
//!   before the migrations run. The daily snapshot is the server's nightly job, which runs
//!   soon after start when it was missed (`crate::jobs`), so it's taken **each day the
//!   computer is used**; the newest [`SNAPSHOTS_KEPT`] of both kinds are kept.
//! - **No email** (sub-plan 03): the app leaves it off.

use std::io::{BufRead, Read};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use domain::log_area;
use domain::secret::Secret;
use domain::time::UnixMillis;
use storage::snapshot::{rotate_snapshots, snapshot_unopened, verify_snapshot};

use crate::jobs::SNAPSHOTS_KEPT;
use crate::setup::{self, GivenCodeError};
use crate::startup::ServerPaths;

/// The environment variable that turns standalone mode on (`1`), without the app prefix.
pub const STANDALONE_ENV_NAME: &str = "STANDALONE";

/// The file, in the data folder, naming the build that last opened the database.
pub const LAST_BUILD_FILE_NAME: &str = "last-build.txt";

/// This build's name, once standalone mode is on.
static THIS_BUILD: OnceLock<String> = OnceLock::new();

/// Why standalone mode couldn't start. The server stops: the app reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StandaloneError {
    /// The listening address isn't this computer's own.
    NotLoopback(String),
    /// The app didn't send a setup code before closing its input.
    NoSetupCode,
    /// What the app sent isn't a setup code.
    SetupCode(GivenCodeError),
    /// The input or a file couldn't be read or written.
    Io(String),
    /// The snapshot before an update failed.
    Snapshot(String),
}

impl core::fmt::Display for StandaloneError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotLoopback(address) => {
                write!(
                    formatter,
                    "standalone mode listens on this computer only, not {address}"
                )
            }
            Self::NoSetupCode => formatter.write_str("no setup code from the app"),
            Self::SetupCode(error) => write!(formatter, "the app's setup code: {error}"),
            Self::Io(error) => write!(formatter, "input or file error: {error}"),
            Self::Snapshot(error) => {
                write!(formatter, "snapshot before the update failed: {error}")
            }
        }
    }
}

/// Whether the environment variable's value asks for standalone mode: exactly `1`.
#[must_use]
pub fn is_requested(value: Option<&str>) -> bool {
    value == Some("1")
}

/// Turns standalone mode on for this run; `this_build` names the build (its version and
/// commit), for [`snapshot_before_update`]. A second call keeps the first.
pub fn set_on(this_build: String) {
    let _ = THIS_BUILD.set(this_build);
}

/// Whether this server runs in standalone mode.
#[must_use]
pub fn is_on() -> bool {
    THIS_BUILD.get().is_some()
}

/// Checks the address the server will listen on (Dioxus's `IP` setting): unset means
/// 127.0.0.1, Dioxus's default; otherwise it must be a loopback address.
///
/// # Errors
///
/// [`StandaloneError::NotLoopback`] for any other address, or one that doesn't parse.
pub fn check_listen_address(ip: Option<&str>) -> Result<(), StandaloneError> {
    let Some(ip) = ip.filter(|ip| !ip.is_empty()) else {
        return Ok(());
    };
    match ip.parse::<IpAddr>() {
        Ok(address) if address.is_loopback() => Ok(()),
        _ => Err(StandaloneError::NotLoopback(ip.to_owned())),
    }
}

/// Reads the setup code from the first line of `input` and gives it to setup
/// ([`setup::give_code`]).
///
/// # Errors
///
/// [`StandaloneError::NoSetupCode`] if the input ends first or the line is empty;
/// [`StandaloneError::SetupCode`] if it isn't a code; [`StandaloneError::Io`] if it can't be
/// read.
pub fn take_setup_code(input: &mut impl BufRead) -> Result<(), StandaloneError> {
    let mut line = String::new();
    input
        .read_line(&mut line)
        .map_err(|error| StandaloneError::Io(error.to_string()))?;
    let code = Secret::new(line.trim().to_owned());
    if code.expose().is_empty() {
        return Err(StandaloneError::NoSetupCode);
    }
    setup::give_code(&code).map_err(StandaloneError::SetupCode)
}

/// Starts a thread that reads `input` until it closes (or fails), then calls `on_closed`:
/// the app that started this server has quit or crashed.
///
/// # Errors
///
/// [`StandaloneError::Io`] if the thread can't be started.
pub fn exit_when_closed(
    mut input: impl Read + Send + 'static,
    on_closed: impl FnOnce() + Send + 'static,
) -> Result<std::thread::JoinHandle<()>, StandaloneError> {
    std::thread::Builder::new()
        .name("standalone-input".to_owned())
        .spawn(move || {
            // Nothing more is expected; anything sent is read and dropped.
            let mut buffer = [0_u8; 64];
            loop {
                match input.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(error) => {
                        tracing::warn!(target: log_area::APP, %error, "can't read from the app");
                        break;
                    }
                }
            }
            tracing::info!(target: log_area::APP, "the app closed this server's input; stopping");
            on_closed();
        })
        .map_err(|error| StandaloneError::Io(error.to_string()))
}

/// What [`snapshot_before_update`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeforeUpdate {
    /// No database yet: nothing to keep.
    FirstStart,
    /// The same build as last time: no snapshot.
    SameBuild,
    /// Another build: this snapshot was taken.
    Snapshot(PathBuf),
}

/// Before the database is opened: if a build other than `this_build` opened it last, takes a
/// snapshot (checked, the newest [`SNAPSHOTS_KEPT`] kept), then records `this_build`. Done
/// only in standalone mode, from `crate::startup::start`.
///
/// # Errors
///
/// [`StandaloneError::Snapshot`] if the snapshot failed or isn't healthy, and
/// [`StandaloneError::Io`] if a folder or [`LAST_BUILD_FILE_NAME`] can't be written; the
/// build isn't recorded then, so the next start tries again.
pub async fn snapshot_before_update(
    paths: &ServerPaths,
    this_build: &str,
    now: UnixMillis,
) -> Result<BeforeUpdate, StandaloneError> {
    let last_build_file = paths.data_dir.join(LAST_BUILD_FILE_NAME);
    let last_build = std::fs::read_to_string(&last_build_file).ok();
    if last_build.as_deref().map(str::trim) == Some(this_build) {
        return Ok(BeforeUpdate::SameBuild);
    }
    let found = snapshot_now(paths, now).await?;
    std::fs::create_dir_all(&paths.data_dir)
        .map_err(|error| StandaloneError::Io(error.to_string()))?;
    std::fs::write(&last_build_file, this_build)
        .map_err(|error| StandaloneError::Io(error.to_string()))?;
    tracing::info!(target: log_area::DATABASE, last = last_build.as_deref().map(str::trim), this = this_build, snapshot = matches!(found, BeforeUpdate::Snapshot(_)), "build recorded");
    Ok(found)
}

/// The snapshot itself: written, checked, and rotated.
async fn snapshot_now(
    paths: &ServerPaths,
    now: UnixMillis,
) -> Result<BeforeUpdate, StandaloneError> {
    let dir = &paths.snapshot_dir.path;
    if !paths
        .data_dir
        .join(storage::database::database_file_name())
        .exists()
    {
        return Ok(BeforeUpdate::FirstStart);
    }
    if paths.snapshot_dir.create_if_missing {
        std::fs::create_dir_all(dir).map_err(|error| StandaloneError::Io(error.to_string()))?;
    }
    let Some(path) = snapshot_unopened(&paths.data_dir, dir, now)
        .await
        .map_err(|error| StandaloneError::Snapshot(error.to_string()))?
    else {
        return Ok(BeforeUpdate::FirstStart);
    };
    check_snapshot(&path).await?;
    match rotate_snapshots(dir, SNAPSHOTS_KEPT) {
        Ok(removed) => {
            tracing::debug!(target: log_area::DATABASE, removed = removed.len(), "old snapshots removed");
        }
        // The new snapshot is good; too many old ones only costs space.
        Err(error) => {
            tracing::warn!(target: log_area::DATABASE, %error, "can't remove old snapshots");
        }
    }
    tracing::info!(target: log_area::DATABASE, path = %path.display(), "snapshot before an update");
    Ok(BeforeUpdate::Snapshot(path))
}

/// A snapshot that isn't healthy is removed, so it's never mistaken for a good one.
async fn check_snapshot(path: &Path) -> Result<(), StandaloneError> {
    let problems = verify_snapshot(path)
        .await
        .map_err(|error| StandaloneError::Snapshot(error.to_string()))?;
    if problems.is_empty() {
        return Ok(());
    }
    let _ = std::fs::remove_file(path);
    Err(StandaloneError::Snapshot(format!(
        "{} integrity problems",
        problems.len()
    )))
}

/// The build recorded by `set_on`, for `crate::startup::start`.
pub(crate) fn this_build() -> Option<&'static str> {
    THIS_BUILD.get().map(String::as_str)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use storage::{Database, NewDatabaseIds};

    use super::*;

    const NOW: UnixMillis = UnixMillis::from_millis(1_700_000_000_000);

    #[test]
    fn only_a_one_turns_it_on() {
        assert!(is_requested(Some("1")));
        assert!(!is_requested(Some("true")));
        assert!(!is_requested(Some("")));
        assert!(!is_requested(None));
    }

    #[test]
    fn it_listens_on_this_computer_only() {
        assert_eq!(check_listen_address(None), Ok(()));
        assert_eq!(check_listen_address(Some("")), Ok(()));
        assert_eq!(check_listen_address(Some("127.0.0.1")), Ok(()));
        assert_eq!(check_listen_address(Some("::1")), Ok(()));
        for address in ["0.0.0.0", "192.168.1.20", "::", "localhost"] {
            assert_eq!(
                check_listen_address(Some(address)),
                Err(StandaloneError::NotLoopback(address.to_owned())),
                "{address}"
            );
        }
    }

    #[test]
    fn no_code_or_a_wrong_one_is_refused() {
        assert_eq!(
            take_setup_code(&mut Cursor::new("")),
            Err(StandaloneError::NoSetupCode)
        );
        assert_eq!(
            take_setup_code(&mut Cursor::new("\n")),
            Err(StandaloneError::NoSetupCode)
        );
        assert_eq!(
            take_setup_code(&mut Cursor::new("hello\n")),
            Err(StandaloneError::SetupCode(GivenCodeError::NotACode))
        );
    }

    #[test]
    fn it_stops_when_the_app_closes_its_input() {
        let closed = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&closed);
        let thread = exit_when_closed(Cursor::new(b"stray bytes".to_vec()), move || {
            flag.store(true, Ordering::SeqCst);
        })
        .unwrap();
        thread.join().unwrap();
        assert!(closed.load(Ordering::SeqCst));
    }

    fn paths(data: &Path) -> ServerPaths {
        ServerPaths::new(data.to_path_buf(), None)
    }

    async fn make_database(data: &Path) {
        let ids = NewDatabaseIds {
            database_id: domain::test_support::test_id(1),
            server_device_id: domain::test_support::test_id(2),
        };
        let (database, _) = Database::open(data, NOW, ids).await.unwrap();
        database.close().await;
    }

    fn snapshots_in(paths: &ServerPaths) -> usize {
        std::fs::read_dir(&paths.snapshot_dir.path).map_or(0, Iterator::count)
    }

    #[tokio::test]
    async fn a_first_start_records_the_build_with_nothing_to_keep() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(&temp.path().join("standalone"));

        let found = snapshot_before_update(&paths, "0.6.0 abc1234", NOW)
            .await
            .unwrap();

        assert_eq!(found, BeforeUpdate::FirstStart);
        assert_eq!(
            std::fs::read_to_string(paths.data_dir.join(LAST_BUILD_FILE_NAME)).unwrap(),
            "0.6.0 abc1234"
        );
        assert_eq!(snapshots_in(&paths), 0);
    }

    #[tokio::test]
    async fn the_same_build_takes_no_snapshot_and_another_takes_one() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(temp.path());
        make_database(temp.path()).await;
        std::fs::write(temp.path().join(LAST_BUILD_FILE_NAME), "0.6.0 abc1234\n").unwrap();

        let same = snapshot_before_update(&paths, "0.6.0 abc1234", NOW)
            .await
            .unwrap();
        assert_eq!(same, BeforeUpdate::SameBuild);
        assert_eq!(snapshots_in(&paths), 0);

        let updated = snapshot_before_update(&paths, "0.6.1 def5678", NOW)
            .await
            .unwrap();
        let BeforeUpdate::Snapshot(path) = updated else {
            panic!("expected a snapshot, got {updated:?}");
        };
        assert!(path.starts_with(&paths.snapshot_dir.path));
        assert_eq!(verify_snapshot(&path).await.unwrap(), Vec::<String>::new());
        assert_eq!(
            std::fs::read_to_string(temp.path().join(LAST_BUILD_FILE_NAME)).unwrap(),
            "0.6.1 def5678"
        );
    }

    #[tokio::test]
    async fn a_database_from_before_standalone_builds_were_recorded_is_kept_too() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(temp.path());
        make_database(temp.path()).await;

        let found = snapshot_before_update(&paths, "0.6.0 abc1234", NOW)
            .await
            .unwrap();

        assert!(matches!(found, BeforeUpdate::Snapshot(_)), "{found:?}");
    }

    #[tokio::test]
    async fn only_the_newest_snapshots_are_kept() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(temp.path());
        make_database(temp.path()).await;
        for update in 0..10_i64 {
            let now = UnixMillis::from_millis(NOW.as_millis() + update * 86_400_000);
            snapshot_before_update(&paths, &format!("build {update}"), now)
                .await
                .unwrap();
        }
        assert_eq!(snapshots_in(&paths), SNAPSHOTS_KEPT);
    }
}
