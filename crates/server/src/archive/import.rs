//! Importing a vehicle file (phaseplan-6.md 6d, decision #093). The household's Admin, in Admin
//! mode, only.
//!
//! 1. [`receive`]: the `.zip` is streamed to `data/imports/<token>.zip` (never held in memory),
//!    then read as [`summary`] reads it. Uploads over a day old are removed.
//! 2. [`summary`]: what it holds (step ①), who's in it with a suggestion for each (step ②), and
//!    the groups to put it in (step ③).
//! 3. [`import_vehicle`] with the choices: read again, planned (`domain::archive::import`), its
//!    files checked against their names and stored, and every record written **in one
//!    transaction** (`crate::commands::Batch`) as new commands, so it's all or nothing and
//!    desktops pull it as new changes. The upload is then removed.
//!
//! **An uploaded `.zip` is untrusted.** Before anything is unpacked, every entry must be one an
//! archive holds (`manifest.json`, `data.json`, `files/<sha256>.<ext>`; no folders, links, or
//! encryption) and within the size limits, alone and together. Each entry is read no further
//! than it says it is, and refused if it's longer; each file is refused if its contents don't
//! match the hash it's named by.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use axum::body::Body;
use domain::access::{ActiveMode, Actor, is_household_admin};
use domain::api::{
    AccountHere, ArchiveSummary, ImportOutcome, ImportProblem, PersonInFile, UploadToken,
    VehicleInFile,
};
use domain::archive::import::{Entry, Here, ImportChoices, Limits, Planned, entry, plan, suggest};
use domain::archive::{
    ArchiveData, ArchiveError, ArchiveKind, Manifest, VehicleRecords, read_data, read_manifest,
};
use domain::asset::AssetPatch;
use domain::attachment::{AttachmentPatch, FileHash};
use domain::command::Record;
use domain::custom_field::CustomFieldPatch;
use domain::document::AssetDocumentPatch;
use domain::event::EventPatch;
use domain::id::Id;
use domain::log_area;
use domain::meter::MeterPatch;
use domain::plate::LicensePlatePatch;
use domain::reference::ReferenceDocumentPatch;
use domain::requirement::{BundlePatch, RequirementPatch};
use domain::spec::SpecPatch;
use domain::squawk::SquawkPatch;
use domain::time::UnixMillis;
use domain::usage::UsagePatch;
use domain::user::UserPatch;
use http_body_util::BodyExt;
use storage::archive_imports::{ArchiveImport, is_known, record_import};
use storage::commands::RecordWriter;
use storage::files::FileStore;
use zip::ZipArchive;

use crate::commands::{ApplyError, Batch};
use crate::user_admin::AdminContext;

/// How long an upload waits to be imported before it's removed.
const UPLOAD_LIFETIME_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// Whether the person may import: the household's Admin, in Admin mode.
pub(crate) fn allowed(context: &AdminContext<'_>) -> bool {
    context.admin.mode == ActiveMode::Admin && is_household_admin(&context.admin.grants)
}

/// Logs a failure and answers "unavailable".
pub(super) fn failed(what: &str, error: &dyn std::fmt::Display) -> ImportOutcome {
    tracing::error!(target: log_area::APP, %error, what, "import failed");
    ImportOutcome::Unavailable
}

/// Refuses the file.
pub(super) fn refused(problem: ImportProblem) -> ImportOutcome {
    tracing::info!(target: log_area::APP, ?problem, "import refused");
    ImportOutcome::Refused { problem }
}

/// Where upload `token` waits.
pub(super) fn upload_path(folder: &Path, token: &UploadToken) -> PathBuf {
    folder.join(format!("{}.zip", token.as_str()))
}

/// Receives an uploaded `.zip` (the request's `body`), then answers what it holds.
pub async fn receive(context: &AdminContext<'_>, store: &FileStore, body: Body) -> ImportOutcome {
    if !allowed(context) {
        return ImportOutcome::NotAllowed;
    }
    match save_upload(store, body, context.clock.now()).await {
        Ok(token) => summary(context, store, &token).await,
        Err(outcome) => outcome,
    }
}

