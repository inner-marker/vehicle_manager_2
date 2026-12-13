//! Importing a vehicle file (phaseplan-6.md 6d, #093): the part that needs no database.
//!
//! - **What may be in the `.zip`** ([`entry`]): `manifest.json`, `data.json`, and
//!   `files/<sha256>.<ext>`, nothing else, within [`Limits`].
//! - **Who's who** ([`suggest`], [`free_username`]): each person in the file is linked to an
//!   account here or made as a new, empty one.
//! - **The records as they'll be written** ([`plan`]): as a copy every record gets a new ID
//!   (references remapped); people become the accounts chosen; the vehicle goes in the chosen
//!   group; a vehicle type, a parent, or a towed vehicle this server doesn't have is dropped;
//!   and a photo or document whose file didn't come is left out.
//!
//! IDs are remapped on the records' JSON: every ID is a `UUIDv7` string, so a string equal to
//! an old ID is that ID, wherever it is.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::asset::{AssetId, AssetName};
use crate::attachment::{Content, FileHash};
use crate::group::GroupId;
use crate::user::{User, UserId, Username};
use crate::vehicle_type::VehicleTypeId;

use super::{ArchiveData, DATA_FILE, FILES_FOLDER, MANIFEST_FILE, Person};

/// How much a `.zip` may hold, checked against what its entries say before any is unpacked,
/// and again as each is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Entries in all.
    pub entries: usize,
    /// `manifest.json`, unpacked.
    pub manifest: u64,
    /// `data.json`, unpacked.
    pub data: u64,
    /// One file, unpacked.
    pub file: u64,
    /// Everything, unpacked.
    pub total: u64,
}

impl Limits {
    /// The server's: 10 GB in all, a household's worth (#093).
    pub const ARCHIVE: Self = Self {
        entries: 500_000,
        manifest: 1024 * 1024,
        data: 1024 * 1024 * 1024,
        file: 1024 * 1024 * 1024,
        total: 10 * 1024 * 1024 * 1024,
    };

    /// The most entry `kind` may be, unpacked.
    #[must_use]
    pub const fn for_entry(&self, kind: &Entry) -> u64 {
        match kind {
            Entry::Manifest => self.manifest,
            Entry::Data => self.data,
            Entry::File(_) => self.file,
        }
    }
}

/// What an entry in the `.zip` is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// `manifest.json`.
    Manifest,
    /// `data.json`.
    Data,
    /// `files/<sha256>.<ext>`: a file, named by its hash.
    File(FileHash),
}

/// The file extensions an export writes (`server::archive::file_entry`).
const EXTENSIONS: [&str; 5] = ["jpg", "png", "heic", "pdf", "bin"];

/// What the entry `name` is, if it's one an archive may hold (anything else, a folder, a path
/// going up or elsewhere, a hash in capitals, refuses the whole file).
#[must_use]
pub fn entry(name: &str) -> Option<Entry> {
    match name {
        MANIFEST_FILE => return Some(Entry::Manifest),
        DATA_FILE => return Some(Entry::Data),
        _ => {}
    }
    let (stem, extension) = name.strip_prefix(FILES_FOLDER)?.split_once('.')?;
    if !EXTENSIONS.contains(&extension) {
        return None;
    }
    let hash = FileHash::parse(stem).ok()?;
    (hash.as_str() == stem).then_some(Entry::File(hash))
}

/// What becomes of a person in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "to", rename_all = "kebab-case")]
pub enum PersonChoice {
    /// They're this account here.
    Link {
        /// The account.
        user: UserId,
    },
    /// A new, empty account: no password and no role, so signed out until the Admin gives
    /// them both.
    New,
}

/// The import's choices (its steps ② and ③).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportChoices {
    /// As a copy, named this (every ID new); `None` to import it as it is.
    pub as_copy: Option<AssetName>,
    /// What becomes of each person in the file.
    pub people: Vec<(UserId, PersonChoice)>,
    /// The group it goes in.
    pub group: GroupId,
}

/// What this server has, that the file's records may name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Here {
    /// Its people, who a person in the file may be linked to.
    pub users: Vec<(UserId, Username)>,
    /// Every ID and username ever used here, deleted people's too: a new account takes
    /// neither.
    pub taken: Vec<(UserId, Username)>,
    /// Its groups.
    pub groups: BTreeSet<GroupId>,
    /// Its vehicle types.
    pub vehicle_types: BTreeSet<VehicleTypeId>,
    /// Its vehicles.
    pub vehicles: BTreeSet<AssetId>,
}

