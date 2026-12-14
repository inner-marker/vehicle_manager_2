//! Every reference inside an archive resolves: a record never names a meter, event, person, or
//! file record the archive doesn't hold, so an import never writes a record pointing nowhere.
//!
//! A vehicle file's vehicle names its group and its household vehicle type, and its fuel-ups
//! the vehicles they towed, none of which are in it: the import chooses the group, and drops a
//! type or a towed vehicle it doesn't have. In a backup the group and type must be there.

use core::fmt;
use std::collections::BTreeSet;

use crate::access::GrantTarget;
use crate::attachment::{Attachment, AttachmentOwner};
use crate::event::{Event, Finalizer, Performer};
use crate::id::Id;
use crate::user::UserId;

use super::{ArchiveData, ArchiveError, ArchiveKind, Household, VehicleRecords};

/// Everyone `data`'s records name: who logged, performed, or finalized an event, opened a
/// squawk, or added a document, plate, attachment, or reference document. An export lists
/// them in [`ArchiveData::people`].
#[must_use]
pub fn people_named(data: &ArchiveData) -> BTreeSet<UserId> {
    let mut people = BTreeSet::new();
    for vehicle in &data.vehicles {
        for (_, event) in &vehicle.events {
            people.insert(event.logged_by);
            if let Some(Performer::User { user }) = &event.performed_by {
                people.insert(*user);
            }
            if let Some(finalized) = event.finalized
                && let Finalizer::User(user) = finalized.by
            {
                people.insert(user);
            }
        }
        people.extend(vehicle.squawks.iter().map(|(_, squawk)| squawk.opened_by));
        people.extend(
            vehicle
                .documents
                .iter()
                .map(|(_, document)| document.added_by),
        );
        people.extend(vehicle.plates.iter().map(|(_, plate)| plate.added_by));
        people.extend(vehicle.attachments.iter().map(|(_, file)| file.added_by));
    }
    people.extend(
        data.references
            .iter()
            .map(|(_, reference)| reference.added_by),
    );
    people.extend(
        data.shared_attachments
            .iter()
            .map(|(_, file)| file.added_by),
    );
    people
}

/// Checks every reference in `data`.
///
/// # Errors
///
/// [`ArchiveError::DanglingReference`] naming the first one that doesn't resolve.
pub(super) fn references(kind: ArchiveKind, data: &ArchiveData) -> Result<(), ArchiveError> {
    let people = ids(data.people.iter().map(|person| person.id));
    let references = ids(data.references.iter().map(|(id, _)| *id));
    let places = ids(data
        .household
        .iter()
        .flat_map(|household| &household.places)
        .map(|(id, _)| *id));

    for vehicle in &data.vehicles {
        Vehicle::new(vehicle, &people, &references, &places).check()?;
    }
    for (_, reference) in &data.references {
        need(&people, reference.added_by, "reference", "person")?;
        if let Some(older) = reference.supersedes {
            need(&references, older, "reference", "reference")?;
        }
    }
    for (_, attachment) in &data.shared_attachments {
        let AttachmentOwner::Reference { reference } = attachment.owner else {
            return Err(dangling("shared file", "reference", &"none"));
        };
        need(&references, reference, "shared file", "reference")?;
        need(&people, attachment.added_by, "shared file", "person")?;
    }
    match (&data.household, kind) {
        (Some(household), ArchiveKind::Backup) => check_household(household, data, &people),
        _ => Ok(()),
    }
}

/// One vehicle's own IDs, and what its records may name.
struct Vehicle<'a> {
    records: &'a VehicleRecords,
    people: &'a BTreeSet<UserId>,
    references: &'a BTreeSet<crate::reference::ReferenceDocumentId>,
    places: &'a BTreeSet<crate::location::SavedPlaceId>,
    meters: BTreeSet<crate::meter::MeterId>,
    requirements: BTreeSet<crate::requirement::RequirementId>,
    specs: BTreeSet<crate::spec::SpecId>,
    usages: BTreeSet<crate::usage::UsageId>,
    documents: BTreeSet<crate::document::AssetDocumentId>,
    plates: BTreeSet<crate::plate::LicensePlateId>,
    squawks: BTreeSet<crate::squawk::SquawkId>,
    events: BTreeSet<crate::event::EventId>,
    attachments: BTreeSet<crate::attachment::AttachmentId>,
}

