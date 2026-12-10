//! This computer's encrypted copy of its server's records (phaseplan-3.md 4c, decision #075).
//!
//! - **Where:** `servers/<database ID>` in the data folder, with `-<instance>` for a named
//!   instance (`-test`), so main and a test server copied from it never share a copy (#062).
//!   The ID and instance come from the recent-servers list (`settings.json`), which the
//!   handshake fills in, so the folder is found with no connection.
//! - **Open while unlocked:** [`open`] at unlock (or right after choosing a PIN), with the key
//!   sealed with the sign-in; [`close`] when the desktop locks. A copy the key doesn't open
//!   (left behind by an earlier pairing) is deleted and started again.
//! - **Pulled:** [`CopyPuller`] pulls pages until the copy is up to date, then every minute, or
//!   sooner after [`pull_soon`] (a change made on the server; 4d).
//! - **Deleted** with the sign-in ([`delete()`]): signing out, or the 10th wrong try.
//!
//! - **Changes made on the desktop** (5d, decision #076) go into its **outbox** and onto the
//!   copy (`crate::data`), and are sent ([`send_now`] after a save, and before every pull);
//!   after the server refuses one, the copy's records are downloaded again.
//!
//! What the copy is doing is in [`STATUS`], for Diagnostics (4e).

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use dioxus::prelude::*;
use domain::hlc::HlcClock;
use domain::id::DatabaseId;
use domain::log_area;
use domain::operation::{Operation, OperationChange, OperationId, Refusal};
use domain::sync::{OperationAnswer, PUSH_LIMIT, PullOutcome, PullPage, PushOutcome, PushStop};
use domain::time::{Clock, UnixMillis};
use storage::local::delete_local;
use storage::outbox::{OutboxEntry, OutboxState, OutboxSummary};
use storage::sync::schema_version;
use storage::{CopyOf, Database, LocalKey, StorageError};

use crate::logging::SystemClock;

/// How often an up-to-date copy asks for news.
const PULL_EVERY: Duration = Duration::from_mins(1);

/// The folder, in the data folder, that holds every server's copy.
pub const SERVERS_FOLDER: &str = "servers";

/// What the copy is doing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CopyStatus {
    /// No copy open (locked, signed out, or a server this desktop hasn't remembered yet).
    #[default]
    Closed,
    /// Downloading: `cursor` of the server's `of` change numbers.
    Downloading {
        /// The copy's cursor.
        cursor: u64,
        /// The server's newest change number.
        of: u64,
    },
    /// Up to date as of `at`.
    UpToDate {
        /// When the last pull finished.
        at: UnixMillis,
    },
    /// The server couldn't be reached; the copy is as of `since` (if it has been pulled).
    Offline {
        /// The last pull, if any.
        since: Option<UnixMillis>,
    },
    /// The server's schema version differs from the app's: update one of them (#075).
    OtherSchema {
        /// The server's.
        server: i64,
        /// This app's.
        app: i64,
    },
    /// Something went wrong (in the log).
    Failed,
    /// The server isn't well (its database failed a check): it takes and serves nothing until
    /// it is; the copy waits (7c).
    Unwell,
}

/// What the copy is doing, for Diagnostics.
pub static STATUS: GlobalSignal<CopyStatus> = Signal::global(CopyStatus::default);

/// The open copy, while unlocked.
static COPY: Mutex<Option<Database>> = Mutex::new(None);

/// Wakes the puller early.
static PULL_NOW: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// One pull at a time: the puller and a read's catching up never apply pages together.
static PULL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The copy's key, kept while the server's database ID isn't known yet (a first pairing,
/// before the session check has remembered the server); [`open_if_waiting`] uses it.
static WAITING_KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);

/// The signed-in person's session, as the auth state last said (for reading the copy as them).
static SESSION: Mutex<Option<domain::api::SessionInfo>> = Mutex::new(None);

fn copy_slot() -> std::sync::MutexGuard<'static, Option<Database>> {
    COPY.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn waiting_key() -> std::sync::MutexGuard<'static, Option<[u8; 32]>> {
    WAITING_KEY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn session_slot() -> std::sync::MutexGuard<'static, Option<domain::api::SessionInfo>> {
    SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The signed-in person, as the auth state last said.