/// Writes an uploaded `.zip` to `data/imports/`, as it arrives; its token.
pub(super) async fn save_upload(
    store: &FileStore,
    body: Body,
    now: UnixMillis,
) -> Result<UploadToken, ImportOutcome> {
    let folder = store
        .imports_dir()
        .map_err(|error| failed("imports folder", &error))?;
    forget_old(&folder, now);
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|error| failed("upload name", &error))?;
    let token = UploadToken::from_bytes(random);
    let partial = folder.join(format!("{}.part", token.as_str()));
    let received = write_body(&partial, body, Limits::ARCHIVE.total).await;
    let outcome = match received {
        Ok(()) => std::fs::rename(&partial, upload_path(&folder, &token))
            .map_err(|error| failed("upload", &error)),
        Err(Received::TooLarge) => Err(refused(ImportProblem::TooLarge)),
        Err(Received::Failed(error)) => Err(failed("upload", &error)),
    };
    if let Err(outcome) = outcome {
        let _ = std::fs::remove_file(&partial);
        return Err(outcome);
    }
    tracing::info!(target: log_area::APP, upload = token.as_str(), "archive uploaded");
    Ok(token)
}

/// Why an upload wasn't kept.
pub(crate) enum Received {
    /// Over the limit.
    TooLarge,
    /// It couldn't be read or written.
    Failed(String),
}

/// Writes `body` to `path` as it arrives, up to `limit` bytes.
pub(crate) async fn write_body(path: &Path, mut body: Body, limit: u64) -> Result<(), Received> {
    let failed = |error: &dyn std::fmt::Display| Received::Failed(error.to_string());
    let mut file = File::create(path).map_err(|error| failed(&error))?;
    let mut written = 0_u64;
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|error| failed(&error))?;
        if let Ok(data) = frame.into_data() {
            written = written.saturating_add(data.len() as u64);
            if written > limit {
                return Err(Received::TooLarge);
            }
            file.write_all(&data).map_err(|error| failed(&error))?;
        }
    }
    file.sync_all().map_err(|error| failed(&error))
}

/// Removes uploads (and unfinished ones) over a day old.
pub(crate) fn forget_old(folder: &Path, now: UnixMillis) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let modified = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|since| i64::try_from(since.as_millis()).ok());
        if modified.is_some_and(|at| now.as_millis() - at > UPLOAD_LIFETIME_MILLIS)
            && let Err(error) = std::fs::remove_file(entry.path())
        {
            tracing::warn!(target: log_area::APP, %error, "couldn't remove an old upload");
        }
    }
}

/// Removes upload `token` (the person cancelled).
pub fn cancel(context: &AdminContext<'_>, store: &FileStore, token: &UploadToken) -> ImportOutcome {
    if !allowed(context) {
        return ImportOutcome::NotAllowed;
    }
    let folder = match store.imports_dir() {
        Ok(folder) => folder,
        Err(error) => return failed("imports folder", &error),
    };
    match std::fs::remove_file(upload_path(&folder, token)) {
        Ok(()) => ImportOutcome::Cancelled,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ImportOutcome::Cancelled,
        Err(error) => failed("cancel", &error),
    }
}

/// A `.zip`'s records, with where its files are.
pub(super) struct Unpacked {
    /// Its manifest.
    pub(super) manifest: Manifest,
    /// Its records.
    pub(super) data: ArchiveData,
    /// Each file's entry.
    pub(super) files: BTreeMap<FileHash, usize>,
}

/// Reads upload `token` (off the async threads: it's file work).
pub(super) async fn open(
    store: &FileStore,
    token: &UploadToken,
) -> Result<(Unpacked, PathBuf), ImportOutcome> {
    let folder = store
        .imports_dir()
        .map_err(|error| failed("imports folder", &error))?;
    let path = upload_path(&folder, token);
    let reading = path.clone();
    let unpacked = tokio::task::spawn_blocking(move || unpack(&reading, Limits::ARCHIVE))
        .await
        .map_err(|error| failed("reading", &error))?
        .map_err(refused)?;
    Ok((unpacked, path))
}