/// What a person in the file is suggested to be: the same account if it's here (a file from
/// this household), else the account with their username, else a new one.
#[must_use]
pub fn suggest(person: &Person, here: &Here) -> PersonChoice {
    here.users
        .iter()
        .find(|(id, _)| *id == person.id)
        .or_else(|| here.users.iter().find(|(_, name)| *name == person.username))
        .map_or(PersonChoice::New, |(user, _)| PersonChoice::Link {
            user: *user,
        })
}

/// `wanted`, or if it's taken, `wanted` with the first number that makes it free (`sam2`,
/// `sam3`, …), shortened to fit.
#[must_use]
pub fn free_username(wanted: &Username, taken: &BTreeSet<Username>) -> Username {
    if !taken.contains(wanted) {
        return wanted.clone();
    }
    // One more number than names taken: one of them is free.
    let last = taken.len().saturating_add(2);
    (2..=last)
        .filter_map(|number| {
            let suffix = number.to_string();
            let room = crate::user::USERNAME_MAX_CHARS.saturating_sub(suffix.len());
            let base: String = wanted.as_str().chars().take(room).collect();
            Username::parse(&format!("{base}{suffix}")).ok()
        })
        .find(|name| !taken.contains(name))
        .unwrap_or_else(|| wanted.clone())
}

/// Why the choices can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChoiceProblem {
    /// A person in the file has no choice, or a choice names someone not in it.
    PeopleNotChosen,
    /// A person is linked to an account that isn't here.
    NoSuchAccount,
    /// The group isn't here.
    NoSuchGroup,
    /// Two people in the file are linked to one account.
    LinkedTwice,
    /// A new ID couldn't be made.
    NoNewId,
}

/// The records to write, as they'll be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// The records, remapped and fixed.
    pub data: ArchiveData,
    /// The new accounts to make first.
    pub new_people: Vec<(UserId, User)>,
    /// How many photos and documents were left out because their files didn't come.
    pub left_out: usize,
}

/// The vehicle file `data` as it'll be written with `choices` on a server that has `here`.
/// `fresh` makes a new ID (as its string; `None` if it can't); `has_file` says whether a file
/// came in the `.zip` or is already here.
///
/// # Errors
///
/// What's wrong with the choices.
pub fn plan(
    data: &ArchiveData,
    choices: &ImportChoices,
    here: &Here,
    fresh: &mut dyn FnMut() -> Option<String>,
    has_file: &dyn Fn(&FileHash) -> bool,
) -> Result<Planned, ChoiceProblem> {
    if !here.groups.contains(&choices.group) {
        return Err(ChoiceProblem::NoSuchGroup);
    }
    let mut ids = BTreeMap::new();
    let new_people = people(data, choices, here, fresh, &mut ids)?;
    if choices.as_copy.is_some() {
        for id in vehicle_record_ids(data) {
            ids.insert(id, fresh().ok_or(ChoiceProblem::NoNewId)?);
        }
    }
    let mut planned = remap(data, &ids).ok_or(ChoiceProblem::NoNewId)?;
    for vehicle in &mut planned.vehicles {
        let own = vehicle.id;
        let asset = &mut vehicle.asset;
        asset.group = choices.group;
        if let Some(name) = &choices.as_copy {
            asset.name = name.clone();
        }
        asset.vehicle_type = asset
            .vehicle_type
            .filter(|kind| here.vehicle_types.contains(kind));
        asset.parent = asset.parent.filter(|parent| here.vehicles.contains(parent));
        for (_, event) in &mut vehicle.events {
            if let Some(fuel) = &mut event.fuel {
                fuel.towed
                    .retain(|towed| *towed != own && here.vehicles.contains(towed));
            }
        }
    }
    let left_out = leave_out_missing_files(&mut planned, has_file);
    Ok(Planned {
        data: planned,
        new_people,
        left_out,
    })
}

