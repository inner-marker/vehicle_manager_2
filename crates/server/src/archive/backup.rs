//! Backing up the household (phaseplan-6.md 6e, decision #093). The household's Admin, in
//! Admin mode, only.
//!
//! A backup holds everything: every vehicle and its records and files, the reference
//! documents, everyone's accounts (never a password, PIN, or session), and the household's
//! own records (`domain::archive::Household`). Originals are optional.
//!
//! 1. [`start`]: the backup is made **in the background** (a household's can take minutes),
//!    written to `data/backups/household-<UTC time>.zip` (the newest [`KEEP`] kept): the
//!    manifest and records first, then each file copied from the files store as it is, never
//!    holding more than one in memory.
//! 2. [`status`]: making it, ready (with a one-time [`DownloadTicket`]), or failed; when none
//!    is being made, when the newest on the server was made.
//! 3. [`download`] and [`body`]: the backup by its ticket, streamed from the file. When the
//!    last byte has been sent, the backup is marked downloaded: a restore's step ② waits for
//!    that (`downloaded_for`).
//!
//! One backup is made at a time; the newest one made since the server started is the one
//! [`status`] reports.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use axum::body::{Body, Bytes};
use domain::api::{BackupOutcome, DownloadTicket, MadeBackup, UploadToken};
use domain::archive::{
    Account, ArchiveData, ArchiveKind, ExportOptions, Household, NewArchive, Person,
};
use domain::attachment::FileHash;
use domain::email::EmailAddress;
use domain::id::DatabaseId;
use domain::location::TimeZone;
use domain::log_area;
use domain::time::UnixMillis;
use storage::files::FileStore;
use storage::{Database, StorageError};
use subtle::ConstantTimeEq;
use tokio::io::AsyncReadExt;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::{BuildError, archive_id, file_entry, people_from, shared_attachments, vehicle_records};
use crate::user_admin::AdminContext;

/// How many household backups `data/backups/` keeps.
pub const KEEP: usize = 3;

/// A backup's file name on the server starts with this, then the UTC time it was made.
const FILE_PREFIX: &str = "household-";

/// How much of a file is read at a time while streaming a backup.
const CHUNK: usize = 1024 * 1024;

/// The file in `data/backups/` holding when a backup was last downloaded to the end (Unix
/// milliseconds): the standalone backup reminder counts from it (phaseplan-6.md 7e).
pub const LAST_DOWNLOADED_FILE_NAME: &str = "last-downloaded.txt";

/// The backup being made, or the newest made since the server started.
struct Job {
    /// Where it stands.
    state: State,
    /// The upload being restored that this backup is the "backup of now" for (step ②).
    for_restore: Option<UploadToken>,
}

enum State {
    Making,
    Ready(Made),
    Failed,
}

/// A backup made.
#[derive(Clone)]
struct Made {
    /// The name it downloads as.
    name: String,
    /// Where it is.
    path: PathBuf,
    /// Its size.
    bytes: u64,
    /// When it was made.
    at: UnixMillis,
    /// What downloads it.
    ticket: DownloadTicket,
    /// Whether it's been sent to the end.
    downloaded: bool,
}

static JOB: Mutex<Option<Job>> = Mutex::new(None);

fn job() -> std::sync::MutexGuard<'static, Option<Job>> {
    JOB.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a backup is made from and for.
pub struct BackupRequest<'a> {
    /// This database's ID (the household's preferences are kept under it).
    pub database_id: DatabaseId,
    /// Whether to include photos' originals.
    pub originals: bool,
    /// The zone its name's date is in.
    pub zone: &'a TimeZone,
    /// The app's version, for the manifest.
    pub app: &'a str,
    /// The upload being restored, when this is a restore's backup of now.
    pub for_restore: Option<UploadToken>,
}