#[must_use]
pub fn session() -> Option<domain::api::SessionInfo> {
    session_slot().clone()
}

/// The open copy, if there is one.
#[must_use]
pub fn current() -> Option<Database> {
    copy_slot().clone()
}

/// The server this desktop uses now.
fn server() -> &'static str {
    dioxus_fullstack::get_server_url()
}

/// The server this desktop uses now (its sealed sign-in is filed under it).
#[must_use]
pub fn server_address() -> &'static str {
    server()
}

/// The open copy's folder and key (for snapshots, and for a new sign-in to keep the copy: 7c).
static OPEN_PLACE: Mutex<Option<(PathBuf, [u8; 32])>> = Mutex::new(None);

fn open_place_slot() -> std::sync::MutexGuard<'static, Option<(PathBuf, [u8; 32])>> {
    OPEN_PLACE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The open copy's folder and key, if a copy is open.
#[must_use]
pub fn open_place() -> Option<(PathBuf, [u8; 32])> {
    open_place_slot().clone()
}

/// The folder name for a server's copy: its database ID, and `-<instance>` for a named one;
/// `None` for an instance name that isn't lowercase letters and digits (the server's own rule,
/// #062), which would otherwise reach outside the folder (`../`).
#[must_use]
pub fn folder_name(database_id: DatabaseId, instance: Option<&str>) -> Option<String> {
    match instance.filter(|name| !name.is_empty()) {
        Some(instance)
            if instance
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit()) =>
        {
            Some(format!("{database_id}-{instance}"))
        }
        Some(_) => None,
        None => Some(database_id.to_string()),
    }
}

/// Where `address`'s copy lives and which server it's of, from the recent-servers list; `None`
/// if this desktop doesn't know the server's database ID yet.
fn place_of(address: &str) -> Option<(PathBuf, CopyOf)> {
    let data_folder = crate::data_folder::platform_data_folder()?;
    let known = crate::settings::load(&data_folder)
        .servers
        .into_iter()
        .find(|known| known.address == address)?;
    let database_id: DatabaseId = known.database_id.as_deref()?.parse().ok()?;
    let instance = known.instance.unwrap_or_default();
    let folder = data_folder
        .join(SERVERS_FOLDER)
        .join(folder_name(database_id, Some(&instance))?);
    Some((
        folder,
        CopyOf {
            database_id,
            instance,
        },
    ))
}

/// The current server's instance name as last remembered (`None` for a main server), for its
/// TEST SERVER tag while offline.
#[must_use]
pub fn known_instance() -> Option<String> {
    place_of(server())
        .map(|(_, copy_of)| copy_of.instance)
        .filter(|instance| !instance.is_empty())
}

/// The key for the copy a new sign-in seals: the open copy's own (signing in again after the
/// server forgot this desktop keeps its copy and outbox, 7c), otherwise 32 new random bytes
/// from the operating system.
///
/// # Errors
///
/// What went wrong, if the OS has no randomness.
pub fn new_key() -> Result<[u8; 32], String> {
    if let Some((_, key)) = open_place() {
        return Ok(key);
    }
    let mut key = [0; 32];
    getrandom::fill(&mut key).map_err(|error| error.to_string())?;
    Ok(key)
}

/// Opens the copy in `folder`; one the key doesn't open (left behind by an earlier pairing,
/// whose key is gone) is deleted and started again.
async fn open_or_restart(
    folder: &std::path::Path,
    key: &LocalKey,
    copy_of: &CopyOf,
) -> Result<Database, StorageError> {
    let now = SystemClock.now();
    match Database::open_local(folder, key, copy_of, now).await {
        Err(StorageError::WrongKey | StorageError::OtherServer) => {
            tracing::warn!(target: log_area::SYNC, "a copy this key doesn't open was here; starting a new one");
            delete_local(folder)?;
            Database::open_local(folder, key, copy_of, now).await
        }
        other => other,
    }
    .map(|(database, _)| database)
}