/// Reads the `.zip` at `path`, checking every entry first.
fn unpack(path: &Path, limits: Limits) -> Result<Unpacked, ImportProblem> {
    let file = File::open(path).map_err(|_| ImportProblem::UploadGone)?;
    let mut zip = ZipArchive::new(file).map_err(|_| ImportProblem::NotAnArchive)?;
    if zip.len() > limits.entries {
        return Err(ImportProblem::TooLarge);
    }
    let (mut manifest_at, mut data_at) = (None, None);
    let mut files = BTreeMap::new();
    let mut total = 0_u64;
    for index in 0..zip.len() {
        let found = zip
            .by_index_raw(index)
            .map_err(|_| ImportProblem::Damaged)?;
        if found.is_dir() || found.is_symlink() || found.encrypted() {
            return Err(ImportProblem::Unsafe);
        }
        let name = found.name().map_err(|_| ImportProblem::Unsafe)?;
        let kind = entry(&name).ok_or(ImportProblem::Unsafe)?;
        let size = found.size();
        total = total.saturating_add(size);
        if size > limits.for_entry(&kind) || total > limits.total {
            return Err(ImportProblem::TooLarge);
        }
        let first = match kind {
            Entry::Manifest => manifest_at.replace(index).is_none(),
            Entry::Data => data_at.replace(index).is_none(),
            Entry::File(hash) => files.insert(hash, index).is_none(),
        };
        if !first {
            return Err(ImportProblem::Unsafe);
        }
    }
    let (Some(manifest_at), Some(data_at)) = (manifest_at, data_at) else {
        return Err(ImportProblem::NotAnArchive);
    };
    let manifest =
        read_manifest(&read_entry(&mut zip, manifest_at)?).map_err(|error| problem(&error))?;
    let data =
        read_data(&manifest, &read_entry(&mut zip, data_at)?).map_err(|error| problem(&error))?;
    Ok(Unpacked {
        manifest,
        data,
        files,
    })
}

/// Entry `index`'s contents: no more than it says it holds (the limits were checked against
/// that), and refused if it holds more.
fn read_entry(zip: &mut ZipArchive<File>, index: usize) -> Result<Vec<u8>, ImportProblem> {
    let found = zip.by_index(index).map_err(|_| ImportProblem::Damaged)?;
    let declared = found.size();
    let mut bytes = Vec::new();
    found
        .take(declared.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| ImportProblem::Damaged)?;
    if bytes.len() as u64 == declared {
        Ok(bytes)
    } else {
        Err(ImportProblem::Unsafe)
    }
}

/// What a reading problem means to the person.
fn problem(error: &ArchiveError) -> ImportProblem {
    match error {
        ArchiveError::NotAnArchive | ArchiveError::Unreadable(_) => ImportProblem::NotAnArchive,
        ArchiveError::NewerVersion { .. } => ImportProblem::NewerVersion,
        ArchiveError::Damaged
        | ArchiveError::WrongShape
        | ArchiveError::DanglingReference { .. } => ImportProblem::Damaged,
    }
}

/// What this server has that a file's records may name.
async fn here(context: &AdminContext<'_>) -> Result<Here, ImportOutcome> {
    let database = context.database;
    let users = database
        .users()
        .await
        .map_err(|error| failed("users", &error))?;
    Ok(Here {
        users: users
            .into_iter()
            .map(|stored| (stored.id, stored.user.username))
            .collect(),
        taken: database
            .every_username()
            .await
            .map_err(|error| failed("usernames", &error))?,
        groups: database
            .groups()
            .await
            .map_err(|error| failed("groups", &error))?
            .into_iter()
            .map(|(id, _)| id)
            .collect(),
        vehicle_types: database
            .vehicle_types()
            .await
            .map_err(|error| failed("vehicle types", &error))?
            .into_iter()
            .map(|(id, _)| id)
            .collect(),
        vehicles: database
            .assets()
            .await
            .map_err(|error| failed("vehicles", &error))?
            .into_iter()
            .map(|(id, _)| id)
            .collect(),
    })
}

