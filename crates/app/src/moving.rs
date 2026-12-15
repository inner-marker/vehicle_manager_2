//! Moving this computer's records to a server (phaseplan-6.md 7f, decision #094, sketch 5A),
//! and removing them from this computer afterwards.
//!
//! The new server is a **fresh** one: set up, with nobody on it, and its setup code to hand.
//! The move uses the same routes as restoring a backup while setting up a server (6e), sent
//! straight to that server's address (this app's own server functions go to the server it
//! started with):
//!
//! 1. [`check`]: its handshake (reachable, the same API version) and its setup code
//!    (`/api/v1/setup/code`: right, and nobody set up there yet).
//! 2. A backup made here (6e's, originals included), downloaded into `standalone/` by the
//!    screen ([`moving_file`]), then [`send`] (the setup upload, streamed from the file),
//!    [`restore`] (restore at setup), and [`wait_restored`] until it's done.
//! 3. [`switch_to`]: the server saved as the one to use from the next start, and added to the
//!    recent servers. The temporary passwords the restore made are shown once.
//!
//! **Removing this computer's records** ([`remove_records`]) deletes `standalone/` and this
//! desktop's copy of them, once the app no longer uses this computer's server.

use std::path::{Path, PathBuf};
use std::time::Duration;

use dioxus::prelude::dioxus_fullstack::reqwest;
use domain::api::{
    API_VERSION, API_VERSION_HEADER, CheckSetupCodeOutcome, Handshake, ImportOutcome,
    RestoreOutcome, SETUP_CODE_HEADER, UploadToken,
};
use domain::i18n::{MessageId, messages};
use domain::log_area;
use domain::secret::Secret;
use domain::server_address::ServerAddress;
use domain::sync::TemporaryPassword;

use crate::settings::{self, KnownServer};

/// The backup being moved, while it's copied from this computer's server to the new one.
pub const MOVING_FILE_NAME: &str = "moving.zip";

/// How long a quick request (the handshake, the code) may take.
const QUICK: Duration = Duration::from_secs(15);

/// How often the restore is asked about.
const RESTORE_POLL: Duration = Duration::from_secs(2);

/// Why the move can't go on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveProblem {
    /// The server didn't answer (or didn't answer as this app's server does).
    Unreachable,
    /// The server speaks another API version: update the older one first.
    OtherVersion {
        /// The server's.
        server: u32,
    },
    /// Someone is set up there already: move vehicles one at a time with vehicle files.
    HasPeople,
    /// The setup code is wrong.
    WrongCode,
    /// Too many wrong codes: wait.
    TooManyAttempts {
        /// Seconds to wait.
        retry_after_seconds: i64,
    },
    /// The server refused the backup, or the restore failed there (nothing changed there).
    Refused,
}

impl MoveProblem {
    /// What the screen says.
    #[must_use]
    pub const fn message(&self) -> MessageId {
        match self {
            Self::Unreachable => messages::MOVE_SERVER_UNREACHABLE,
            Self::OtherVersion { .. } => messages::MOVE_SERVER_OTHER_VERSION,
            Self::HasPeople => messages::MOVE_SERVER_HAS_PEOPLE,
            Self::WrongCode => messages::MOVE_SERVER_WRONG_CODE,
            Self::TooManyAttempts { .. } => messages::MOVE_SERVER_TOO_MANY,
            Self::Refused => messages::MOVE_SERVER_REFUSED,
        }
    }
}

/// What's wrong with a server that gave `handshake`, if anything: only the same API version
/// reads this app's backup as it was written.
#[must_use]
pub const fn version_problem(handshake: &Handshake) -> Option<MoveProblem> {
    if handshake.api_version == API_VERSION {
        None
    } else {
        Some(MoveProblem::OtherVersion {
            server: handshake.api_version,
        })
    }
}

/// What's wrong with the setup code's answer, if anything.
#[must_use]
pub const fn code_problem(outcome: &CheckSetupCodeOutcome) -> Option<MoveProblem> {
    match outcome {
        CheckSetupCodeOutcome::Valid => None,
        CheckSetupCodeOutcome::WrongCode => Some(MoveProblem::WrongCode),
        CheckSetupCodeOutcome::AlreadySetUp => Some(MoveProblem::HasPeople),
        CheckSetupCodeOutcome::TooManyAttempts {
            retry_after_seconds,
        } => Some(MoveProblem::TooManyAttempts {
            retry_after_seconds: *retry_after_seconds,
        }),
    }
}