/// Opens this server's copy with `key` (creating it if there's none), so screens can read it
/// and the puller can fill it. Nothing if the server's database ID isn't known yet.
pub async fn open(key: [u8; 32]) {
    let Some((folder, copy_of)) = place_of(server()) else {
        tracing::info!(target: log_area::SYNC, "the copy waits: this server's database ID isn't known yet");
        *waiting_key() = Some(key);
        return;
    };
    let key = LocalKey::new(key);
    match open_or_restart(&folder, &key, &copy_of).await {
        Ok(database) => {
            *copy_slot() = Some(database);
            *open_place_slot() = Some((folder.clone(), *key.bytes()));
            // Its photos and PDFs, beside it under the same key (6c).
            crate::copy_files::open(&folder, &key).await;
            PULL_NOW.notify_one();
            count_outbox().await;
        }
        Err(error) => {
            tracing::error!(target: log_area::SYNC, %error, "couldn't open this computer's copy");
            *STATUS.write() = CopyStatus::Failed;
        }
    }
}

/// Opens the copy if its key was waiting for the server's database ID (called once the
/// session check has remembered the server).
pub async fn open_if_waiting() {
    let key = waiting_key().take();
    if let Some(key) = key {
        open(key).await;
    }
}

/// Closes the copy (the desktop locked): nothing reads it until it's opened again.
pub async fn close() {
    *waiting_key() = None;
    let open = copy_slot().take();
    *open_place_slot() = None;
    if let Some(database) = open {
        database.close().await;
        tracing::debug!(target: log_area::SYNC, "this computer's copy is closed");
    }
    crate::copy_files::close().await;
    *STATUS.write() = CopyStatus::Closed;
    if *OUTBOX.peek() != OutboxSummary::default() {
        *OUTBOX.write() = OutboxSummary::default();
    }
}

/// Closes and deletes this server's copy (signing out, or too many wrong tries; #075).
pub async fn delete() {
    close().await;
    // Nothing left to protect.
    crate::protect::clear();
    if let Some((folder, _)) = place_of(server())
        && let Err(error) = delete_local(&folder)
    {
        tracing::warn!(target: log_area::SYNC, %error, "couldn't delete this computer's copy");
    }
}

/// Wakes the download of missing thumbnails and PDFs (after a pull brought the copy up to date).
static FETCH_NOW: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Asks the puller to pull now (after a change on the server).
pub fn pull_soon() {
    PULL_NOW.notify_one();
}

/// The page in `outcome`, or `None` after recording why there's none (`last_pull`: the
/// copy's last pull, for "offline since").
fn page_of(
    outcome: Result<PullOutcome, ServerFnError>,
    last_pull: Option<UnixMillis>,
) -> Option<Box<PullPage>> {
    let status = match outcome {
        Ok(PullOutcome::Page { page }) => return Some(page),
        Ok(PullOutcome::Unhealthy) => {
            tracing::info!(target: log_area::SYNC, "no pull: the server isn't well");
            CopyStatus::Unwell
        }
        Ok(PullOutcome::OtherSchema { server }) => {
            tracing::info!(target: log_area::SYNC, server, app = schema_version(), "no pull: the server's schema version differs");
            CopyStatus::OtherSchema {
                server,
                app: schema_version(),
            }
        }
        Ok(other) => {
            tracing::warn!(target: log_area::SYNC, ?other, "the server refused the pull");
            CopyStatus::Failed
        }
        Err(error) => {
            tracing::debug!(target: log_area::SYNC, %error, "no pull: can't reach the server");
            CopyStatus::Offline { since: last_pull }
        }
    };
    *STATUS.write() = status;
    None
}

/// Why the last push stopped before the end, if it did (an app or server to update, a clock
/// ahead, the server busy): for the top bar and Diagnostics (5e).
pub static PUSH_STOPPED: GlobalSignal<Option<PushStop>> = Signal::global(|| None);

/// The copy shows a change the server refused: download its records again once nothing waits
/// to be sent (5d).
static DOWNLOAD_AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The most bytes of operations one push sends (the server takes 2 MB a request).
const PUSH_BYTES: usize = 1024 * 1024;

/// A new operation for `change`, made now on this desktop's clock (which moves past it).
///
/// # Errors
///
/// Why none could be made (no randomness, or a clock out of range).
pub async fn new_operation(copy: &Database, change: OperationChange) -> Result<Operation, String> {
    let now = SystemClock.now();
    let id: OperationId = ::server::ids::new_id(now).map_err(|error| error.to_string())?;
    let last = copy.device_hlc().await.map_err(|error| error.to_string())?;
    let hlc = HlcClock::new(SystemClock, last)
        .tick()
        .map_err(|error| error.to_string())?;
    copy.advance_device_hlc(hlc)
        .await
        .map_err(|error| error.to_string())?;
    Ok(Operation::new(id, hlc, change))
}