/// What upload `token` holds: a vehicle file, and what this server has to import it into, or
/// a backup, and what restoring it would lose.
pub async fn summary(
    context: &AdminContext<'_>,
    store: &FileStore,
    token: &UploadToken,
) -> ImportOutcome {
    if !allowed(context) {
        return ImportOutcome::NotAllowed;
    }
    let unpacked = match open(store, token).await {
        Ok((unpacked, _)) => unpacked,
        Err(outcome) => return outcome,
    };
    if unpacked.manifest.kind == ArchiveKind::Backup {
        return super::restore::backup_summary(context.database, token, &unpacked).await;
    }
    match summarize(context, token, unpacked).await {
        Ok(summary) => ImportOutcome::Ready {
            summary: Box::new(summary),
        },
        Err(outcome) => outcome,
    }
}

async fn summarize(
    context: &AdminContext<'_>,
    token: &UploadToken,
    unpacked: Unpacked,
) -> Result<ArchiveSummary, ImportOutcome> {
    let Unpacked { manifest, data, .. } = unpacked;
    let here = here(context).await?;
    let database = context.database;
    let vehicle = data.vehicles.first().map(|vehicle| VehicleInFile {
        asset: vehicle.asset.clone(),
        events: vehicle.events.len(),
        squawks: vehicle.squawks.len(),
        attachments: vehicle.attachments.len(),
        left_out: manifest.left_out.len(),
    });
    let already_here = match data.vehicles.first() {
        Some(vehicle) => database
            .is_known(domain::asset::Asset::ENTITY, vehicle.id.to_bytes())
            .await
            .map_err(|error| failed("vehicle", &error))?,
        None => false,
    };
    let imported_before = database
        .imported_as_is(manifest.id)
        .await
        .map_err(|error| failed("imports", &error))?;
    let people = data
        .people
        .iter()
        .map(|person| PersonInFile {
            person: person.clone(),
            suggestion: suggest(person, &here),
        })
        .collect();
    let accounts = database
        .users()
        .await
        .map_err(|error| failed("users", &error))?
        .into_iter()
        .map(|stored| AccountHere {
            id: stored.id,
            username: stored.user.username,
            display_name: stored.user.display_name,
        })
        .collect();
    let groups = database
        .groups()
        .await
        .map_err(|error| failed("groups", &error))?
        .into_iter()
        .map(|(id, group)| (id, group.name.as_str().to_owned()))
        .collect();
    Ok(ArchiveSummary {
        upload: token.clone(),
        manifest,
        vehicle,
        people,
        already_here,
        imported_before,
        accounts,
        groups,
    })
}

/// Imports upload `token`'s vehicle with `choices`.
pub async fn import_vehicle(
    context: &AdminContext<'_>,
    store: &FileStore,
    token: &UploadToken,
    choices: ImportChoices,
) -> ImportOutcome {
    if !allowed(context) {
        return ImportOutcome::NotAllowed;
    }
    match import(context, store, token, &choices).await {
        Ok(outcome) | Err(outcome) => outcome,
    }
}