/// What's wrong with the restore's answer, if anything (`Started` and `Running` go on).
#[must_use]
pub const fn restore_problem(outcome: &RestoreOutcome) -> Option<MoveProblem> {
    match outcome {
        RestoreOutcome::Started | RestoreOutcome::Running | RestoreOutcome::Restored { .. } => None,
        RestoreOutcome::WrongCode => Some(MoveProblem::WrongCode),
        RestoreOutcome::TooManyAttempts {
            retry_after_seconds,
        } => Some(MoveProblem::TooManyAttempts {
            retry_after_seconds: *retry_after_seconds,
        }),
        RestoreOutcome::Refused { .. }
        | RestoreOutcome::NotAllowed
        | RestoreOutcome::Unavailable => Some(MoveProblem::Refused),
    }
}

/// `path` on `server`.
fn url(server: &ServerAddress, path: &str) -> String {
    format!("{}{path}", server.as_str().trim_end_matches('/'))
}

/// A server function on `server`, called with `body`; its answer.
async fn call<T: serde::de::DeserializeOwned>(
    server: &ServerAddress,
    path: &str,
    body: &serde_json::Value,
) -> Result<T, MoveProblem> {
    reqwest::Client::new()
        .post(url(server, path))
        .header(API_VERSION_HEADER, API_VERSION)
        .timeout(QUICK)
        .json(body)
        .send()
        .await
        .map_err(|error| unreachable(&error))?
        .json::<T>()
        .await
        .map_err(|error| unreachable(&error))
}

fn unreachable(error: &dyn std::fmt::Display) -> MoveProblem {
    tracing::warn!(target: log_area::STANDALONE, %error, "moving: the new server didn't answer");
    MoveProblem::Unreachable
}

/// Step ①: `server` answers, speaks this app's API version, and takes `code` with nobody set
/// up there yet.
///
/// # Errors
///
/// Why the move can't go to that server.
pub async fn check(server: &ServerAddress, code: &Secret) -> Result<(), MoveProblem> {
    let handshake = reqwest::Client::new()
        .get(url(server, "/api/v1/handshake"))
        .header(API_VERSION_HEADER, API_VERSION)
        .timeout(QUICK)
        .send()
        .await
        .map_err(|error| unreachable(&error))?
        .json::<Handshake>()
        .await
        .map_err(|error| unreachable(&error))?;
    if let Some(problem) = version_problem(&handshake) {
        return Err(problem);
    }
    let outcome: CheckSetupCodeOutcome = call(
        server,
        "/api/v1/setup/code",
        &serde_json::json!({ "code": code.expose() }),
    )
    .await?;
    code_problem(&outcome).map_or(Ok(()), Err)
}

/// Where the backup being moved is kept while it's copied: `standalone/moving.zip`.
#[must_use]
pub fn moving_file(data_folder: &Path) -> PathBuf {
    data_folder
        .join(crate::standalone::STANDALONE_DIR_NAME)
        .join(MOVING_FILE_NAME)
}

/// Step ②: sends the backup at `file` to `server` with its setup `code`, streamed from the
/// file; the upload's token.
///
/// # Errors
///
/// Unreachable, or the server refused it.
pub async fn send(
    server: &ServerAddress,
    code: &Secret,
    file: &Path,
) -> Result<UploadToken, MoveProblem> {
    let body = tokio::fs::File::open(file)
        .await
        .map_err(|error| unreachable(&error))?;
    let outcome = reqwest::Client::new()
        .post(url(server, domain::api::ARCHIVE_SETUP_UPLOAD_PATH))
        .header(API_VERSION_HEADER, API_VERSION)
        .header(SETUP_CODE_HEADER, code.expose().trim())
        .body(body)
        .send()
        .await
        .map_err(|error| unreachable(&error))?
        .json::<ImportOutcome>()
        .await
        .map_err(|error| unreachable(&error))?;
    match outcome {
        ImportOutcome::BackupReady { summary } => Ok(summary.upload),
        other @ (ImportOutcome::Ready { .. }
        | ImportOutcome::Imported { .. }
        | ImportOutcome::Cancelled
        | ImportOutcome::Refused { .. }
        | ImportOutcome::NotAllowed
        | ImportOutcome::Unavailable) => {
            tracing::warn!(target: log_area::STANDALONE, ?other, "moving: the new server refused the backup");
            Err(MoveProblem::Refused)
        }
    }
}

