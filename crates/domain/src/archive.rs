//! The archive format (phaseplan-6.md milestone 6, decision #093; idea 4): one versioned format
//! for a **vehicle file** and a **household backup**, documented in `docs/archive-format.md`.
//!
//! An archive is a `.zip` (written and read by the server; this module never touches files)
//! holding:
//! - [`MANIFEST_FILE`]: the [`Manifest`]: the format's name and version, what kind of archive
//!   it is, when and where it was made, the options it was made with, and the SHA-256 of
//!   [`DATA_FILE`], so a damaged file is caught before anything is read from it;
//! - [`DATA_FILE`]: the records ([`ArchiveData`]), as the app's own types;
//! - [`FILES_FOLDER`]: each photo and PDF, named by its SHA-256 ([`files`]).
//!
//! **Versioning:** the format has its own version ([`FORMAT_VERSION`]), apart from the schema
//! and the API. A file from a newer app is refused ([`ArchiveError::NewerVersion`]); one from an
//! older app is **upcast** step by step on its JSON ([`UPCASTERS`]) before it's read. The
//! records are the domain types' own serde forms, frozen by a sample file the tests compare
//! against (`crates/domain/fixtures/archive-v1.json`): a change that alters it needs a new
//! version and an upcaster, so files already made keep importing.
//!
//! **Never in a file:** passwords, PINs, sessions, device keys, sign-in lockouts, email links
//! (none of them has a place in [`ArchiveData`]).

mod check;
pub mod import;
mod options;
pub mod restore;

#[cfg(test)]
mod tests;

use core::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::access::{RoleGrant, RoleGrantId};
use crate::asset::{Asset, AssetId};
use crate::attachment::{Attachment, AttachmentId, FileHash};
use crate::custom_field::{CustomField, CustomFieldId};
use crate::custom_role::{CustomRole, CustomRoleId};
use crate::document::{AssetDocument, AssetDocumentId};
use crate::email::EmailAddress;
use crate::event::{Event, EventId};
use crate::garage::GarageOrder;
use crate::group::{Group, GroupId};
use crate::id::{DatabaseId, Id};
use crate::location::{SavedPlace, SavedPlaceId};
use crate::meter::{Meter, MeterId};
use crate::plate::{LicensePlate, LicensePlateId};
use crate::preferences::PreferenceChoices;
use crate::reference::{ReferenceDocument, ReferenceDocumentId};
use crate::requirement::{Bundle, BundleId, Requirement, RequirementId};
use crate::shop::{Shop, ShopId};
use crate::spec::{Spec, SpecId};
use crate::squawk::{Squawk, SquawkId};
use crate::template::{ScheduleTemplate, TemplateId};
use crate::time::UnixMillis;
use crate::usage::{Usage, UsageId};
use crate::user::{UserId, Username};
use crate::vehicle_type::{VehicleType, VehicleTypeId};

pub use check::people_named;
pub use options::{files, prepare};

/// The format's name, in every manifest: what tells an archive from any other JSON.
pub const FORMAT_NAME: &str = "vehicle-manager-archive";

/// The format's version. Raise it, and add an upcaster to [`UPCASTERS`], whenever
/// [`ArchiveData`]'s JSON changes.
pub const FORMAT_VERSION: u32 = 1;

/// The manifest's name in the `.zip`.
pub const MANIFEST_FILE: &str = "manifest.json";

/// The records' name in the `.zip`.
pub const DATA_FILE: &str = "data.json";

/// The folder holding the photos and PDFs in the `.zip`, each named `<sha256>.<ext>`.
pub const FILES_FOLDER: &str = "files/";

/// An archive file (for its ID).
#[derive(Debug)]
pub enum ArchiveFile {}

/// An archive's own ID, made when it's exported: importing the same file twice is caught by it.
pub type ArchiveId = Id<ArchiveFile>;

/// What an archive holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArchiveKind {
    /// One vehicle, its records and files, and the people they name.
    Vehicle,
    /// The whole household: every vehicle, person, and household record.
    Backup,
}

/// What an archive was made with: what it leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExportOptions {
    /// Photos and documents (their records and files).
    pub files: bool,
    /// Photos' originals, as taken: they hold the camera's location and details.
    pub originals: bool,
    /// Exact locations: events' and photos' coordinates, and saved places. Towns and place
    /// names are always kept (plan §3, Privacy).
    pub coordinates: bool,
}