impl<'a> Vehicle<'a> {
    fn new(
        records: &'a VehicleRecords,
        people: &'a BTreeSet<UserId>,
        references: &'a BTreeSet<crate::reference::ReferenceDocumentId>,
        places: &'a BTreeSet<crate::location::SavedPlaceId>,
    ) -> Self {
        Self {
            records,
            people,
            references,
            places,
            meters: ids(records.meters.iter().map(|(id, _)| *id)),
            requirements: ids(records.requirements.iter().map(|(id, _)| *id)),
            specs: ids(records.specs.iter().map(|(id, _)| *id)),
            usages: ids(records.usages.iter().map(|(id, _)| *id)),
            documents: ids(records.documents.iter().map(|(id, _)| *id)),
            plates: ids(records.plates.iter().map(|(id, _)| *id)),
            squawks: ids(records.squawks.iter().map(|(id, _)| *id)),
            events: ids(records.events.iter().map(|(id, _)| *id)),
            attachments: ids(records.attachments.iter().map(|(id, _)| *id)),
        }
    }

    fn check(&self) -> Result<(), ArchiveError> {
        self.check_own_records()?;
        self.check_schedule()?;
        self.check_paperwork()?;
        for (_, event) in &self.records.events {
            self.check_event(event)?;
        }
        for (_, squawk) in &self.records.squawks {
            need(self.people, squawk.opened_by, "squawk", "person")?;
            if let Some(event) = squawk.found_on {
                need(&self.events, event, "squawk", "event")?;
            }
        }
        for (_, attachment) in &self.records.attachments {
            self.check_attachment(attachment)?;
        }
        if let Some(photo) = self.records.asset.main_photo {
            need(&self.attachments, photo, "vehicle", "attachment")?;
        }
        Ok(())
    }

    /// Every record of the vehicle's says it's this vehicle's.
    fn check_own_records(&self) -> Result<(), ArchiveError> {
        let records = self.records;
        // Each kind of record with the vehicle it says it's on, labelled for the error.
        let owners = records
            .meters
            .iter()
            .map(|(_, record)| ("meter", record.asset))
            .chain(
                records
                    .custom_fields
                    .iter()
                    .map(|(_, record)| ("field", record.asset)),
            )
            .chain(
                records
                    .requirements
                    .iter()
                    .map(|(_, record)| ("requirement", record.asset)),
            )
            .chain(
                records
                    .bundles
                    .iter()
                    .map(|(_, record)| ("bundle", record.asset)),
            )
            .chain(
                records
                    .specs
                    .iter()
                    .map(|(_, record)| ("spec", record.asset)),
            )
            .chain(
                records
                    .usages
                    .iter()
                    .map(|(_, record)| ("usage", record.asset)),
            )
            .chain(
                records
                    .documents
                    .iter()
                    .map(|(_, record)| ("document", record.asset)),
            )
            .chain(
                records
                    .plates
                    .iter()
                    .map(|(_, record)| ("plate", record.asset)),
            )
            .chain(
                records
                    .squawks
                    .iter()
                    .map(|(_, record)| ("squawk", record.asset)),
            )
            .chain(
                records
                    .events
                    .iter()
                    .map(|(_, record)| ("event", record.asset)),
            );
        for (from, asset) in owners {
            if asset != records.id {
                return Err(dangling(from, "vehicle", &asset));
            }
        }
        Ok(())
    }

    /// Requirements and bundles name the vehicle's specs, usages, requirements, and the
    /// archive's reference documents.
    fn check_schedule(&self) -> Result<(), ArchiveError> {
        for (_, requirement) in &self.records.requirements {
            for spec in &requirement.specs {
                need(&self.specs, *spec, "requirement", "spec")?;
            }
            for usage in requirement.usages.iter().flatten() {
                need(&self.usages, *usage, "requirement", "usage")?;
            }
            if let Some(reference) = requirement.reference {
                need(self.references, reference, "requirement", "reference")?;
            }
        }
        for (_, bundle) in &self.records.bundles {
            for requirement in &bundle.requirements {
                need(&self.requirements, *requirement, "bundle", "requirement")?;
            }
        }
        Ok(())
    }

    /// Documents and plates name who added them, and each other.
    fn check_paperwork(&self) -> Result<(), ArchiveError> {
        for (_, document) in &self.records.documents {
            need(self.people, document.added_by, "document", "person")?;
            if let Some(older) = document.supersedes {
                need(&self.documents, older, "document", "document")?;
            }
            if let Some(plate) = document.plate {
                need(&self.plates, plate, "document", "plate")?;
            }
        }
        for (_, plate) in &self.records.plates {
            need(self.people, plate.added_by, "plate", "person")?;
        }
        Ok(())
    }

