//! Restoring a household backup (phaseplan-6.md 6e, decision #093): everything here replaced
//! by what the backup holds.
//!
//! **Two ways in:**
//! - **Replacing a server in use** ([`replace`], sketch part 4): the household's Admin, in
//!   Admin mode. ① `backup_summary` says what the backup holds and what would be lost; ② a
//!   backup of what's here is made ([`prepare`]) and must be **downloaded** to the end
//!   (`backup::downloaded_for`); ③ and ④ the two sentences typed
//!   (`domain::archive::restore`). Each is checked again here, whatever the screen showed.
//! - **Restoring while setting up** a fresh server ([`receive_for_setup`], [`at_setup`],
//!   sketch part 5): proved by the setup code, as setup and Rebuild are.
//!
//! **Then it runs in the background** ([`status`] says how it's going, by the upload's token:
//! the Admin's own session ends with everyone's): the file read and checked; a snapshot of
//! the database saved in `data/backups/`; the files stored (each checked against its name);
//! then, **in one transaction**, every record, session, and paired device removed, the
//! backup's records written as new commands, and the database given a **new ID**, so every
//! desktop sees "the server changed" (#078). If anything fails, nothing is changed.
//!
//! **Passwords:** someone here with a password whom the backup holds keeps their password and
//! PIN; everyone else (not turned off) gets a temporary one, shown once, to change at their
//! first sign-in. Email addresses come from the backup.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use domain::access::{Actor, RoleGrantPatch};
use domain::api::{
    BackupOutcome, BackupSummary, ImportOutcome, ImportProblem, RestoreOutcome, RestoreProblem,
    UploadToken,
};
use domain::archive::restore::{FIRST_SENTENCE, HereNow, SECOND_SENTENCE, loss, typed_matches};
use domain::archive::{ArchiveData, ArchiveKind, Manifest};
use domain::attachment::{AttachmentPatch, FileHash};
use domain::custom_role::CustomRolePatch;
use domain::garage::GarageOrderPatch;
use domain::group::GroupPatch;
use domain::id::{DatabaseId, DeviceId};
use domain::location::SavedPlacePatch;
use domain::log_area;
use domain::preferences::{PreferenceChoices, PreferencesPatch};
use domain::reference::ReferenceDocumentPatch;
use domain::secret::Secret;
use domain::shop::ShopPatch;
use domain::sync::TemporaryPassword;
use domain::template::ScheduleTemplatePatch;
use domain::time::Clock;
use domain::user::{User, UserId, UserPatch};
use domain::vehicle_type::VehicleTypePatch;
use storage::Database;
use storage::archive_imports::{ArchiveImport, record_import};
use storage::files::FileStore;
use storage::restore::{clear_for_restore, set_database_id, set_email_on, set_password_on};

use super::backup::{self, BackupRequest};
use super::import::{self, Unpacked};
use crate::commands::{ApplyError, Batch};
use crate::health::Health;
use crate::user_admin::AdminContext;

/// What a restore runs with: owned, since it runs in the background.
#[derive(Clone)]
pub struct RestoreContext {
    /// The database.
    pub database: Database,
    /// The files store.
    pub store: FileStore,
    /// The server's health (an unhealthy server writes nothing).
    pub health: Health,
    /// The real clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The server's own device ID, for the commands it writes.
    pub device: DeviceId,
    /// Who's restoring (`None` while setting up: no one is signed in).
    pub actor: Option<Actor>,
}