impl ExportOptions {
    /// A household backup: everything.
    pub const BACKUP: Self = Self {
        files: true,
        originals: true,
        coordinates: true,
    };

    /// A vehicle file's starting choices (sketch part 2): files, but no originals and no exact
    /// locations.
    pub const VEHICLE: Self = Self {
        files: true,
        originals: false,
        coordinates: false,
    };
}

/// An archive's manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Always [`FORMAT_NAME`].
    pub format: String,
    /// The version its data is in.
    pub version: u32,
    /// What it holds.
    pub kind: ArchiveKind,
    /// Its own ID.
    pub id: ArchiveId,
    /// When it was made.
    pub made: UnixMillis,
    /// The version of the app that made it, e.g. `0.6.0`.
    pub app: String,
    /// The database its records came from.
    pub from: DatabaseId,
    /// What it was made with.
    pub options: ExportOptions,
    /// Files its records name that it doesn't hold (a desktop's copy hadn't downloaded them).
    #[serde(default)]
    pub left_out: Vec<FileHash>,
    /// The SHA-256 of [`DATA_FILE`].
    #[serde(rename = "data_sha256")]
    pub data_hash: FileHash,
}

/// What a new archive's manifest says, before its data is written (see [`encode`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewArchive {
    /// What it holds.
    pub kind: ArchiveKind,
    /// Its own ID.
    pub id: ArchiveId,
    /// When it's made.
    pub made: UnixMillis,
    /// The app's version.
    pub app: String,
    /// The database its records come from.
    pub from: DatabaseId,
    /// What it's made with.
    pub options: ExportOptions,
    /// Files it won't hold.
    pub left_out: Vec<FileHash>,
}

/// An archive's records.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveData {
    /// Everyone the records name (and, in a backup, everyone in the household).
    pub people: Vec<Person>,
    /// The vehicles: one in a vehicle file.
    pub vehicles: Vec<VehicleRecords>,
    /// The reference documents (recalls, bulletins) the vehicles' requirements name; in a
    /// backup, all of them.
    #[serde(default)]
    pub references: Vec<(ReferenceDocumentId, ReferenceDocument)>,
    /// The reference documents' own files: shared, so on no one vehicle.
    #[serde(default)]
    pub shared_attachments: Vec<(AttachmentId, Attachment)>,
    /// The household's own records: in a backup only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub household: Option<Household>,
}

/// A person the records name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// Their ID.
    pub id: UserId,
    /// Their username.
    pub username: Username,
    /// Their display name.
    pub display_name: String,
}

/// One vehicle and everything that is its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleRecords {
    /// Its ID.
    pub id: AssetId,
    /// The vehicle.
    pub asset: Asset,
    /// Its meters.
    #[serde(default)]
    pub meters: Vec<(MeterId, Meter)>,
    /// Its own fields.
    #[serde(default)]
    pub custom_fields: Vec<(CustomFieldId, CustomField)>,
    /// What it needs, and when.
    #[serde(default)]
    pub requirements: Vec<(RequirementId, Requirement)>,
    /// Requirements done together.
    #[serde(default)]
    pub bundles: Vec<(BundleId, Bundle)>,
    /// Its specs (oil, tires, …).
    #[serde(default)]
    pub specs: Vec<(SpecId, Spec)>,
    /// Its usages.
    #[serde(default)]
    pub usages: Vec<(UsageId, Usage)>,
    /// Its official documents.
    #[serde(default)]
    pub documents: Vec<(AssetDocumentId, AssetDocument)>,
    /// Its license plates.
    #[serde(default)]
    pub plates: Vec<(LicensePlateId, LicensePlate)>,
    /// Its squawks (their dispositions are on the events that made them).
    #[serde(default)]
    pub squawks: Vec<(SquawkId, Squawk)>,
    /// Its records: fuel-ups, readings, jobs, lifecycle events, corrections.
    #[serde(default)]
    pub events: Vec<(EventId, Event)>,
    /// Its photos and documents, and its records'.
    #[serde(default)]
    pub attachments: Vec<(AttachmentId, Attachment)>,
}