    fn check_event(&self, event: &Event) -> Result<(), ArchiveError> {
        need(self.people, event.logged_by, "event", "person")?;
        if let Some(Performer::User { user }) = &event.performed_by {
            need(self.people, *user, "event", "person")?;
        }
        if let Some(finalized) = event.finalized
            && let Finalizer::User(user) = finalized.by
        {
            need(self.people, user, "event", "person")?;
        }
        if let Some(corrected) = event.corrects {
            need(&self.events, corrected, "event", "event")?;
        }
        if let Some(place) = event.location.saved_place {
            need(self.places, place, "event", "saved place")?;
        }
        let end_readings = event.work.iter().flat_map(|work| &work.end_readings);
        for reading in event.readings.iter().chain(end_readings) {
            need(&self.meters, reading.meter, "event", "meter")?;
        }
        if let Some(work) = &event.work {
            for requirement in work.tasks.iter().filter_map(|task| task.requirement) {
                need(&self.requirements, requirement, "event", "requirement")?;
            }
            for disposition in &work.dispositions {
                need(&self.squawks, disposition.squawk, "event", "squawk")?;
            }
        }
        Ok(())
    }

    fn check_attachment(&self, attachment: &Attachment) -> Result<(), ArchiveError> {
        if attachment.asset != Some(self.records.id) {
            return Err(dangling("attachment", "vehicle", &self.records.id));
        }
        need(self.people, attachment.added_by, "attachment", "person")?;
        match attachment.owner {
            AttachmentOwner::Vehicle => Ok(()),
            AttachmentOwner::Event { event, .. } => {
                need(&self.events, event, "attachment", "event")
            }
            AttachmentOwner::Squawk { squawk } => {
                need(&self.squawks, squawk, "attachment", "squawk")
            }
            AttachmentOwner::Document { document } => {
                need(&self.documents, document, "attachment", "document")
            }
            // A reference document's files are shared, never one vehicle's.
            AttachmentOwner::Reference { reference } => {
                Err(dangling("attachment", "reference", &reference))
            }
        }
    }
}

/// A backup's household records name its people, vehicles, groups, roles, and templates.
fn check_household(
    household: &Household,
    data: &ArchiveData,
    people: &BTreeSet<UserId>,
) -> Result<(), ArchiveError> {
    let vehicles = ids(data.vehicles.iter().map(|vehicle| vehicle.id));
    let groups = ids(household.groups.iter().map(|(id, _)| *id));
    let types = ids(household.vehicle_types.iter().map(|(id, _)| *id));
    let templates = ids(household.templates.iter().map(|(id, _)| *id));
    let roles = ids(household.custom_roles.iter().map(|(id, _)| *id));

    for vehicle in &data.vehicles {
        need(&groups, vehicle.asset.group, "vehicle", "group")?;
        if let Some(vehicle_type) = vehicle.asset.vehicle_type {
            need(&types, vehicle_type, "vehicle", "vehicle type")?;
        }
    }
    for (_, vehicle_type) in &household.vehicle_types {
        if let Some(template) = vehicle_type.template {
            need(&templates, template, "vehicle type", "template")?;
        }
    }
    for (_, grant) in &household.grants {
        need(people, grant.user, "grant", "person")?;
        match grant.target {
            GrantTarget::AllAssets => {}
            GrantTarget::Asset(asset) => need(&vehicles, asset, "grant", "vehicle")?,
            GrantTarget::Group(group) => need(&groups, group, "grant", "group")?,
        }
        if let Some(custom) = grant.custom {
            need(&roles, custom.role, "grant", "role")?;
        }
    }
    for account in &household.accounts {
        need(people, account.user, "account", "person")?;
    }
    for (_, place) in &household.places {
        need(people, place.owner, "saved place", "person")?;
    }
    Ok(())
}

fn ids<T>(iter: impl Iterator<Item = Id<T>>) -> BTreeSet<Id<T>> {
    iter.collect()
}

/// `id` is in `held`, or the archive is refused naming the first reference that isn't.
fn need<T>(
    held: &BTreeSet<Id<T>>,
    id: Id<T>,
    from: &'static str,
    to: &'static str,
) -> Result<(), ArchiveError> {
    if held.contains(&id) {
        Ok(())
    } else {
        Err(dangling(from, to, &id))
    }
}

fn dangling(from: &'static str, to: &'static str, id: &dyn fmt::Display) -> ArchiveError {
    ArchiveError::DanglingReference {
        from,
        to,
        id: format!("{id}"),
    }
}
