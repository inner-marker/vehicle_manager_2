//! Exporting a vehicle as an archive (phaseplan-6.md 6c, decision #093; the format is
//! `domain::archive`).
//!
//! [`export_vehicle`] gathers everything that is the vehicle's own, the reference documents its
//! requirements name (with their files), and the people its records name; leaves out what the
//! options say ([`domain::archive::prepare`]); and writes the `.zip` (`write_zip`): the
//! manifest and records deflated, each photo and PDF stored as it is (they're compressed
//! already).
//!
//! It runs on the server and, from its copy and the files it has, on a desktop offline: a file
//! the desktop hasn't downloaded is listed in the manifest as left out.
//!
//! **Who:** anyone with the **export-vehicle** permission on the vehicle, in a mode that allows
//! it (Maintainers and Admins, and custom roles that tick it).
//!
//! The archive is built in memory: a vehicle file is its records and its files, tens of
//! megabytes for most vehicles. A household backup (6e) is streamed instead.

pub mod backup;
pub mod import;
pub mod restore;

use std::collections::BTreeSet;
use std::io::{Cursor, Write};

use domain::access::AssetAction;
use domain::api::AssetsOutcome;
use domain::archive::{
    ArchiveData, ArchiveId, ArchiveKind, DATA_FILE, Encoded, ExportOptions, FILES_FOLDER,
    MANIFEST_FILE, NewArchive, Person, VehicleRecords,
};
use domain::asset::{Asset, AssetId};
use domain::attachment::{AttachmentOwner, FileHash, FileType};
use domain::location::TimeZone;
use domain::log_area;
use storage::StorageError;
use storage::files::Files;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::assets::AssetsContext;

/// A finished archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedArchive {
    /// Its file name, e.g. "Test truck 2026-12-10.zip".
    pub name: String,
    /// The `.zip`.
    pub bytes: Vec<u8>,
    /// How many files its records name that it doesn't hold.
    pub left_out: usize,
}

/// What exporting a vehicle came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportOutcome {
    /// The archive.
    Exported(ExportedArchive),
    /// No such vehicle, or the person can't see it.
    NotFound,
    /// The person may not export it (in this mode).
    NotAllowed,
    /// Something went wrong (logged).
    Unavailable,
}

/// Exports vehicle `asset` with `options`, its file named with today's date in `zone`;
/// `app` is the app's version, for the manifest.
pub async fn export_vehicle(
    context: &AssetsContext<'_>,
    files: &Files,
    asset: AssetId,
    options: ExportOptions,
    zone: &TimeZone,
    app: &str,
) -> ExportOutcome {
    let vehicle = match context.allowed(asset, AssetAction::ExportVehicle).await {
        Ok(vehicle) => vehicle,
        Err(AssetsOutcome::NotAllowed) => {
            tracing::debug!(target: log_area::APP, %asset, "export refused: not allowed");
            return ExportOutcome::NotAllowed;
        }
        Err(AssetsOutcome::NotFound) => return ExportOutcome::NotFound,
        Err(_) => return ExportOutcome::Unavailable,
    };
    match build(context, files, asset, vehicle, options, zone, app).await {
        Ok(archive) => {
            tracing::info!(
                target: log_area::APP,
                %asset,
                bytes = archive.bytes.len(),
                left_out = archive.left_out,
                "vehicle exported"
            );
            ExportOutcome::Exported(archive)
        }
        Err(error) => {
            tracing::error!(target: log_area::APP, %asset, %error, "export failed");
            ExportOutcome::Unavailable
        }
    }
}

/// Why an archive couldn't be made.
#[derive(Debug)]
pub enum BuildError {
    /// Reading the records failed.
    Storage(StorageError),
    /// Writing the records failed.
    Archive(domain::archive::ArchiveError),
    /// Writing the `.zip` failed.
    Zip(zip::result::ZipError),
    /// Writing the file failed.
    Io(std::io::Error),
    /// No new ID.
    Id(crate::ids::NewIdError),
    /// No date.
    Date(domain::dates::DateError),
}