/// The household's own records, in a backup.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Household {
    /// Its groups.
    #[serde(default)]
    pub groups: Vec<(GroupId, Group)>,
    /// Its vehicle types.
    #[serde(default)]
    pub vehicle_types: Vec<(VehicleTypeId, VehicleType)>,
    /// Its schedule templates.
    #[serde(default)]
    pub templates: Vec<(TemplateId, ScheduleTemplate)>,
    /// Its custom roles.
    #[serde(default)]
    pub custom_roles: Vec<(CustomRoleId, CustomRole)>,
    /// Who holds which role where.
    #[serde(default)]
    pub grants: Vec<(RoleGrantId, RoleGrant)>,
    /// Its shops.
    #[serde(default)]
    pub shops: Vec<(ShopId, Shop)>,
    /// The household's preferences (its defaults, labor rate, and so on), as chosen: a
    /// setting not chosen follows the built-in default.
    #[serde(default)]
    pub preferences: PreferenceChoices,
    /// Each person's account details.
    #[serde(default)]
    pub accounts: Vec<Account>,
    /// Each person's saved places.
    #[serde(default)]
    pub places: Vec<(SavedPlaceId, SavedPlace)>,
}

/// A person's account details, in a backup (never a password, PIN, or session).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Who.
    pub user: UserId,
    /// Whether they're turned off.
    pub disabled: bool,
    /// Whether they must choose a new password at their next sign-in.
    pub must_change_password: bool,
    /// Their email address, if they gave one.
    #[serde(default)]
    pub email: Option<EmailAddress>,
    /// Their own preferences, as chosen: a setting not chosen follows the household's.
    #[serde(default)]
    pub preferences: PreferenceChoices,
    /// Their Garage order and pins.
    #[serde(default)]
    pub garage: Option<GarageOrder>,
}

/// An archive, encoded: its manifest, and the two JSON files for the `.zip`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded {
    /// The manifest.
    pub manifest: Manifest,
    /// [`MANIFEST_FILE`]'s bytes.
    pub manifest_json: Vec<u8>,
    /// [`DATA_FILE`]'s bytes.
    pub data_json: Vec<u8>,
}

/// Why an archive couldn't be read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    /// Not an archive of this app's (no manifest, or another format).
    NotAnArchive,
    /// Made by a newer app, in a format version this one doesn't know.
    NewerVersion {
        /// The file's version.
        version: u32,
    },
    /// Its data doesn't match the manifest's hash: changed or cut short.
    Damaged,
    /// Its JSON couldn't be read as the format says (why, for the log).
    Unreadable(String),
    /// A vehicle file without exactly one vehicle, or with household records; or a backup
    /// without them.
    WrongShape,
    /// A record names something the file doesn't hold.
    DanglingReference {
        /// What kind of record names it, e.g. `event`.
        from: &'static str,
        /// What it names, e.g. `meter`.
        to: &'static str,
        /// The ID it names.
        id: String,
    },
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnArchive => formatter.write_str("not an archive"),
            Self::NewerVersion { version } => {
                write!(formatter, "made by a newer app (format version {version})")
            }
            Self::Damaged => formatter.write_str("its data doesn't match its manifest"),
            Self::Unreadable(why) => write!(formatter, "unreadable: {why}"),
            Self::WrongShape => formatter.write_str("its records don't fit its kind"),
            Self::DanglingReference { from, to, id } => {
                write!(formatter, "a {from} names a {to} it doesn't hold ({id})")
            }
        }
    }
}

impl std::error::Error for ArchiveError {}

/// The most characters of a vehicle's name in a file name (the date and extension follow).
const NAME_MAX_CHARS: usize = 60;

/// A vehicle file's name: the vehicle's name and the date it was made (`2026-12-10`), e.g.
/// "Test truck 2026-12-10.zip" (see [`named_file`]).
#[must_use]
pub fn file_name(vehicle: &str, date: &str) -> String {
    named_file(vehicle, date, "zip")
}

/// A file named for a vehicle: its name, then `words`, then `.extension`, e.g. "Test truck
/// fuel-ups 2026-12-13.csv". Characters no file system allows (`/ \ : * ? " < > |` and control
/// characters) become `-`, and a long name is cut short; without a name, it's "Vehicle".
#[must_use]
pub fn named_file(vehicle: &str, words: &str, extension: &str) -> String {
    const NOT_ALLOWED: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    // The name with each character a file system refuses replaced, cut to its limit.
    let safe: String = vehicle
        .chars()
        .map(|character| {
            if character.is_control() || NOT_ALLOWED.contains(&character) {
                '-'
            } else {
                character
            }
        })
        .take(NAME_MAX_CHARS)
        .collect();
    let safe = safe.trim();
    let name = if safe.is_empty() { "Vehicle" } else { safe };
    format!("{name} {words}.{extension}")
}