/// The restore going on, or finished and not yet asked about.
struct Run {
    upload: UploadToken,
    outcome: Option<RestoreOutcome>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

fn run_state() -> std::sync::MutexGuard<'static, Option<Run>> {
    RUN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Logs a failure and answers "unavailable".
fn failed(what: &str, error: &dyn std::fmt::Display) -> RestoreOutcome {
    tracing::error!(target: log_area::APP, %error, what, "restore failed");
    RestoreOutcome::Unavailable
}

/// Refuses the restore.
fn refused(problem: RestoreProblem) -> RestoreOutcome {
    tracing::info!(target: log_area::APP, ?problem, "restore refused");
    RestoreOutcome::Refused { problem }
}

/// An import's answer as a restore's.
fn from_import(outcome: &ImportOutcome) -> RestoreOutcome {
    match outcome {
        ImportOutcome::Refused { problem } => refused(RestoreProblem::File { problem: *problem }),
        ImportOutcome::NotAllowed => RestoreOutcome::NotAllowed,
        ImportOutcome::Ready { .. } => refused(RestoreProblem::File {
            problem: ImportProblem::NotABackup,
        }),
        ImportOutcome::BackupReady { .. }
        | ImportOutcome::Imported { .. }
        | ImportOutcome::Cancelled
        | ImportOutcome::Unavailable => RestoreOutcome::Unavailable,
    }
}

/// What an uploaded backup holds, and what restoring it would lose here (step ①).
pub(super) async fn backup_summary(
    database: &Database,
    token: &UploadToken,
    unpacked: &Unpacked,
) -> ImportOutcome {
    let here = match here_now(database).await {
        Ok(here) => here,
        Err(error) => return import::failed("here", &error),
    };
    let data = &unpacked.data;
    ImportOutcome::BackupReady {
        summary: Box::new(BackupSummary {
            upload: token.clone(),
            manifest: unpacked.manifest.clone(),
            vehicles: data.vehicles.len(),
            records: data
                .vehicles
                .iter()
                .map(|vehicle| vehicle.events.len())
                .sum(),
            people: data.people.len(),
            attachments: data
                .vehicles
                .iter()
                .map(|vehicle| vehicle.attachments.len())
                .sum::<usize>()
                + data.shared_attachments.len(),
            vehicles_here: here.vehicles.len(),
            records_here: here.records.len(),
            loss: loss(&here, data),
        }),
    }
}

/// What's here that a restore replaces.
async fn here_now(database: &Database) -> Result<HereNow, storage::StorageError> {
    Ok(HereNow {
        vehicles: database
            .assets()
            .await?
            .into_iter()
            .map(|(id, _)| id)
            .collect(),
        records: database.every_event_id().await?,
        people: database
            .users()
            .await?
            .into_iter()
            .map(|stored| (stored.id, stored.user.username))
            .collect(),
    })
}

/// Step ②: makes the backup of what's here (originals included) that must be downloaded
/// before the backup uploaded as `upload` may replace it.
pub fn prepare(
    context: &AdminContext<'_>,
    store: &FileStore,
    upload: &UploadToken,
    request: &BackupRequest<'_>,
) -> BackupOutcome {
    if !import::allowed(context) {
        return BackupOutcome::NotAllowed;
    }
    let waiting = store
        .imports_dir()
        .is_ok_and(|folder| import::upload_path(&folder, upload).is_file());
    if !waiting {
        return BackupOutcome::Failed;
    }
    backup::start(
        context,
        store,
        BackupRequest {
            database_id: request.database_id,
            originals: true,
            zone: request.zone,
            app: request.app,
            for_restore: Some(upload.clone()),
        },
    )
}

/// Replaces everything here with the backup uploaded as `upload`, once its backup of now has
/// been downloaded and both sentences typed: starts it in the background.
pub fn replace(
    context: &AdminContext<'_>,
    restore: RestoreContext,
    upload: &UploadToken,
    first: &str,
    second: &str,
) -> RestoreOutcome {
    if !import::allowed(context) {
        return RestoreOutcome::NotAllowed;
    }
    if !backup::downloaded_for(upload) {
        return refused(RestoreProblem::NotDownloaded);
    }
    if !typed_matches(first, FIRST_SENTENCE) || !typed_matches(second, SECOND_SENTENCE) {
        return refused(RestoreProblem::Mistyped);
    }
    start(restore, upload)
}

/// Receives a backup uploaded while setting up a fresh server, if `code` is the setup code.
/// The caller counts a wrong code against the sign-in limit, as for setup.
pub async fn receive_for_setup(
    database: &Database,
    store: &FileStore,
    clock: &(dyn Clock + Sync),
    code: &str,
    body: Body,
) -> ImportOutcome {
    if !crate::setup::code_is_valid(code) {
        return ImportOutcome::NotAllowed;
    }
    match database.is_fresh().await {
        Ok(true) => {}
        Ok(false) => return ImportOutcome::NotAllowed,
        Err(error) => return import::failed("fresh", &error),
    }
    let token = match import::save_upload(store, body, clock.now()).await {
        Ok(token) => token,
        Err(outcome) => return outcome,
    };
    match import::open(store, &token).await {
        Ok((unpacked, _)) if unpacked.manifest.kind == ArchiveKind::Backup => {
            backup_summary(database, &token, &unpacked).await
        }
        Ok(_) => import::refused(ImportProblem::NotABackup),
        Err(outcome) => outcome,
    }
}

/// Restores the backup uploaded as `upload` onto this fresh server, if `code` is the setup
/// code: starts it in the background. The caller counts a wrong code, as for setup.
pub async fn at_setup(restore: RestoreContext, code: &str, upload: &UploadToken) -> RestoreOutcome {
    if !crate::setup::code_is_valid(code) {
        return RestoreOutcome::WrongCode;
    }
    match restore.database.is_fresh().await {
        Ok(true) => start(restore, upload),
        Ok(false) => refused(RestoreProblem::NotFresh),
        Err(error) => failed("fresh", &error),
    }
}

/// How the restore of `upload` is going. Its result is given once.
pub fn status(upload: &UploadToken) -> RestoreOutcome {
    let mut run = run_state();
    match run.as_mut() {
        Some(going) if going.upload == *upload => match going.outcome.take() {
            Some(outcome) => {
                *run = None;
                outcome
            }
            None => RestoreOutcome::Running,
        },
        _ => RestoreOutcome::NotAllowed,
    }
}

/// Starts restoring `upload` in the background, unless a restore is going on.
fn start(restore: RestoreContext, upload: &UploadToken) -> RestoreOutcome {
    {
        let mut run = run_state();
        if run.as_ref().is_some_and(|going| going.outcome.is_none()) {
            return RestoreOutcome::Running;
        }
        *run = Some(Run {
            upload: upload.clone(),
            outcome: None,
        });
    }
    let upload = upload.clone();
    tokio::spawn(async move {
        let outcome = restore_now(&restore, &upload).await;
        if let Some(going) = run_state().as_mut()
            && going.upload == upload
        {
            going.outcome = Some(outcome);
        }
    });
    RestoreOutcome::Started
}

/// Restores `upload` (what the background task runs; also called directly by tests).
pub async fn restore_now(context: &RestoreContext, upload: &UploadToken) -> RestoreOutcome {
    let (manifest, data, left_out, path) = match read_and_store(context, upload).await {
        Ok(ready) => ready,
        Err(outcome) => return outcome,
    };
    let now = context.clock.now();
    let passwords = match passwords_for(&context.database, &data).await {
        Ok(passwords) => passwords,
        Err(outcome) => return outcome,
    };
    let new_id: DatabaseId = match crate::ids::new_id(now) {
        Ok(id) => id,
        Err(error) => return failed("database id", &error),
    };
    if let Err(error) = write(context, &manifest, &data, &passwords, new_id).await {
        return write_failed(error);
    }
    crate::startup::replace_database_id(new_id);
    crate::setup::close();
    if let Err(error) = std::fs::remove_file(&path) {
        tracing::warn!(target: log_area::APP, %error, "couldn't remove a restored upload");
    }
    tracing::info!(
        target: log_area::APP,
        vehicles = data.vehicles.len(),
        people = data.people.len(),
        temporary = passwords.made.len(),
        left_out,
        %new_id,
        "backup restored: every desktop will see the server changed"
    );
    RestoreOutcome::Restored {
        passwords: passwords.made.into_iter().map(|(_, made)| made.0).collect(),
        left_out,
    }
}

/// Reads upload `upload` (it must be a backup), saves a snapshot of the database, and stores
/// the backup's files: its manifest, its records (less photos and documents whose files
/// didn't come), how many were left out, and where the upload is.
async fn read_and_store(
    context: &RestoreContext,
    upload: &UploadToken,
) -> Result<(Manifest, ArchiveData, usize, std::path::PathBuf), RestoreOutcome> {
    let (unpacked, path) = import::open(&context.store, upload)
        .await
        .map_err(|outcome| from_import(&outcome))?;
    if unpacked.manifest.kind != ArchiveKind::Backup {
        return Err(refused(RestoreProblem::File {
            problem: ImportProblem::NotABackup,
        }));
    }
    let database = &context.database;
    let now = context.clock.now();
    let folder = context
        .store
        .backups_dir()
        .map_err(|error| failed("backups folder", &error))?;
    database
        .snapshot_into(&folder, now)
        .await
        .map_err(|error| failed("snapshot", &error))?;
    import::store_from_zip(
        database,
        &context.store,
        &path,
        &unpacked,
        &unpacked.data,
        now,
    )
    .await
    .map_err(|outcome| from_import(&outcome))?;
    let mut stored = BTreeSet::new();
    for hash in domain::archive::files(&unpacked.data) {
        if database
            .is_stored(&hash)
            .await
            .map_err(|error| failed("files", &error))?
        {
            stored.insert(hash);
        }
    }
    let Unpacked {
        manifest, mut data, ..
    } = unpacked;
    let left_out =
        domain::archive::import::leave_out_missing_files(&mut data, &|hash: &FileHash| {
            stored.contains(hash)
        });
    Ok((manifest, data, left_out, path))
}

/// Why writing the backup's records failed, as an answer.
fn write_failed(error: ApplyError) -> RestoreOutcome {
    match error {
        ApplyError::Storage(storage::StorageError::Sqlx(sqlx::Error::Database(database)))
            if database.is_foreign_key_violation() =>
        {
            tracing::warn!(target: log_area::APP, %database, "a backup's records point nowhere");
            refused(RestoreProblem::File {
                problem: ImportProblem::Damaged,
            })
        }
        other @ (ApplyError::Rejected(_)
        | ApplyError::Storage(_)
        | ApplyError::Clock(_)
        | ApplyError::NewId(_)
        | ApplyError::Origin(_)) => failed("writing", &other),
    }
}

/// Who keeps their password, and the temporary ones made for the others.
struct Passwords {
    /// People here with a password whom the backup holds.
    keep: BTreeSet<UserId>,
    /// Everyone else not turned off: their temporary password, and its hash.
    made: Vec<(UserId, (TemporaryPassword, String))>,
}

/// Works out [`Passwords`] for restoring `data`.
async fn passwords_for(
    database: &Database,
    data: &ArchiveData,
) -> Result<Passwords, RestoreOutcome> {
    let with_passwords = database
        .people_with_passwords()
        .await
        .map_err(|error| failed("passwords", &error))?;
    let disabled: BTreeSet<UserId> = data
        .household
        .iter()
        .flat_map(|household| household.accounts.iter())
        .filter(|account| account.disabled)
        .map(|account| account.user)
        .collect();
    let mut passwords = Passwords {
        keep: BTreeSet::new(),
        made: Vec::new(),
    };
    for person in &data.people {
        if with_passwords.contains(&person.id) {
            passwords.keep.insert(person.id);
        } else if !disabled.contains(&person.id) {
            let (password, hash) = crate::user_admin::temporary_password()
                .await
                .map_err(|error| failed("password", &error))?;
            passwords.made.push((
                person.id,
                (
                    TemporaryPassword {
                        username: person.username.as_str().to_owned(),
                        display_name: person.display_name.clone(),
                        password: Secret::new(password.expose().to_owned()),
                    },
                    hash,
                ),
            ));
        }
    }
    Ok(passwords)
}

/// Replaces everything with `data`, in one transaction.
async fn write(
    context: &RestoreContext,
    manifest: &Manifest,
    data: &ArchiveData,
    passwords: &Passwords,
    new_id: DatabaseId,
) -> Result<(), ApplyError> {
    let now = context.clock.now();
    let household = data.household.clone().unwrap_or_default();
    let mut batch = Batch::begin(
        &context.database,
        context.health,
        context.device,
        context.actor,
        context.clock.as_ref(),
    )
    .await?;
    clear_for_restore(batch.connection(), &passwords.keep).await?;
    set_database_id(batch.connection(), new_id).await?;
    write_people(&mut batch, data, &household, passwords, now).await?;
    if household.preferences != PreferenceChoices::default() {
        batch
            .create(
                &storage::preferences::PreferencesWriter,
                new_id.cast(),
                PreferencesPatch::from_choices(&household.preferences),
            )
            .await?;
    }
    write_household(&mut batch, &household).await?;
    import::create_all(
        &mut batch,
        &storage::references::ReferenceDocumentWriter,
        &data.references,
        ReferenceDocumentPatch::all,
        false,
    )
    .await?;
    import::create_all(
        &mut batch,
        &storage::attachments::AttachmentWriter,
        &data.shared_attachments,
        AttachmentPatch::all,
        false,
    )
    .await?;
    for vehicle in &data.vehicles {
        import::write_vehicle(&mut batch, vehicle).await?;
    }
    write_grants_and_orders(&mut batch, &household).await?;
    let summary = serde_json::json!({
        "vehicles": data.vehicles.len(),
        "people": data.people.len(),
        "temporary_passwords": passwords.made.len(),
    });
    let import = ArchiveImport {
        id: crate::ids::new_id(now).map_err(ApplyError::NewId)?,
        archive: manifest.id,
        kind: manifest.kind,
        from: manifest.from,
        as_copy: false,
        at: now,
        by: context.actor.map(|actor| actor.user),
        summary: summary.to_string(),
    };
    record_import(batch.connection(), &import).await?;
    batch.commit().await
}

/// Writes the people: their accounts, passwords, email addresses, and preferences.
async fn write_people(
    batch: &mut Batch<'_>,
    data: &ArchiveData,
    household: &domain::archive::Household,
    passwords: &Passwords,
    now: domain::time::UnixMillis,
) -> Result<(), ApplyError> {
    let accounts: BTreeMap<UserId, &domain::archive::Account> = household
        .accounts
        .iter()
        .map(|account| (account.user, account))
        .collect();
    let temporary: BTreeMap<UserId, &str> = passwords
        .made
        .iter()
        .map(|(id, (_, hash))| (*id, hash.as_str()))
        .collect();
    for person in &data.people {
        let account = accounts.get(&person.id);
        let user = User {
            username: person.username.clone(),
            display_name: person.display_name.clone(),
            disabled: account.is_some_and(|account| account.disabled),
            must_change_password: temporary.contains_key(&person.id)
                || account.is_some_and(|account| account.must_change_password),
        };
        batch
            .create(&storage::users::UserWriter, person.id, UserPatch::all(user))
            .await?;
        if let Some(hash) = temporary.get(&person.id) {
            set_password_on(batch.connection(), person.id, hash, now).await?;
        }
        let Some(account) = account else {
            continue;
        };
        if let Some(email) = &account.email {
            set_email_on(batch.connection(), person.id, email).await?;
        }
        if account.preferences != PreferenceChoices::default() {
            batch
                .create(
                    &storage::preferences::PreferencesWriter,
                    person.id.cast(),
                    PreferencesPatch::from_choices(&account.preferences),
                )
                .await?;
        }
    }
    Ok(())
}

/// Writes who holds which role, and each person's Garage order (they name vehicles and
/// groups).
async fn write_grants_and_orders(
    batch: &mut Batch<'_>,
    household: &domain::archive::Household,
) -> Result<(), ApplyError> {
    import::create_all(
        batch,
        &storage::users::RoleGrantWriter,
        &household.grants,
        RoleGrantPatch::all,
        false,
    )
    .await?;
    for account in &household.accounts {
        if let Some(garage) = &account.garage {
            batch
                .create(
                    &storage::assets::GarageOrderWriter,
                    account.user.cast(),
                    GarageOrderPatch {
                        order: Some(garage.order.clone()),
                        pinned: Some(garage.pinned.clone()),
                    },
                )
                .await?;
        }
    }
    Ok(())
}

/// Writes the household's own records (all but the grants, written after the vehicles).
async fn write_household(
    batch: &mut Batch<'_>,
    household: &domain::archive::Household,
) -> Result<(), ApplyError> {
    import::create_all(
        batch,
        &storage::assets::GroupWriter,
        &household.groups,
        GroupPatch::all,
        false,
    )
    .await?;
    import::create_all(
        batch,
        &storage::vehicle_types::VehicleTypeWriter,
        &household.vehicle_types,
        VehicleTypePatch::all,
        false,
    )
    .await?;
    import::create_all(
        batch,
        &storage::custom_roles::CustomRoleWriter,
        &household.custom_roles,
        CustomRolePatch::all,
        false,
    )
    .await?;
    import::create_all(
        batch,
        &storage::templates::TemplateWriter,
        &household.templates,
        ScheduleTemplatePatch::all,
        false,
    )
    .await?;
    import::create_all(
        batch,
        &storage::shops::ShopWriter,
        &household.shops,
        ShopPatch::all,
        false,
    )
    .await?;
    import::create_all(
        batch,
        &storage::places::SavedPlaceWriter,
        &household.places,
        SavedPlacePatch::all,
        false,
    )
    .await
}