/// Starts making a backup (in the background); answers [`BackupOutcome::Making`].
pub fn start(
    context: &AdminContext<'_>,
    store: &FileStore,
    request: BackupRequest<'_>,
) -> BackupOutcome {
    if !super::import::allowed(context) {
        return BackupOutcome::NotAllowed;
    }
    let now = context.clock.now();
    let date = match domain::dates::today(now, request.zone) {
        Ok(date) => date,
        Err(error) => {
            tracing::error!(target: log_area::APP, ?error, "backup: no date");
            return BackupOutcome::Unavailable;
        }
    };
    let mut random = [0; 16];
    if let Err(error) = getrandom::fill(&mut random) {
        tracing::error!(target: log_area::APP, %error, "backup: no ticket");
        return BackupOutcome::Unavailable;
    }
    {
        let mut job = job();
        if matches!(
            job.as_ref(),
            Some(Job {
                state: State::Making,
                ..
            })
        ) {
            return BackupOutcome::Making;
        }
        *job = Some(Job {
            state: State::Making,
            for_restore: request.for_restore,
        });
    }
    let database = context.database.clone();
    let store = store.clone();
    let name = domain::archive::restore::backup_file_name(&date);
    let ticket = UploadToken::from_bytes(random);
    let options = ExportOptions {
        originals: request.originals,
        ..ExportOptions::BACKUP
    };
    let (database_id, app) = (request.database_id, request.app.to_owned());
    tokio::spawn(async move {
        let made = make(&database, &store, database_id, options, now, &app).await;
        let state = match made {
            Ok((path, bytes)) => {
                tracing::info!(target: log_area::APP, bytes, "household backed up");
                State::Ready(Made {
                    name,
                    path,
                    bytes,
                    at: now,
                    ticket,
                    downloaded: false,
                })
            }
            Err(error) => {
                tracing::error!(target: log_area::APP, %error, "backup failed");
                State::Failed
            }
        };
        if let Some(job) = job().as_mut() {
            job.state = state;
        }
    });
    BackupOutcome::Making
}

/// Where making a backup stands.
pub fn status(context: &AdminContext<'_>, store: &FileStore) -> BackupOutcome {
    if !super::import::allowed(context) {
        return BackupOutcome::NotAllowed;
    }
    match job().as_ref().map(|job| &job.state) {
        Some(State::Making) => BackupOutcome::Making,
        Some(State::Ready(made)) => BackupOutcome::Ready {
            backup: MadeBackup {
                name: made.name.clone(),
                bytes: made.bytes,
                made: made.at,
                ticket: made.ticket.clone(),
                downloaded: made.downloaded,
            },
        },
        Some(State::Failed) => BackupOutcome::Failed,
        None => BackupOutcome::Idle {
            last: newest(store),
            downloaded: last_downloaded(store),
        },
    }
}

/// Whether the backup made for restoring `upload` has been downloaded to the end.
pub(crate) fn downloaded_for(upload: &UploadToken) -> bool {
    job().as_ref().is_some_and(|job| {
        job.for_restore.as_ref() == Some(upload)
            && matches!(&job.state, State::Ready(made) if made.downloaded)
    })
}

/// The backup `ticket` downloads: its name, where it is, and its size.
#[must_use]
pub fn download(ticket: &DownloadTicket) -> Option<(String, PathBuf, u64)> {
    match job().as_ref().map(|job| &job.state) {
        Some(State::Ready(made))
            if bool::from(
                made.ticket
                    .as_str()
                    .as_bytes()
                    .ct_eq(ticket.as_str().as_bytes()),
            ) =>
        {
            Some((made.name.clone(), made.path.clone(), made.bytes))
        }
        _ => None,
    }
}

/// Notes that the backup `ticket` downloads was sent to the end.
fn mark_downloaded(ticket: &DownloadTicket) {
    if let Some(Job {
        state: State::Ready(made),
        ..
    }) = job().as_mut()
        && made.ticket == *ticket
    {
        made.downloaded = true;
        tracing::info!(target: log_area::APP, "backup downloaded");
        if let Some(folder) = made.path.parent() {
            note_downloaded(folder, now());
        }
    }
}

/// The time now, by the system clock.
fn now() -> UnixMillis {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .map_or(UnixMillis::from_millis(0), UnixMillis::from_millis)
}