/// Each person's account: linked ones mapped to theirs; new ones made (their own ID kept
/// unless it's taken here).
fn people(
    data: &ArchiveData,
    choices: &ImportChoices,
    here: &Here,
    fresh: &mut dyn FnMut() -> Option<String>,
    ids: &mut BTreeMap<String, String>,
) -> Result<Vec<(UserId, User)>, ChoiceProblem> {
    let chosen: BTreeMap<UserId, PersonChoice> = choices.people.iter().copied().collect();
    let in_file: BTreeSet<UserId> = data.people.iter().map(|person| person.id).collect();
    if chosen.len() != choices.people.len()
        || chosen.keys().copied().collect::<BTreeSet<_>>() != in_file
    {
        return Err(ChoiceProblem::PeopleNotChosen);
    }
    let everyone = || here.users.iter().chain(&here.taken);
    let mut taken: BTreeSet<Username> = everyone().map(|(_, name)| name.clone()).collect();
    let mut linked = BTreeSet::new();
    let mut made = Vec::new();
    for person in &data.people {
        match chosen.get(&person.id) {
            Some(PersonChoice::Link { user }) => {
                if !here.users.iter().any(|(id, _)| id == user) {
                    return Err(ChoiceProblem::NoSuchAccount);
                }
                if !linked.insert(*user) {
                    return Err(ChoiceProblem::LinkedTwice);
                }
                ids.insert(person.id.to_string(), user.to_string());
            }
            Some(PersonChoice::New) => {
                let id = if everyone().any(|(id, _)| *id == person.id) {
                    let new: UserId = fresh()
                        .and_then(|id| id.parse().ok())
                        .ok_or(ChoiceProblem::NoNewId)?;
                    ids.insert(person.id.to_string(), new.to_string());
                    new
                } else {
                    person.id
                };
                let username = free_username(&person.username, &taken);
                taken.insert(username.clone());
                made.push((
                    id,
                    User {
                        username,
                        display_name: person.display_name.clone(),
                        disabled: false,
                        must_change_password: true,
                    },
                ));
            }
            None => return Err(ChoiceProblem::PeopleNotChosen),
        }
    }
    Ok(made)
}

/// The IDs of every record that belongs to a vehicle in `data` (not its people, reference
/// documents, or their files, which are shared).
fn vehicle_record_ids(data: &ArchiveData) -> Vec<String> {
    fn add<T>(ids: &mut Vec<String>, records: &[(crate::id::Id<T>, impl Sized)]) {
        ids.extend(records.iter().map(|(id, _)| id.to_string()));
    }
    let mut ids = Vec::new();
    for vehicle in &data.vehicles {
        ids.push(vehicle.id.to_string());
        add(&mut ids, &vehicle.meters);
        add(&mut ids, &vehicle.custom_fields);
        add(&mut ids, &vehicle.requirements);
        add(&mut ids, &vehicle.bundles);
        add(&mut ids, &vehicle.specs);
        add(&mut ids, &vehicle.usages);
        add(&mut ids, &vehicle.documents);
        add(&mut ids, &vehicle.plates);
        add(&mut ids, &vehicle.squawks);
        add(&mut ids, &vehicle.events);
        add(&mut ids, &vehicle.attachments);
    }
    ids
}

/// `data` with every ID in `ids` replaced by its new one (`None` if it no longer reads, which
/// a new ID of the right shape never causes).
#[must_use]
pub fn remap(data: &ArchiveData, ids: &BTreeMap<String, String>) -> Option<ArchiveData> {
    if ids.is_empty() {
        return Some(data.clone());
    }
    let mut value = serde_json::to_value(data).ok()?;
    replace(&mut value, ids);
    serde_json::from_value(value).ok()
}

/// Replaces each string in `value` that's a key of `ids`.
fn replace(value: &mut Value, ids: &BTreeMap<String, String>) {
    match value {
        Value::String(text) => {
            if let Some(new) = ids.get(text.as_str()) {
                new.clone_into(text);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| replace(item, ids)),
        Value::Object(fields) => fields.values_mut().for_each(|field| replace(field, ids)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Leaves out photos and documents whose file didn't come (a missing thumbnail, original, or
/// EXIF file is just taken off), and a main photo so left out. Says how many were left out.
pub fn leave_out_missing_files(
    data: &mut ArchiveData,
    has_file: &dyn Fn(&FileHash) -> bool,
) -> usize {
    let mut left_out = 0;
    let mut keep = |attachments: &mut Vec<(
        crate::attachment::AttachmentId,
        crate::attachment::Attachment,
    )>| {
        let before = attachments.len();
        attachments.retain(|(_, attachment)| has_file(&attachment.file.hash));
        left_out += before - attachments.len();
        for (_, attachment) in attachments.iter_mut() {
            if attachment
                .thumbnail
                .as_ref()
                .is_some_and(|thumbnail| !has_file(&thumbnail.hash))
            {
                attachment.thumbnail = None;
            }
            if let Content::Photo {
                metadata, original, ..
            } = &mut attachment.content
            {
                if original
                    .as_ref()
                    .is_some_and(|kept| !has_file(&kept.file.hash))
                {
                    *original = None;
                }
                if metadata
                    .raw
                    .as_ref()
                    .is_some_and(|raw| !has_file(&raw.hash))
                {
                    metadata.raw = None;
                }
            }
        }
    };
    for vehicle in &mut data.vehicles {
        keep(&mut vehicle.attachments);
        let kept: BTreeSet<_> = vehicle.attachments.iter().map(|(id, _)| *id).collect();
        vehicle.asset.main_photo = vehicle
            .asset
            .main_photo
            .filter(|photo| kept.contains(photo));
    }
    keep(&mut data.shared_attachments);
    left_out
}