async fn import(
    context: &AdminContext<'_>,
    store: &FileStore,
    token: &UploadToken,
    choices: &ImportChoices,
) -> Result<ImportOutcome, ImportOutcome> {
    let database = context.database;
    let (unpacked, path) = open(store, token).await?;
    if unpacked.manifest.kind != ArchiveKind::Vehicle {
        return Err(refused(ImportProblem::NotAVehicle));
    }
    let Some(vehicle) = unpacked.data.vehicles.first() else {
        return Err(refused(ImportProblem::Damaged));
    };
    if choices.as_copy.is_none() {
        let before = database
            .imported_as_is(unpacked.manifest.id)
            .await
            .map_err(|error| failed("imports", &error))?;
        if before.is_some() {
            return Err(refused(ImportProblem::AlreadyImported));
        }
        let here_already = database
            .is_known(domain::asset::Asset::ENTITY, vehicle.id.to_bytes())
            .await
            .map_err(|error| failed("vehicle", &error))?;
        if here_already {
            return Err(refused(ImportProblem::AlreadyHere));
        }
    }
    let here = here(context).await?;
    let mut stored_here = BTreeSet::new();
    for hash in domain::archive::files(&unpacked.data) {
        if !unpacked.files.contains_key(&hash)
            && database
                .is_stored(&hash)
                .await
                .map_err(|error| failed("files", &error))?
        {
            stored_here.insert(hash);
        }
    }
    let now = context.clock.now();
    let mut fresh = || {
        crate::ids::new_id::<domain::id::Device>(now)
            .ok()
            .map(|id| id.to_string())
    };
    let has_file =
        |hash: &FileHash| unpacked.files.contains_key(hash) || stored_here.contains(hash);
    let planned = plan(&unpacked.data, choices, &here, &mut fresh, &has_file)
        .map_err(|problem| refused(ImportProblem::Choices { problem }))?;
    store_files(context, store, &path, &unpacked, &planned).await?;
    let asset = write(context, &unpacked.manifest, choices, &planned)
        .await
        .map_err(|error| match error {
            ApplyError::Storage(storage::StorageError::Sqlx(sqlx::Error::Database(database)))
                if database.is_foreign_key_violation() =>
            {
                tracing::warn!(target: log_area::APP, %database, "an import's records point nowhere");
                refused(ImportProblem::Damaged)
            }
            other @ (ApplyError::Rejected(_)
            | ApplyError::Storage(_)
            | ApplyError::Clock(_)
            | ApplyError::NewId(_)
            | ApplyError::Origin(_)) => failed("writing", &other),
        })?;
    if let Err(error) = std::fs::remove_file(&path) {
        tracing::warn!(target: log_area::APP, %error, "couldn't remove an imported upload");
    }
    tracing::info!(target: log_area::APP, %asset, as_copy = choices.as_copy.is_some(), people_made = planned.new_people.len(), left_out = planned.left_out, "vehicle imported");
    Ok(ImportOutcome::Imported {
        asset,
        people_made: planned
            .new_people
            .iter()
            .map(|(_, user)| user.username.clone())
            .collect(),
        left_out: planned.left_out,
    })
}

/// Stores each file the planned records use that isn't here yet, from the `.zip`, refusing
/// the import if one's contents don't match its name. (One stored before a refusal is a file
/// no record uses, which the store's tidying removes.)
async fn store_files(
    context: &AdminContext<'_>,
    store: &FileStore,
    path: &Path,
    unpacked: &Unpacked,
    planned: &Planned,
) -> Result<(), ImportOutcome> {
    store_from_zip(
        context.database,
        store,
        path,
        unpacked,
        &planned.data,
        context.clock.now(),
    )
    .await
}

/// Stores each file `data` uses that's in the `.zip` at `path` and not here yet, refusing if
/// one's contents don't match its name.
pub(super) async fn store_from_zip(
    database: &storage::Database,
    store: &FileStore,
    path: &Path,
    unpacked: &Unpacked,
    data: &ArchiveData,
    now: UnixMillis,
) -> Result<(), ImportOutcome> {
    let mut wanted = Vec::new();
    for hash in domain::archive::files(data) {
        if let Some(index) = unpacked.files.get(&hash)
            && !database
                .is_stored(&hash)
                .await
                .map_err(|error| failed("files", &error))?
        {
            wanted.push((hash, *index));
        }
    }
    let store_on = store.clone();
    let path = path.to_path_buf();
    let stored = tokio::task::spawn_blocking(move || {
        let file = File::open(&path).map_err(|_| ImportProblem::UploadGone)?;
        let mut zip = ZipArchive::new(file).map_err(|_| ImportProblem::Damaged)?;
        let mut stored = Vec::new();
        for (hash, index) in wanted {
            let bytes = read_entry(&mut zip, index)?;
            if FileHash::of(&bytes) != hash {
                return Err(ImportProblem::Unsafe);
            }
            stored.push(
                store_on
                    .put(&bytes)
                    .map_err(|_| ImportProblem::UploadGone)?,
            );
        }
        Ok(stored)
    })
    .await
    .map_err(|error| failed("files", &error))?
    .map_err(|problem| {
        if problem == ImportProblem::UploadGone {
            failed("storing files", &"the upload or the store failed")
        } else {
            refused(problem)
        }
    })?;
    for file in stored {
        database
            .record_stored_file(&file, now)
            .await
            .map_err(|error| failed("files", &error))?;
    }
    Ok(())
}