/// Notes in `folder` (the backups folder) that a backup was downloaded `at`.
pub fn note_downloaded(folder: &Path, at: UnixMillis) {
    let path = folder.join(LAST_DOWNLOADED_FILE_NAME);
    if let Err(error) = std::fs::write(&path, at.as_millis().to_string()) {
        tracing::warn!(target: log_area::APP, %error, "backup: can't note the download");
    }
}

/// When a backup was last downloaded to the end, from the note in the backups folder.
#[must_use]
pub fn last_downloaded(store: &FileStore) -> Option<UnixMillis> {
    let folder = store.backups_dir().ok()?;
    std::fs::read_to_string(folder.join(LAST_DOWNLOADED_FILE_NAME))
        .ok()?
        .trim()
        .parse::<i64>()
        .ok()
        .map(UnixMillis::from_millis)
}

/// The backup at `path` as a response body, read as it's sent; marked downloaded once its last
/// byte has gone.
pub fn body(path: PathBuf, ticket: DownloadTicket) -> Body {
    let (mut sender, channel) = http_body_util::Channel::<Bytes, std::io::Error>::new(2);
    tokio::spawn(async move {
        let mut file = match tokio::fs::File::open(&path).await {
            Ok(file) => file,
            Err(error) => {
                tracing::warn!(target: log_area::APP, %error, "backup: can't read it to send");
                sender.abort(error);
                return;
            }
        };
        let mut buffer = vec![0; CHUNK];
        loop {
            match file.read(&mut buffer).await {
                Ok(0) => break,
                Ok(read) => {
                    let chunk = Bytes::copy_from_slice(buffer.get(..read).unwrap_or_default());
                    if sender.send_data(chunk).await.is_err() {
                        // The download was stopped.
                        return;
                    }
                }
                Err(error) => {
                    tracing::warn!(target: log_area::APP, %error, "backup: reading it failed");
                    sender.abort(error);
                    return;
                }
            }
        }
        mark_downloaded(&ticket);
    });
    Body::new(channel)
}

/// When the newest backup in `data/backups/` was made (its file's time).
fn newest(store: &FileStore) -> Option<UnixMillis> {
    let folder = store.backups_dir().ok()?;
    backups_in(&folder)
        .last()
        .and_then(|path| path.metadata().ok())
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .map(UnixMillis::from_millis)
}

/// The household backups in `folder`, oldest first (their names sort in time order).
fn backups_in(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| {
                            name.starts_with(FILE_PREFIX)
                                && Path::new(name)
                                    .extension()
                                    .is_some_and(|extension| extension == "zip")
                        })
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

/// Makes a backup in `data/backups/`, keeping the newest [`KEEP`]: its path and size.
///
/// # Errors
///
/// What failed: reading the records, or writing the file (a half-written one is removed).
pub async fn make(
    database: &Database,
    store: &FileStore,
    database_id: DatabaseId,
    options: ExportOptions,
    now: UnixMillis,
    app: &str,
) -> Result<(PathBuf, u64), BuildError> {
    let mut data = gather_household(database, database_id)
        .await
        .map_err(BuildError::Storage)?;
    domain::archive::prepare(ArchiveKind::Backup, options, &mut data);
    let mut held = Vec::new();
    let mut left_out = Vec::new();
    for hash in domain::archive::files(&data) {
        let path = store.path(&hash);
        if path.is_file() {
            held.push((hash, path));
        } else {
            left_out.push(hash);
        }
    }
    if !left_out.is_empty() {
        tracing::warn!(target: log_area::APP, missing = left_out.len(), "files missing from the backup");
    }
    let encoded = domain::archive::encode(
        NewArchive {
            kind: ArchiveKind::Backup,
            id: archive_id(now)?,
            made: now,
            app: app.to_owned(),
            from: database_id,
            options,
            left_out,
        },
        &data,
    )
    .map_err(BuildError::Archive)?;
    let folder = store.backups_dir().map_err(BuildError::Io)?;
    let path = folder.join(format!(
        "{FILE_PREFIX}{}.zip",
        domain::time_utils::format_utc_file_stamp(now)
    ));
    let partial = path.with_extension("part");
    let writing = partial.clone();
    let written = tokio::task::spawn_blocking(move || write_backup(&writing, &encoded, &held))
        .await
        .map_err(|error| BuildError::Io(std::io::Error::other(error)))?;
    if let Err(error) = written {
        let _ = std::fs::remove_file(&partial);
        return Err(error);
    }
    std::fs::rename(&partial, &path).map_err(BuildError::Io)?;
    let bytes = path.metadata().map_err(BuildError::Io)?.len();
    let backups = backups_in(&folder);
    for old in backups.iter().take(backups.len().saturating_sub(KEEP)) {
        if let Err(error) = std::fs::remove_file(old) {
            tracing::warn!(target: log_area::APP, %error, "couldn't remove an old backup");
        }
    }
    Ok((path, bytes))
}