/// Writes an archive's two JSON files (pretty-printed, so a person can read them), with the
/// data's hash in the manifest.
///
/// # Errors
///
/// [`ArchiveError::Unreadable`] if a record can't be written as JSON (it always can).
pub fn encode(archive: NewArchive, data: &ArchiveData) -> Result<Encoded, ArchiveError> {
    let data_json = serde_json::to_vec_pretty(data).map_err(|error| unreadable(&error))?;
    let manifest = Manifest {
        format: FORMAT_NAME.to_owned(),
        version: FORMAT_VERSION,
        kind: archive.kind,
        id: archive.id,
        made: archive.made,
        app: archive.app,
        from: archive.from,
        options: archive.options,
        left_out: archive.left_out,
        data_hash: FileHash::of(&data_json),
    };
    let manifest_json = serde_json::to_vec_pretty(&manifest).map_err(|error| unreadable(&error))?;
    Ok(Encoded {
        manifest,
        manifest_json,
        data_json,
    })
}

/// Reads an archive's manifest, refusing another format and a newer version.
///
/// # Errors
///
/// [`ArchiveError::NotAnArchive`], [`ArchiveError::NewerVersion`], or
/// [`ArchiveError::Unreadable`].
pub fn read_manifest(bytes: &[u8]) -> Result<Manifest, ArchiveError> {
    /// The two fields every version's manifest keeps, read first so a newer manifest's other
    /// fields are never needed to refuse it.
    #[derive(Deserialize)]
    struct Header {
        format: String,
        version: u32,
    }

    let header: Header = serde_json::from_slice(bytes).map_err(|_| ArchiveError::NotAnArchive)?;
    if header.format != FORMAT_NAME || header.version == 0 {
        return Err(ArchiveError::NotAnArchive);
    }
    if header.version > FORMAT_VERSION {
        return Err(ArchiveError::NewerVersion {
            version: header.version,
        });
    }
    serde_json::from_slice(bytes).map_err(|error| unreadable(&error))
}

/// Reads an archive's records: checked against the manifest's hash, upcast from its version,
/// and checked to fit its kind with every reference inside it resolving.
///
/// # Errors
///
/// [`ArchiveError::Damaged`], [`ArchiveError::NewerVersion`], [`ArchiveError::Unreadable`],
/// [`ArchiveError::WrongShape`], or [`ArchiveError::DanglingReference`].
pub fn read_data(manifest: &Manifest, bytes: &[u8]) -> Result<ArchiveData, ArchiveError> {
    if FileHash::of(bytes) != manifest.data_hash {
        return Err(ArchiveError::Damaged);
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|error| unreadable(&error))?;
    let value = upcast(UPCASTERS, manifest.version, value)?;
    let data: ArchiveData = serde_json::from_value(value).map_err(|error| unreadable(&error))?;
    check_shape(manifest.kind, &data)?;
    check::references(manifest.kind, &data)?;
    Ok(data)
}

/// One step of upcasting: version `n`'s data, as JSON, made into version `n + 1`'s.
pub type Upcaster = fn(Value) -> Result<Value, ArchiveError>;

/// The upcasters, oldest first: `UPCASTERS[0]` turns version 1 into version 2, and so on, so
/// there are always `FORMAT_VERSION - 1` of them.
pub const UPCASTERS: &[Upcaster] = &[];

/// `value`, in version `from`, upcast with `steps` (as [`UPCASTERS`]) to the newest version.
fn upcast(steps: &[Upcaster], from: u32, value: Value) -> Result<Value, ArchiveError> {
    // Version 1 needs every step; each later version skips the steps before it.
    let first_step = usize::try_from(from.saturating_sub(1))
        .map_err(|_| ArchiveError::NewerVersion { version: from })?;
    let remaining = steps
        .get(first_step..)
        .ok_or(ArchiveError::NewerVersion { version: from })?;
    remaining.iter().try_fold(value, |value, step| step(value))
}

/// A vehicle file holds exactly one vehicle and no household records; a backup has them.
fn check_shape(kind: ArchiveKind, data: &ArchiveData) -> Result<(), ArchiveError> {
    let fits = match kind {
        ArchiveKind::Vehicle => data.vehicles.len() == 1 && data.household.is_none(),
        ArchiveKind::Backup => data.household.is_some(),
    };
    if fits {
        Ok(())
    } else {
        Err(ArchiveError::WrongShape)
    }
}

/// Why JSON couldn't be read or written, for the log.
fn unreadable(error: &serde_json::Error) -> ArchiveError {
    ArchiveError::Unreadable(error.to_string())
}