/// Step ②: starts restoring `upload` on `server`.
///
/// # Errors
///
/// Unreachable, a wrong code, or a refusal.
pub async fn restore(
    server: &ServerAddress,
    code: &Secret,
    upload: &UploadToken,
) -> Result<(), MoveProblem> {
    let outcome: RestoreOutcome = call(
        server,
        "/api/v1/archive/restore-at-setup",
        &serde_json::json!({ "code": code.expose(), "upload": upload }),
    )
    .await?;
    restore_problem(&outcome).map_or(Ok(()), Err)
}

/// Step ②: asks `server` how the restore of `upload` is going until it's done; the temporary
/// passwords and how many files were left out.
///
/// # Errors
///
/// The restore failed there, or the server stopped answering.
pub async fn wait_restored(
    server: &ServerAddress,
    upload: &UploadToken,
) -> Result<(Vec<TemporaryPassword>, usize), MoveProblem> {
    let mut unanswered = 0_u32;
    loop {
        tokio::time::sleep(RESTORE_POLL).await;
        let outcome: Result<RestoreOutcome, _> = call(
            server,
            "/api/v1/archive/restore-status",
            &serde_json::json!({ "upload": upload }),
        )
        .await;
        match outcome {
            Ok(RestoreOutcome::Restored {
                passwords,
                left_out,
            }) => return Ok((passwords, left_out)),
            Ok(RestoreOutcome::Started | RestoreOutcome::Running) => unanswered = 0,
            Ok(other) => return Err(restore_problem(&other).unwrap_or(MoveProblem::Refused)),
            // A minute without an answer: give up (the server may still finish).
            Err(problem) => {
                unanswered += 1;
                if unanswered >= 30 {
                    return Err(problem);
                }
            }
        }
    }
}

/// Step ③: `server` saved as the one to use from the next start, and added to the recent
/// servers. This computer's records stay until they're removed.
///
/// # Errors
///
/// The settings couldn't be written.
pub fn switch_to(data_folder: &Path, server: &ServerAddress) -> std::io::Result<()> {
    let address = server.as_str().to_owned();
    settings::update(data_folder, |saved| {
        saved.server_address = Some(address.clone());
        let entry = KnownServer {
            address: address.clone(),
            instance: None,
            database_id: None,
            last_used_ms: 0,
            standalone: false,
        };
        saved.servers = settings::with_known_server(std::mem::take(&mut saved.servers), entry);
    })?;
    tracing::info!(target: log_area::STANDALONE, "records moved to a server; it's used from the next start");
    Ok(())
}

/// Whether this computer has records of its own to remove: its server's folder is there and
/// this app isn't using it.
#[must_use]
pub fn has_records_to_remove(data_folder: &Path) -> bool {
    !crate::standalone::in_use()
        && data_folder
            .join(crate::standalone::STANDALONE_DIR_NAME)
            .is_dir()
}

/// Why this computer's records couldn't be removed.
#[derive(Debug)]
pub enum RemoveError {
    /// This app, or another copy of it, still uses this computer's server.
    InUse,
    /// A file couldn't be deleted.
    Io(std::io::Error),
}

/// Removes this computer's records: `standalone/` (the server's database, files, and
/// snapshots), this desktop's copy of them, their pairing, and the entry in the recent
/// servers. Refused while this computer's server is in use.
///
/// # Errors
///
/// [`RemoveError`].
pub fn remove_records(data_folder: &Path) -> Result<(), RemoveError> {
    for address in remove_files(data_folder)? {
        crate::device_credential::forget(&address);
    }
    tracing::info!(target: log_area::STANDALONE, "this computer's records removed");
    Ok(())
}