/// Writes the backup's `.zip` at `path`: the manifest and records deflated, then each file
/// copied from the store as it is.
fn write_backup(
    path: &Path,
    encoded: &domain::archive::Encoded,
    files: &[(FileHash, PathBuf)],
) -> Result<(), BuildError> {
    let file = File::create(path).map_err(BuildError::Io)?;
    let mut zip = ZipWriter::new(file);
    super::write_zip_to(&mut zip, encoded)?;
    for (hash, from) in files {
        let mut source = File::open(from).map_err(BuildError::Io)?;
        let size = source.metadata().map_err(BuildError::Io)?.len();
        // Its first bytes say what kind of file it is (the entry's extension).
        let mut head = [0; 16];
        let read = source.read(&mut head).map_err(BuildError::Io)?;
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(size > u64::from(u32::MAX));
        zip.start_file(
            file_entry(hash, head.get(..read).unwrap_or_default()),
            options,
        )
        .map_err(BuildError::Zip)?;
        zip.write_all(head.get(..read).unwrap_or_default())
            .map_err(BuildError::Io)?;
        std::io::copy(&mut source, &mut zip).map_err(BuildError::Io)?;
    }
    let mut file = zip.finish().map_err(BuildError::Zip)?;
    file.flush().map_err(BuildError::Io)?;
    file.sync_all().map_err(BuildError::Io)
}

/// Everything the household has.
async fn gather_household(
    database: &Database,
    database_id: DatabaseId,
) -> Result<ArchiveData, StorageError> {
    let mut vehicles = Vec::new();
    for (id, asset) in database.assets().await? {
        vehicles.push(vehicle_records(database, id, asset).await?);
    }
    let emails: std::collections::BTreeMap<_, _> =
        database.user_emails().await?.into_iter().collect();
    let mut accounts = Vec::new();
    let mut places = Vec::new();
    let users = database.every_user().await?;
    for (stored, deleted) in &users {
        let id = stored.id;
        accounts.push(Account {
            user: id,
            // A deleted person's records still name them: they come back turned off.
            disabled: stored.user.disabled || *deleted,
            must_change_password: stored.user.must_change_password,
            email: emails
                .get(&id)
                .and_then(|email| EmailAddress::parse(email).ok()),
            preferences: database.preference_choices(id.cast()).await?,
            garage: database.garage_order(id.cast()).await?,
        });
        places.extend(database.saved_places_of(id).await?);
    }
    let household = Household {
        groups: database.groups().await?,
        vehicle_types: database.vehicle_types().await?,
        templates: database.templates().await?,
        custom_roles: database.custom_roles().await?,
        grants: database.all_grants().await?,
        shops: database.shops().await?,
        preferences: database.preference_choices(database_id.cast()).await?,
        accounts,
        places,
    };
    let people: Vec<Person> = people_from(database, |_, _| true).await?;
    Ok(ArchiveData {
        people,
        vehicles,
        references: database.reference_documents().await?,
        shared_attachments: shared_attachments(database).await?,
        household: Some(household),
    })
}