impl core::fmt::Display for BuildError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Storage(error) => write!(formatter, "storage: {error}"),
            Self::Archive(error) => write!(formatter, "archive: {error}"),
            Self::Zip(error) => write!(formatter, "zip: {error}"),
            Self::Io(error) => write!(formatter, "writing: {error}"),
            Self::Id(error) => write!(formatter, "id: {error}"),
            Self::Date(error) => write!(formatter, "date: {error:?}"),
        }
    }
}

async fn build(
    context: &AssetsContext<'_>,
    files: &Files,
    asset: AssetId,
    vehicle: Asset,
    options: ExportOptions,
    zone: &TimeZone,
    app: &str,
) -> Result<ExportedArchive, BuildError> {
    let now = context.clock.now();
    let name = domain::archive::file_name(
        vehicle.name.as_str(),
        &domain::dates::today(now, zone).map_err(BuildError::Date)?,
    );
    let mut data = gather(context, asset, vehicle)
        .await
        .map_err(BuildError::Storage)?;
    domain::archive::prepare(ArchiveKind::Vehicle, options, &mut data);

    let wanted = domain::archive::files(&data);
    let (held, left_out) = read_files(files, &wanted)
        .await
        .map_err(BuildError::Storage)?;
    if !left_out.is_empty() {
        tracing::debug!(target: log_area::APP, %asset, missing = left_out.len(), "files left out of the export");
    }
    let left_out_count = left_out.len();
    let encoded = domain::archive::encode(
        NewArchive {
            kind: ArchiveKind::Vehicle,
            id: archive_id(now)?,
            made: now,
            app: app.to_owned(),
            from: context.database_id,
            options,
            left_out,
        },
        &data,
    )
    .map_err(BuildError::Archive)?;
    let bytes = write_zip(&encoded, &held)?;
    Ok(ExportedArchive {
        name,
        bytes,
        left_out: left_out_count,
    })
}

/// A new archive's own ID.
pub(crate) fn archive_id(now: domain::time::UnixMillis) -> Result<ArchiveId, BuildError> {
    crate::ids::new_id(now).map_err(BuildError::Id)
}

/// Everything that is vehicle `asset`'s own, the reference documents its requirements name,
/// and the people its records name.
async fn gather(
    context: &AssetsContext<'_>,
    asset: AssetId,
    vehicle: Asset,
) -> Result<ArchiveData, StorageError> {
    let database = context.database;
    let records = vehicle_records(database, asset, vehicle).await?;

    // The reference documents its requirements name, and their own files.
    let named: BTreeSet<_> = records
        .requirements
        .iter()
        .filter_map(|(_, requirement)| requirement.reference)
        .collect();
    let references: Vec<_> = database
        .reference_documents()
        .await?
        .into_iter()
        .filter(|(id, _)| named.contains(id))
        .collect();
    let shared_attachments = if named.is_empty() {
        Vec::new()
    } else {
        shared_attachments(database)
            .await?
            .into_iter()
            .filter(|(_, attachment)| {
                matches!(attachment.owner, AttachmentOwner::Reference { reference } if named.contains(&reference))
            })
            .collect()
    };

    let mut data = ArchiveData {
        people: Vec::new(),
        vehicles: vec![records],
        references,
        shared_attachments,
        household: None,
    };
    let people = domain::archive::people_named(&data);
    data.people = people_from(database, |id, _| people.contains(&id)).await?;
    Ok(data)
}

/// Vehicle `asset`'s own records.
pub(crate) async fn vehicle_records(
    database: &storage::Database,
    asset: AssetId,
    vehicle: Asset,
) -> Result<VehicleRecords, StorageError> {
    Ok(VehicleRecords {
        id: asset,
        asset: vehicle,
        meters: database.meters_of(asset).await?,
        custom_fields: database.custom_fields_of(asset).await?,
        requirements: database.requirements_of(asset).await?,
        bundles: database.bundles_of(asset).await?,
        specs: database.specs_of(asset).await?,
        usages: database.usages_of(asset).await?,
        documents: database.documents_of(asset).await?,
        plates: database.plates_of(asset).await?,
        squawks: database.squawks_of(asset).await?,
        events: database.events_of(asset).await?,
        attachments: database.attachments_of(asset).await?,
    })
}