/// Writes the planned records, and lists the import, in one transaction. Returns the vehicle's
/// ID here.
async fn write(
    context: &AdminContext<'_>,
    manifest: &Manifest,
    choices: &ImportChoices,
    planned: &Planned,
) -> Result<domain::asset::AssetId, ApplyError> {
    let device = crate::startup::server_device().unwrap_or(context.admin.device);
    let actor = Actor {
        user: context.admin.user,
        mode: context.admin.mode,
    };
    let data = &planned.data;
    let Some(vehicle) = data.vehicles.first() else {
        return Err(ApplyError::Storage(storage::StorageError::InvalidValue {
            column: "archive.vehicles",
        }));
    };
    let mut batch = Batch::begin(
        context.database,
        context.health,
        device,
        Some(actor),
        context.clock,
    )
    .await?;
    create_all(
        &mut batch,
        &storage::users::UserWriter,
        &planned.new_people,
        UserPatch::all,
        false,
    )
    .await?;
    // Reference documents and their files are the household's: one already here stays as it is.
    create_all(
        &mut batch,
        &storage::references::ReferenceDocumentWriter,
        &data.references,
        ReferenceDocumentPatch::all,
        true,
    )
    .await?;
    create_all(
        &mut batch,
        &storage::attachments::AttachmentWriter,
        &data.shared_attachments,
        AttachmentPatch::all,
        true,
    )
    .await?;
    write_vehicle(&mut batch, vehicle).await?;
    let summary = serde_json::json!({
        "vehicle": vehicle.id,
        "events": vehicle.events.len(),
        "attachments": vehicle.attachments.len(),
        "people_made": planned.new_people.len(),
        "left_out": planned.left_out,
    });
    let import = ArchiveImport {
        id: crate::ids::new_id(context.clock.now()).map_err(ApplyError::NewId)?,
        archive: manifest.id,
        kind: manifest.kind,
        from: manifest.from,
        as_copy: choices.as_copy.is_some(),
        at: context.clock.now(),
        by: Some(context.admin.user),
        summary: summary.to_string(),
    };
    record_import(batch.connection(), &import).await?;
    batch.commit().await?;
    Ok(vehicle.id)
}

/// Writes one vehicle and its own records.
pub(super) async fn write_vehicle(
    batch: &mut Batch<'_>,
    vehicle: &VehicleRecords,
) -> Result<(), ApplyError> {
    use storage::{assets, requirements, specs, usages};
    batch
        .create(
            &assets::AssetWriter,
            vehicle.id,
            AssetPatch::all(vehicle.asset.clone()),
        )
        .await?;
    create_all(
        batch,
        &assets::MeterWriter,
        &vehicle.meters,
        MeterPatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &assets::CustomFieldWriter,
        &vehicle.custom_fields,
        CustomFieldPatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &specs::SpecWriter,
        &vehicle.specs,
        SpecPatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &usages::UsageWriter,
        &vehicle.usages,
        UsagePatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &requirements::RequirementWriter,
        &vehicle.requirements,
        RequirementPatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &requirements::BundleWriter,
        &vehicle.bundles,
        BundlePatch::all,
        false,
    )
    .await?;
    write_paperwork_and_records(batch, vehicle).await
}

