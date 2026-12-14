//! What an archive leaves out ([`prepare`]) and which files it holds ([`files`]).

use std::collections::BTreeSet;

use crate::attachment::{Attachment, AttachmentId, Content, FileHash};

use super::{ArchiveData, ArchiveKind, ExportOptions};

/// Makes `data` what an archive of `kind` made with `options` holds:
/// - **without files:** no attachments, and no main photo;
/// - **without originals:** photos keep only the size kept in the app;
/// - **without exact locations:** events lose their coordinates, accuracy, and fix time, photos
///   their coordinates and their full metadata (EXIF holds the location too), and saved
///   places go (with events' links to them); towns and place names stay;
/// - **a vehicle file** never names a saved place (they're each person's own, and not in it),
///   so an event keeps its place's name but not the link.
pub fn prepare(kind: ArchiveKind, options: ExportOptions, data: &mut ArchiveData) {
    if !options.files {
        leave_out_files(data);
    }
    if !options.originals {
        for (_, attachment) in all_attachments_mut(data) {
            if let Content::Photo { original, .. } = &mut attachment.content {
                *original = None;
            }
        }
    }
    if !options.coordinates {
        leave_out_coordinates(data);
    }
    if kind == ArchiveKind::Vehicle {
        let events = data
            .vehicles
            .iter_mut()
            .flat_map(|vehicle| &mut vehicle.events);
        for (_, event) in events {
            event.location.saved_place = None;
        }
    }
}

/// Every file the archive's attachments name: each photo or PDF, its thumbnail, a photo's
/// metadata file, and its original. The `.zip` holds these (less any the manifest lists as
/// left out).
#[must_use]
pub fn files(data: &ArchiveData) -> BTreeSet<FileHash> {
    let attachments = data
        .vehicles
        .iter()
        .flat_map(|vehicle| &vehicle.attachments)
        .chain(&data.shared_attachments);
    attachments
        .flat_map(|(_, attachment)| files_of(attachment))
        .collect()
}

/// The files one attachment names.
fn files_of(attachment: &Attachment) -> Vec<FileHash> {
    let mut names = vec![attachment.file.hash.clone()];
    names.extend(attachment.thumbnail.iter().map(|file| file.hash.clone()));
    if let Content::Photo {
        metadata, original, ..
    } = &attachment.content
    {
        names.extend(metadata.raw.iter().map(|file| file.hash.clone()));
        names.extend(original.iter().map(|original| original.file.hash.clone()));
    }
    names
}

fn leave_out_files(data: &mut ArchiveData) {
    for vehicle in &mut data.vehicles {
        vehicle.attachments.clear();
        vehicle.asset.main_photo = None;
    }
    data.shared_attachments.clear();
}

fn leave_out_coordinates(data: &mut ArchiveData) {
    let events = data
        .vehicles
        .iter_mut()
        .flat_map(|vehicle| &mut vehicle.events);
    for (_, event) in events {
        event.location.coordinates = None;
        event.location.accuracy_m = None;
        event.location.fix_time = None;
        event.location.saved_place = None;
    }
    for (_, attachment) in all_attachments_mut(data) {
        if let Content::Photo { metadata, .. } = &mut attachment.content {
            metadata.coordinates = None;
            metadata.raw = None;
        }
    }
    if let Some(household) = &mut data.household {
        household.places.clear();
    }
}

/// Every attachment, the vehicles' and the shared ones.
fn all_attachments_mut(
    data: &mut ArchiveData,
) -> impl Iterator<Item = &mut (AttachmentId, Attachment)> {
    data.vehicles
        .iter_mut()
        .flat_map(|vehicle| &mut vehicle.attachments)
        .chain(&mut data.shared_attachments)
}