/// The reference documents' own photos and documents (on no one vehicle).
pub(crate) async fn shared_attachments(
    database: &storage::Database,
) -> Result<
    Vec<(
        domain::attachment::AttachmentId,
        domain::attachment::Attachment,
    )>,
    StorageError,
> {
    Ok(database
        .all_attachments()
        .await?
        .into_iter()
        .filter(|(_, attachment)| matches!(attachment.owner, AttachmentOwner::Reference { .. }))
        .collect())
}

/// The people `wanted` picks (given each one's ID and whether they're deleted): deleted people
/// too, since records still name them.
pub(crate) async fn people_from(
    database: &storage::Database,
    wanted: impl Fn(domain::user::UserId, bool) -> bool,
) -> Result<Vec<Person>, StorageError> {
    Ok(database
        .every_user()
        .await?
        .into_iter()
        .filter(|(stored, deleted)| wanted(stored.id, *deleted))
        .map(|(stored, _)| Person {
            id: stored.id,
            username: stored.user.username,
            display_name: stored.user.display_name,
        })
        .collect())
}

/// The files in `wanted` that `files` holds, and the ones it doesn't.
async fn read_files(
    files: &Files,
    wanted: &BTreeSet<FileHash>,
) -> Result<(Vec<(FileHash, Vec<u8>)>, Vec<FileHash>), StorageError> {
    let mut held = Vec::with_capacity(wanted.len());
    let mut missing = Vec::new();
    for hash in wanted {
        match files.get(hash).await? {
            Some(bytes) => held.push((hash.clone(), bytes)),
            None => missing.push(hash.clone()),
        }
    }
    Ok((held, missing))
}

/// The `.zip`: the manifest and records deflated, then each file stored as it is under
/// `files/<sha256>.<ext>`.
/// The manifest and records, deflated, at the start of a `.zip`.
pub(crate) fn write_zip_to<W: Write + std::io::Seek>(
    zip: &mut ZipWriter<W>,
    encoded: &Encoded,
) -> Result<(), BuildError> {
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in [
        (MANIFEST_FILE, &encoded.manifest_json),
        (DATA_FILE, &encoded.data_json),
    ] {
        zip.start_file(name, deflated).map_err(BuildError::Zip)?;
        zip.write_all(bytes).map_err(BuildError::Io)?;
    }
    Ok(())
}

/// The `.zip` in memory (a vehicle's file).
fn write_zip(encoded: &Encoded, files: &[(FileHash, Vec<u8>)]) -> Result<Vec<u8>, BuildError> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        // A single file may be past 4 GB only in theory; this keeps it readable if one is.
        .large_file(files.iter().any(|(_, bytes)| {
            u64::try_from(bytes.len()).map_or(true, |length| length > u64::from(u32::MAX))
        }));
    write_zip_to(&mut zip, encoded)?;
    for (hash, bytes) in files {
        zip.start_file(file_entry(hash, bytes), stored)
            .map_err(BuildError::Zip)?;
        zip.write_all(bytes).map_err(BuildError::Io)?;
    }
    zip.finish()
        .map(Cursor::into_inner)
        .map_err(BuildError::Zip)
}

/// A file's name in the `.zip`: `files/<sha256>.<ext>`, its extension from its first bytes
/// (`bin` for a photo's metadata, which is neither a photo nor a PDF).
#[must_use]
pub fn file_entry(hash: &FileHash, bytes: &[u8]) -> String {
    let extension = match FileType::sniff(bytes) {
        Some(FileType::Jpeg) => "jpg",
        Some(FileType::Png) => "png",
        Some(FileType::Heic) => "heic",
        Some(FileType::Pdf) => "pdf",
        None => "bin",
    };
    format!("{FILES_FOLDER}{}.{extension}", hash.as_str())
}