/// What sending a change at once did.
pub enum Sent {
    /// The server applied it.
    Applied,
    /// The server refused it (taken out of the outbox: the form shows why).
    Refused(Refusal),
    /// Not sent yet (offline, or the server stopped before it): it waits in the outbox.
    Waiting,
}

/// Sends the outbox now, for a change just saved (`id`), and says what became of it. Offline
/// it waits.
pub async fn send_now(copy: &Database, id: OperationId) -> Sent {
    if is_offline() {
        return Sent::Waiting;
    }
    {
        let _one_at_a_time = PULL_LOCK.lock().await;
        let last_pull = copy
            .pull_state()
            .await
            .ok()
            .flatten()
            .and_then(|state| state.last_pull);
        push_waiting(copy, last_pull).await;
    }
    let sent = match copy.outbox_entry(id).await {
        Ok(None) => Sent::Applied,
        Ok(Some(entry)) => match entry.state {
            OutboxState::Refused { refusal, .. } => {
                // Answered in the form, not in Messages.
                if let Err(error) = copy.remove_from_outbox(id).await {
                    tracing::warn!(target: log_area::SYNC, %error, "couldn't take a refused change out of the outbox");
                }
                Sent::Refused(refusal)
            }
            OutboxState::Waiting => Sent::Waiting,
        },
        Err(error) => {
            tracing::warn!(target: log_area::SYNC, %error, "couldn't read the outbox");
            Sent::Waiting
        }
    };
    count_outbox().await;
    pull_soon();
    sent
}

/// The outbox as last counted: changes waiting, refused, and the oldest waiting (5e: the top
/// bar's chip, Messages, Diagnostics, the sign-out warning).
pub static OUTBOX: GlobalSignal<OutboxSummary> = Signal::global(OutboxSummary::default);

/// Counts the open copy's outbox again (nothing open: nothing waits).
pub async fn count_outbox() {
    let summary = match current() {
        Some(copy) => copy.outbox_summary().await.unwrap_or_else(|error| {
            tracing::warn!(target: log_area::SYNC, %error, "couldn't count the outbox");
            *OUTBOX.peek()
        }),
        None => OutboxSummary::default(),
    };
    if *OUTBOX.peek() != summary {
        *OUTBOX.write() = summary;
    }
}

/// Every change in the outbox, waiting or refused, oldest first (none without an open copy).
pub async fn outbox_entries() -> Vec<OutboxEntry> {
    let Some(copy) = current() else {
        return Vec::new();
    };
    copy.outbox_entries().await.unwrap_or_else(|error| {
        tracing::warn!(target: log_area::SYNC, %error, "couldn't read the outbox");
        Vec::new()
    })
}

/// Drops a change from the outbox (Discard on a refused change, sketch 2A).
pub async fn discard(id: OperationId) {
    if let Some(copy) = current() {
        match copy.remove_from_outbox(id).await {
            Ok(_) => {
                tracing::info!(target: log_area::SYNC, operation = %id, "a change was discarded");
            }
            Err(error) => {
                tracing::warn!(target: log_area::SYNC, %error, "couldn't discard a change");
            }
        }
    }
    count_outbox().await;
}

/// Sends everything waiting now, and catches the copy up (Send now when signing out, 3B).
/// Whether nothing is left waiting.
pub async fn send_all() -> bool {
    if let Some(copy) = current() {
        pull_until_current(&copy).await;
    }
    count_outbox().await;
    OUTBOX.peek().waiting == 0
}

/// The oldest waiting operations, up to [`PUSH_LIMIT`] and [`PUSH_BYTES`] (at least one).
fn first_batch(waiting: Vec<Operation>) -> Vec<Operation> {
    let mut bytes = 0;
    let mut batch = Vec::new();
    for operation in waiting {
        bytes += serde_json::to_vec(&operation).map_or(0, |json| json.len());
        if !batch.is_empty() && bytes > PUSH_BYTES {
            break;
        }
        batch.push(operation);
    }
    batch
}

/// What one batch of a push did.
enum Batch {
    /// All answered: send the next.
    Next,
    /// Stop pushing; whether the pull goes on (the server could be reached, same schema).
    Stop(bool),
}