/// [`remove_records`] but the pairing: the folders and the settings. Returns the addresses
/// whose pairing is to be forgotten.
fn remove_files(data_folder: &Path) -> Result<Vec<String>, RemoveError> {
    let saved = settings::load(data_folder);
    if crate::standalone::is_chosen(&saved) || crate::standalone::in_use() {
        return Err(RemoveError::InUse);
    }
    let folder = data_folder.join(crate::standalone::STANDALONE_DIR_NAME);
    if folder.is_dir() {
        // Held while another copy of the app runs the server.
        if crate::standalone::lock_is_held(&folder) {
            return Err(RemoveError::InUse);
        }
        std::fs::remove_dir_all(&folder).map_err(RemoveError::Io)?;
    }
    let mut addresses = Vec::new();
    for known in saved.servers.iter().filter(|known| known.standalone) {
        let copy = known
            .database_id
            .as_deref()
            .and_then(|id| id.parse().ok())
            .and_then(|id| crate::local_copy::folder_name(id, known.instance.as_deref()));
        if let Some(name) = copy {
            let path = data_folder
                .join(crate::local_copy::SERVERS_FOLDER)
                .join(name);
            if path.is_dir() {
                std::fs::remove_dir_all(&path).map_err(RemoveError::Io)?;
            }
        }
        addresses.push(known.address.clone());
    }
    settings::update(data_folder, |saved| {
        saved.standalone_port = None;
        saved.servers.retain(|known| !known.standalone);
    })
    .map_err(RemoveError::Io)?;
    Ok(addresses)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handshake(api_version: u32) -> Handshake {
        Handshake {
            app_version: "0.6.0".to_owned(),
            api_version,
            min_supported_api_version: api_version,
            server_time_ms: 0,
            healthy: true,
            build: domain::build_info::BuildInfo::default(),
            database_id: None,
        }
    }

    #[test]
    fn each_refusal_is_its_own_problem() {
        assert_eq!(version_problem(&handshake(API_VERSION)), None);
        assert_eq!(
            version_problem(&handshake(API_VERSION + 1)),
            Some(MoveProblem::OtherVersion {
                server: API_VERSION + 1
            })
        );
        assert_eq!(code_problem(&CheckSetupCodeOutcome::Valid), None);
        assert_eq!(
            code_problem(&CheckSetupCodeOutcome::AlreadySetUp),
            Some(MoveProblem::HasPeople)
        );
        assert_eq!(
            code_problem(&CheckSetupCodeOutcome::WrongCode),
            Some(MoveProblem::WrongCode)
        );
        assert_eq!(restore_problem(&RestoreOutcome::Started), None);
        assert_eq!(
            restore_problem(&RestoreOutcome::Unavailable),
            Some(MoveProblem::Refused)
        );
        let all = [
            MoveProblem::Unreachable,
            MoveProblem::OtherVersion { server: 9 },
            MoveProblem::HasPeople,
            MoveProblem::WrongCode,
            MoveProblem::TooManyAttempts {
                retry_after_seconds: 60,
            },
            MoveProblem::Refused,
        ];
        let said: std::collections::BTreeSet<_> = all
            .iter()
            .map(|problem| problem.message().as_str())
            .collect();
        assert_eq!(said.len(), all.len(), "each says something of its own");
    }

    #[tokio::test]
    async fn a_server_that_isn_t_there_is_unreachable() {
        let port = crate::standalone::free_port().unwrap();
        let server = ServerAddress::parse(&crate::standalone::address(port)).unwrap();
        let checked = check(&server, &Secret::new("K7QM4XRT9PWDH2CN".to_owned())).await;
        assert_eq!(checked, Err(MoveProblem::Unreachable));
    }

    #[test]
    fn switching_saves_the_server_and_keeps_this_computer_until_removed() {
        let temp = tempfile::tempdir().unwrap();
        let here = crate::standalone::choose_this_computer(temp.path()).unwrap();
        let server = ServerAddress::parse("https://nas.example.ts.net").unwrap();
        switch_to(temp.path(), &server).unwrap();
        let saved = settings::load(temp.path());
        assert_eq!(saved.server_address.as_deref(), Some(server.as_str()));
        assert!(!crate::standalone::is_chosen(&saved));
        assert_eq!(saved.servers.len(), 2);
        assert!(saved.servers.iter().any(|known| known.address == here));

        // Its folder and its copy, then removed.
        let folder = temp.path().join(crate::standalone::STANDALONE_DIR_NAME);
        std::fs::create_dir_all(folder.join("data")).unwrap();
        std::fs::write(folder.join("data").join("vehiclemanager.sqlite"), "x").unwrap();
        assert!(has_records_to_remove(temp.path()));
        assert_eq!(remove_files(temp.path()).unwrap(), vec![here]);
        assert!(!folder.exists());
        assert!(!has_records_to_remove(temp.path()));
        let saved = settings::load(temp.path());
        assert_eq!(saved.standalone_port, None);
        assert_eq!(saved.servers.len(), 1);
        assert_eq!(saved.server_address.as_deref(), Some(server.as_str()));
    }

    #[test]
    fn records_in_use_are_not_removed() {
        let temp = tempfile::tempdir().unwrap();
        crate::standalone::choose_this_computer(temp.path()).unwrap();
        let folder = temp.path().join(crate::standalone::STANDALONE_DIR_NAME);
        std::fs::create_dir_all(&folder).unwrap();
        // Still the chosen server.
        assert!(matches!(remove_files(temp.path()), Err(RemoveError::InUse)));
        assert!(folder.exists());
        // Another copy of the app runs it (holds the lock).
        let server = ServerAddress::parse("https://nas.example.ts.net").unwrap();
        switch_to(temp.path(), &server).unwrap();
        let lock = std::fs::File::create(folder.join(crate::standalone::LOCK_FILE_NAME)).unwrap();
        lock.lock().unwrap();
        assert!(matches!(remove_files(temp.path()), Err(RemoveError::InUse)));
        drop(lock);
        remove_files(temp.path()).unwrap();
        assert!(!folder.exists());
    }

    /// Moves a household onto the real server program, started fresh with its own setup code
    /// (as a new server would be): `cargo test -p app --features desktop --lib -- --ignored
    /// moving` with `VEHICLEMANAGER_STANDALONE_SERVER` naming the build from
    /// `scripts/desktop/standalone-server.sh`.
    #[tokio::test]
    #[ignore = "needs the server program built by scripts/desktop/standalone-server.sh"]
    async fn the_records_move_onto_a_fresh_server() {
        use domain::test_support::{ManualClock, test_id};
        use domain::time::UnixMillis;

        const NOW: UnixMillis = UnixMillis::from_millis(1_700_000_000_000);
        // The household here, with Jordan, and its backup.
        let here = tempfile::tempdir().unwrap();
        let ids = storage::NewDatabaseIds {
            database_id: test_id(900),
            server_device_id: test_id(901),
        };
        let (database, _) = storage::Database::open(here.path(), NOW, ids)
            .await
            .unwrap();
        let setup_code = server::setup::open_if_needed(0).unwrap();
        server::setup::create_first_admin(
            &database,
            test_id(901),
            server::health::Health::Healthy,
            &ManualClock::new(NOW),
            server::setup::SetupRequest {
                code: Secret::new(setup_code),
                username: "jordan".to_owned(),
                display_name: "Jordan".to_owned(),
                password: Secret::new("correct horse battery".to_owned()),
            },
        )
        .await
        .unwrap();
        let store = storage::files::FileStore::open(here.path()).unwrap();
        let (backup, _) = server::archive::backup::make(
            &database,
            &store,
            test_id(900),
            domain::archive::ExportOptions::BACKUP,
            NOW,
            "0.6.0",
        )
        .await
        .unwrap();

        // The new server: fresh, its own code.
        let program = std::env::var_os(domain::identity::env_var_name(
            crate::standalone::PROGRAM_ENV_NAME,
        ))
        .map(PathBuf::from)
        .unwrap();
        let there = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(there.path().join(crate::standalone::PUBLIC_DIR_NAME)).unwrap();
        let port = crate::standalone::free_port().unwrap();
        let code = crate::standalone::new_setup_code().unwrap();
        let (mut child, input) =
            crate::standalone::spawn(&program, there.path(), port, &code).unwrap();
        assert_eq!(
            crate::standalone::wait_until_listening(&mut child, port),
            crate::standalone::Status::Running(port)
        );
        let server = ServerAddress::parse(&crate::standalone::address(port)).unwrap();

        let wrong = Secret::new("K7QM4XRT9PWDH2CN".to_owned());
        assert_eq!(check(&server, &wrong).await, Err(MoveProblem::WrongCode));
        check(&server, &code).await.unwrap();
        let upload = send(&server, &code, &backup).await.unwrap();
        restore(&server, &code, &upload).await.unwrap();
        let (passwords, left_out) = wait_restored(&server, &upload).await.unwrap();
        let names: Vec<&str> = passwords
            .iter()
            .map(|made| made.username.as_str())
            .collect();
        assert_eq!(names, vec!["jordan"]);
        assert_eq!(left_out, 0);
        // Someone is there now: no second move.
        assert_eq!(check(&server, &code).await, Err(MoveProblem::HasPeople));

        drop(input);
        child.wait().unwrap();
    }
}