/// Writes a vehicle's plates, documents, records, squawks, and photos and documents.
async fn write_paperwork_and_records(
    batch: &mut Batch<'_>,
    vehicle: &VehicleRecords,
) -> Result<(), ApplyError> {
    use storage::{attachments, documents, events, squawks};
    create_all(
        batch,
        &documents::LicensePlateWriter,
        &vehicle.plates,
        LicensePlatePatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &documents::AssetDocumentWriter,
        &vehicle.documents,
        AssetDocumentPatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &events::EventWriter,
        &vehicle.events,
        EventPatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &squawks::SquawkWriter,
        &vehicle.squawks,
        SquawkPatch::all,
        false,
    )
    .await?;
    create_all(
        batch,
        &attachments::AttachmentWriter,
        &vehicle.attachments,
        AttachmentPatch::all,
        false,
    )
    .await
}

/// Creates each of `records` through `writer`, made a patch by `all`; with `unless_known`, one
/// that's here already (or was deleted here) is left as it is.
pub(super) async fn create_all<R, W>(
    batch: &mut Batch<'_>,
    writer: &W,
    records: &[(Id<R>, R)],
    all: fn(R) -> R::Patch,
    unless_known: bool,
) -> Result<(), ApplyError>
where
    R: Record + Clone,
    W: RecordWriter<R> + Sync,
{
    for (id, record) in records {
        if unless_known && is_known(batch.connection(), R::ENTITY, id.to_bytes()).await? {
            continue;
        }
        batch.create(writer, *id, all(record.clone())).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    const SMALL: Limits = Limits {
        entries: 4,
        manifest: 100,
        data: 1000,
        file: 1000,
        total: 1500,
    };

    /// A `.zip` of `entries` (deflated, so a large one is small), in a temporary folder.
    fn zip_of(entries: &[(&str, usize)]) -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, size) in entries {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(&vec![b'0'; *size]).unwrap();
        }
        let path = folder.path().join("upload.zip");
        std::fs::write(&path, zip.finish().unwrap().into_inner()).unwrap();
        (folder, path)
    }

    fn file_name(byte: char) -> String {
        format!("files/{}.jpg", byte.to_string().repeat(64))
    }

    #[test]
    fn an_entry_bigger_than_its_limit_is_refused_before_it_is_unpacked() {
        // 2 MB of zeros deflates to a few KB: a small zip bomb.
        let (_folder, path) = zip_of(&[("manifest.json", 10), ("data.json", 2_000_000)]);
        assert!(std::fs::metadata(&path).unwrap().len() < 10_000);
        assert_eq!(unpack(&path, SMALL).err(), Some(ImportProblem::TooLarge));
    }

    #[test]
    fn too_much_in_all_or_too_many_entries_is_refused() {
        let (_folder, path) = zip_of(&[
            ("manifest.json", 10),
            ("data.json", 10),
            (&file_name('a'), 900),
            (&file_name('b'), 900),
        ]);
        assert_eq!(unpack(&path, SMALL).err(), Some(ImportProblem::TooLarge));
        let (_folder, path) = zip_of(&[
            ("manifest.json", 10),
            ("data.json", 10),
            (&file_name('a'), 1),
            (&file_name('b'), 1),
            (&file_name('c'), 1),
        ]);
        assert_eq!(unpack(&path, SMALL).err(), Some(ImportProblem::TooLarge));
    }

    #[test]
    fn a_folder_is_unsafe() {
        let folder = tempfile::tempdir().unwrap();
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.add_directory("files/", SimpleFileOptions::default())
            .unwrap();
        let path = folder.path().join("upload.zip");
        std::fs::write(&path, zip.finish().unwrap().into_inner()).unwrap();
        assert_eq!(unpack(&path, SMALL).err(), Some(ImportProblem::Unsafe));
    }

    #[test]
    fn without_a_manifest_and_data_it_is_not_an_archive() {
        let (_folder, path) = zip_of(&[("data.json", 10)]);
        assert_eq!(
            unpack(&path, SMALL).err(),
            Some(ImportProblem::NotAnArchive)
        );
    }
}