/// Sends the outbox, oldest first, until it's empty or the server stops (called with the pull
/// lock held). Whether the server could be reached on the same schema (the pull goes on).
async fn push_waiting(copy: &Database, last_pull: Option<UnixMillis>) -> bool {
    // Protecting the copy: nothing is sent to a server that may be damaged (7c).
    if crate::protect::is_protected() {
        return false;
    }
    loop {
        let waiting = match copy
            .outbox_waiting(u32::try_from(PUSH_LIMIT).unwrap_or(100))
            .await
        {
            Ok(waiting) => waiting,
            Err(error) => {
                tracing::error!(target: log_area::SYNC, %error, "couldn't read the outbox");
                return true;
            }
        };
        if waiting.is_empty() {
            break;
        }
        let Some(batch) = with_uploads_sent(copy, first_batch(waiting), last_pull).await else {
            count_outbox().await;
            return false;
        };
        match push_batch(copy, batch, last_pull).await {
            Batch::Next => {}
            Batch::Stop(go_on) => {
                count_outbox().await;
                return go_on;
            }
        }
    }
    if DOWNLOAD_AGAIN.swap(false, std::sync::atomic::Ordering::Relaxed)
        && crate::protect::snapshot("before downloading the copy again").await
        && let Err(error) = copy.forget_pulled().await
    {
        tracing::error!(target: log_area::SYNC, %error, "couldn't clear the copy to download it again");
        DOWNLOAD_AGAIN.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    count_outbox().await;
    true
}

/// `batch`, with each add's files uploaded first and the server's files put in it (and in the
/// outbox: 6d); `None` if the server couldn't be reached (offline).
async fn with_uploads_sent(
    copy: &Database,
    mut batch: Vec<Operation>,
    last_pull: Option<UnixMillis>,
) -> Option<Vec<Operation>> {
    for operation in &mut batch {
        let OperationChange::AddAttachment { input } = &mut operation.change else {
            continue;
        };
        match crate::copy_files::send_uploads(input).await {
            Ok(false) => {}
            Ok(true) => {
                if let Err(error) = copy.replace_in_outbox(operation).await {
                    tracing::error!(target: log_area::SYNC, %error, "couldn't keep an add's uploaded files");
                }
            }
            Err(error) => {
                tracing::debug!(target: log_area::SYNC, %error, "no upload: can't reach the server");
                *STATUS.write() = CopyStatus::Offline { since: last_pull };
                return None;
            }
        }
    }
    Some(batch)
}

/// Sends one batch and takes in the answers.
async fn push_batch(
    copy: &Database,
    batch: Vec<Operation>,
    last_pull: Option<UnixMillis>,
) -> Batch {
    let sent = batch.len();
    let outcome = crate::client::within(
        crate::client::PULL_WAIT,
        crate::api::push(schema_version(), batch),
    )
    .await;
    match outcome {
        Ok(PushOutcome::Answers { answers, stopped }) => {
            answered(copy, &answers, stopped, sent).await
        }
        Ok(PushOutcome::Unhealthy) => {
            tracing::info!(target: log_area::SYNC, "no push: the server isn't well");
            *STATUS.write() = CopyStatus::Unwell;
            Batch::Stop(false)
        }
        Ok(PushOutcome::OtherSchema { server }) => {
            *STATUS.write() = CopyStatus::OtherSchema {
                server,
                app: schema_version(),
            };
            Batch::Stop(false)
        }
        Ok(other) => {
            tracing::warn!(target: log_area::SYNC, ?other, "the server refused the push");
            Batch::Stop(true)
        }
        Err(error) => {
            tracing::debug!(target: log_area::SYNC, %error, "no push: can't reach the server");
            *STATUS.write() = CopyStatus::Offline { since: last_pull };
            Batch::Stop(false)
        }
    }
}

/// Takes in a batch's answers (`sent` operations): the next batch, or why the push stops.
async fn answered(
    copy: &Database,
    answers: &[OperationAnswer],
    stopped: Option<PushStop>,
    sent: usize,
) -> Batch {
    take_answers(copy, answers).await;
    if *PUSH_STOPPED.peek() != stopped {
        *PUSH_STOPPED.write() = stopped;
    }
    if let Some(stop) = stopped {
        tracing::info!(target: log_area::SYNC, ?stop, "the server stopped the push");
        return Batch::Stop(true);
    }
    if answers.len() < sent {
        Batch::Stop(true)
    } else {
        Batch::Next
    }
}

/// Takes the server's answers out of the outbox: applied ones leave it, refused ones stay,
/// with why, and the copy is downloaded again.
async fn take_answers(copy: &Database, answers: &[OperationAnswer]) {
    for answer in answers {
        let result = match answer {
            OperationAnswer::Applied { id } => copy.remove_from_outbox(*id).await.map(|_| ()),
            OperationAnswer::Refused { id, refusal } => {
                tracing::info!(target: log_area::SYNC, operation = %id, ?refusal, "the server refused a change");
                DOWNLOAD_AGAIN.store(true, std::sync::atomic::Ordering::Relaxed);
                copy.refuse_in_outbox(*id, refusal, SystemClock.now())
                    .await
                    .map(|_| ())
            }
        };
        if let Err(error) = result {
            tracing::error!(target: log_area::SYNC, %error, "couldn't record the server's answer");
        }
    }
}

/// Pulls pages into `copy` until it's up to date, the server can't be reached, or it refuses;
/// the outbox goes first, so a pull never covers a change that hasn't been sent.
async fn pull_until_current(copy: &Database) {
    let _one_at_a_time = PULL_LOCK.lock().await;
    // Protecting the copy: nothing pulled is applied until a person decides (7c).
    if crate::protect::is_protected() {
        return;
    }
    crate::protect::daily_snapshot().await;
    let last_pull = copy
        .pull_state()
        .await
        .ok()
        .flatten()
        .and_then(|state| state.last_pull);
    if !push_waiting(copy, last_pull).await {
        return;
    }
    loop {
        let Ok(Some(state)) = copy.pull_state().await else {
            *STATUS.write() = CopyStatus::Failed;
            return;
        };
        let outcome = crate::client::within(
            crate::client::PULL_WAIT,
            crate::api::pull(state.cursor, schema_version()),
        )
        .await;
        let Some(page) = page_of(outcome, state.last_pull) else {
            return;
        };
        // Another server, one gone back in time, or a big delete: held (7c).
        if !crate::protect::page_may_apply(copy, &page).await {
            return;
        }
        if let Err(error) = copy.apply_pull_page(&page, SystemClock.now()).await {
            tracing::error!(target: log_area::SYNC, %error, "couldn't apply a pulled page");
            *STATUS.write() = CopyStatus::Failed;
            return;
        }
        // The desktop's clock moves past every time it has seen (#043).
        if let Ok(newest) = copy.newest_field_hlc().await
            && let Err(error) = copy.advance_device_hlc(newest).await
        {
            tracing::warn!(target: log_area::SYNC, %error, "couldn't move the desktop's clock");
        }
        if page.up_to_date() {
            FETCH_NOW.notify_one();
        }
        *STATUS.write() = if page.up_to_date() {
            CopyStatus::UpToDate {
                at: SystemClock.now(),
            }
        } else {
            CopyStatus::Downloading {
                cursor: page.next_cursor,
                of: page.server_sequence,
            }
        };
        if page.up_to_date() {
            return;
        }
    }
}

/// The copy, caught up, for a screen to read (phaseplan-3.md 4d): `None` if there's no open copy,
/// it hasn't finished its first download, or the server's schema version differs (then the
/// screen asks the server). Online, it pulls first, so a change just made on the server
/// shows; offline, it reads what it has.
pub async fn for_reading() -> Option<(Database, storage::sync::PullState)> {
    let copy = current()?;
    let status = STATUS.peek().clone();
    if !matches!(
        status,
        CopyStatus::Offline { .. } | CopyStatus::OtherSchema { .. }
    ) {
        pull_until_current(&copy).await;
    }
    if matches!(
        *STATUS.peek(),
        CopyStatus::OtherSchema { .. } | CopyStatus::Failed
    ) {
        return None;
    }
    let state = copy.pull_state().await.ok()??;
    state.complete().then_some((copy, state))
}

/// Keeps the open copy up to date: pulls when it opens, every minute, and after
/// [`pull_soon`]; and keeps the signed-in person for reading the copy. Renders nothing.
#[component]
pub fn CopyPuller() -> Element {
    let auth = crate::ui::auth::use_auth();
    use_effect(move || {
        use crate::ui::auth::AuthState;
        match auth() {
            AuthState::SignedIn(session) => *session_slot() = Some(session),
            AuthState::SignedOut | AuthState::NeedsSetup => *session_slot() = None,
            // Unreachable: the copy is read as the person last signed in (offline, 4e).
            AuthState::Loading | AuthState::Unreachable(_) => {}
        }
    });
    use_future(move || async move {
        loop {
            if let Some(copy) = current() {
                let was_offline = is_offline();
                pull_until_current(&copy).await;
                // Back online: the real session replaces the offline one (4e).
                if was_offline && !is_offline() {
                    tracing::info!(target: log_area::SYNC, "the server can be reached again");
                    crate::ui::auth::refresh(auth).await;
                }
            }
            let _ = tokio::time::timeout(PULL_EVERY, PULL_NOW.notified()).await;
        }
    });
    // Thumbnails and PDFs, downloaded by themselves after each pull (6c), apart from the pulls
    // so a first download of many files never holds them up.
    use_future(move || async move {
        loop {
            let _ = tokio::time::timeout(PULL_EVERY, FETCH_NOW.notified()).await;
            if !is_offline() {
                crate::copy_files::fetch_missing().await;
            }
        }
    });
    rsx! {}
}

/// Whether the last pull couldn't reach the server (screens show the OFFLINE tag and turn
/// saving off; phaseplan-3.md 4e).
#[must_use]
pub fn is_offline() -> bool {
    matches!(*STATUS.peek(), CopyStatus::Offline { .. })
}

/// While a session check waits with the copy open (the PIN was accepted): when it gives up and
/// the copy opens offline. The waiting screen counts down to it (`ui::auth`).
pub static CONNECTING: GlobalSignal<Option<std::time::Instant>> = Signal::global(|| None);

/// "Start in Offline Mode Now" on the waiting screen.
static OFFLINE_NOW: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Stops waiting for the server: the session check in progress counts it as unreachable, so the
/// copy opens offline. Nothing if no check is waiting.
pub fn open_offline_now() {
    tracing::info!(target: log_area::SYNC, "opening this computer's copy without waiting for the server");
    OFFLINE_NOW.notify_waiters();
}

/// Asks `request` (the session check) for up to `crate::client::SESSION_WAIT`. With the copy
/// open, [`CONNECTING`] says when that ends, and [`open_offline_now`] ends it sooner. With no
/// network at all, it doesn't ask: the server counts as unreachable at once (phaseplan-6.md 1f).
///
/// # Errors
///
/// The request's error, or a timeout (which reads as "can't reach the server").
pub async fn check_session<T>(
    request: impl Future<Output = Result<T, ServerFnError>>,
) -> Result<T, ServerFnError> {
    if crate::network_route::has_no_network(server()).await {
        return Err(ServerFnError::Request(
            dioxus_fullstack::RequestError::Timeout("this computer has no network".into()),
        ));
    }
    let wait = crate::client::SESSION_WAIT;
    if current().is_none() {
        return crate::client::within(wait, request).await;
    }
    *CONNECTING.write() = Some(std::time::Instant::now() + wait);
    let answer = unless_skipped(crate::client::within(wait, request), OFFLINE_NOW.notified()).await;
    *CONNECTING.write() = None;
    answer
}

/// `request`'s answer, or a timeout as soon as `skip` finishes first.
async fn unless_skipped<T>(
    request: impl Future<Output = Result<T, ServerFnError>>,
    skip: impl Future<Output = ()>,
) -> Result<T, ServerFnError> {
    let mut request = std::pin::pin!(request);
    let mut skip = std::pin::pin!(skip);
    std::future::poll_fn(|context| {
        if let std::task::Poll::Ready(answer) = request.as_mut().poll(context) {
            return std::task::Poll::Ready(answer);
        }
        skip.as_mut().poll(context).map(|()| {
            Err(ServerFnError::Request(
                dioxus_fullstack::RequestError::Timeout("opened offline without waiting".into()),
            ))
        })
    })
    .await
}

/// The session to open the app with when the server can't be reached (phaseplan-3.md 4e): the
/// person this desktop is sealed for, in **Driver mode** (Admin mode needs the server), with no
/// mode to switch to. `None` unless the copy is open and was complete at its last pull.
pub async fn offline_session() -> Option<domain::api::SessionInfo> {
    let copy = current()?;
    let state = copy.pull_state().await.ok()??;
    if !state.complete() {
        return None;
    }
    let sealed = crate::device_credential::load(server())?;
    let username = domain::user::Username::parse(sealed.username.as_deref()?).ok()?;
    copy.user_by_username(&username).await.ok()??;
    tracing::info!(target: log_area::SYNC, "the server can't be reached; opening this computer's copy");
    *STATUS.write() = CopyStatus::Offline {
        since: state.last_pull,
    };
    Some(domain::api::SessionInfo {
        display_name: sealed
            .person
            .unwrap_or_else(|| username.as_str().to_owned()),
        username,
        must_change_password: false,
        mode: domain::access::ActiveMode::Driver,
        available_modes: Vec::new(),
        timers: domain::timers::Timers::NORMAL,
    })
}

/// What Diagnostics shows about the copy (2B): its folder, its size on disk, and how many
/// records it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyDetails {
    /// The folder.
    pub folder: PathBuf,
    /// Its files' total size, in bytes.
    pub bytes: u64,
    /// The records in it (live and deleted).
    pub records: u64,
    /// When the last pull finished, if one has.
    pub last_pull: Option<UnixMillis>,
}

/// The open copy's details, if there is one.
pub async fn details() -> Option<CopyDetails> {
    let copy = current()?;
    let (folder, _) = place_of(server())?;
    let bytes = std::fs::read_dir(&folder)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.metadata().ok())
        .filter(std::fs::Metadata::is_file)
        .map(|metadata| metadata.len())
        .sum();
    let records = copy.record_count().await.ok()?;
    let last_pull = copy.pull_state().await.ok()??.last_pull;
    Some(CopyDetails {
        folder,
        bytes,
        records,
        last_pull,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_push_batch_stays_under_its_size_but_always_sends_one() {
        use domain::hlc::Hlc;
        use domain::test_support::test_id;
        // A Garage order of `vehicles` IDs: about 40 bytes each as JSON.
        let order = |n: u32, vehicles: u32| {
            Operation::new(
                test_id(n),
                Hlc::new(UnixMillis::from_millis(1_700_000_000_000), 0).unwrap(),
                OperationChange::SetGarageOrder {
                    order: (0..vehicles).map(test_id).collect(),
                },
            )
        };
        assert_eq!(
            first_batch((0..50).map(|n| order(n, 1)).collect()).len(),
            50
        );
        // About 600 KB each: the second would pass 1 MB.
        let big = vec![order(1, 15_000), order(2, 15_000), order(3, 1)];
        assert_eq!(first_batch(big).len(), 1);
        // One bigger than the limit still goes, alone.
        assert_eq!(first_batch(vec![order(1, 40_000), order(2, 1)]).len(), 1);
        assert!(first_batch(Vec::new()).is_empty());
    }

    #[tokio::test]
    async fn starting_offline_now_stops_waiting_for_the_server() {
        let skipped = unless_skipped(std::future::pending::<Result<(), ServerFnError>>(), async {
        })
        .await;
        assert!(matches!(
            skipped,
            Err(ServerFnError::Request(
                dioxus_fullstack::RequestError::Timeout(_)
            ))
        ));
        let answered = unless_skipped(async { Ok::<_, ServerFnError>(7) }, async {}).await;
        assert!(matches!(answered, Ok(7)), "an answer wins over a skip");
        let waited =
            unless_skipped(async { Ok::<_, ServerFnError>(7) }, std::future::pending()).await;
        assert!(matches!(waited, Ok(7)));
    }

    #[test]
    fn a_named_instance_gets_its_own_folder() {
        let id: DatabaseId = domain::test_support::test_id(1);
        assert_eq!(folder_name(id, None), Some(id.to_string()));
        assert_eq!(folder_name(id, Some("")), Some(id.to_string()));
        assert_eq!(folder_name(id, Some("test2")), Some(format!("{id}-test2")));
        for hostile in ["../x", "a/b", "Test", "a b", "..", "x\\y"] {
            assert_eq!(folder_name(id, Some(hostile)), None, "{hostile}");
        }
    }
}
