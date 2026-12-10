//! The archive format, test-first: round trips, refusing what can't be read, upcasting, what
//! the options leave out, references, and the sample file that freezes version 1.

use super::*;
use crate::asset::{AssetKind, AssetName, LifecycleStatus};
use crate::attachment::{
    AttachmentOwner, Content, FileName, Original, PhotoMetadata, PhotoSize, StoredFile,
};
use crate::custom_field::FieldKey;
use crate::dates::EventDates;
use crate::event::{EventLocation, EventSource, EventStatus, FuelDetails, Reading};
use crate::label::Label;
use crate::location::{Coordinates, LocationSource, Place, TimeZone};
use crate::meter::{EventKind, MeterDimension, MeterDirection, MeterUnit};
use crate::notes::Notes;
use crate::preferences::CurrencyCode;
use crate::squawk::{Severity, SquawkText};
use crate::test_support::test_id;
use std::collections::BTreeSet;

const TRUCK: u32 = 1;
const GROUP: u32 = 2;
const ODOMETER: u32 = 10;
const FUEL_UP: u32 = 20;
const SQUAWK: u32 = 30;
const PHOTO: u32 = 40;
const JORDAN: u32 = 100;
const SAM: u32 = 101;
const PLACE: u32 = 200;

/// Midday, 14 March 2026, UTC.
const WHEN: i64 = 1_773_489_600_000;

fn at() -> UnixMillis {
    UnixMillis::from_millis(WHEN)
}

fn person(id: u32, username: &str, name: &str) -> Person {
    Person {
        id: test_id(id),
        username: Username::parse(username).unwrap(),
        display_name: name.into(),
    }
}

fn truck() -> Asset {
    Asset {
        vehicle_type: None,
        kind: AssetKind::parse("truck").unwrap(),
        name: AssetName::parse("Test truck").unwrap(),
        make: Some("Ford".into()),
        model: Some("F-150".into()),
        year: Some(2019),
        colour: None,
        description: Notes::default(),
        group: test_id(GROUP),
        parent: None,
        status: LifecycleStatus::InService,
        identifiers: vec![],
        main_photo: Some(test_id(PHOTO)),
        in_service: None,
    }
}

fn odometer() -> Meter {
    Meter {
        asset: test_id(TRUCK),
        name: Label::parse("Odometer").unwrap(),
        dimension: MeterDimension::Distance,
        unit: MeterUnit::Miles,
        precision: 0,
        description: None,
        required_for: vec![EventKind::Fuel],
        direction: MeterDirection::Up,
        reset_to: None,
        key: FieldKey::parse("odometer").unwrap(),
        formula: None,
    }
}

/// A fuel-up by Jordan at a saved place, with its coordinates.
fn fuel_up() -> Event {
    Event {
        asset: test_id(TRUCK),
        kind: EventKind::Fuel,
        dates: EventDates::new(at(), None, TimeZone::parse("America/Chicago").unwrap()).unwrap(),
        location: EventLocation {
            place: Some(Place::parse("Springfield", "IL", "US").unwrap()),
            coordinates: Some(Coordinates::parse("39.7817", "-89.6501").unwrap()),
            accuracy_m: Some(12),
            fix_time: Some(at()),
            source: LocationSource::Gps,
            place_name: Some(Label::parse("Corner station").unwrap()),
            saved_place: Some(test_id(PLACE)),
            geocoder_version: None,
            missing_reason: None,
        },
        readings: vec![Reading {
            meter: test_id(ODOMETER),
            value: 77_588_000,
            reset: false,
        }],
        skipped: vec![],
        fields: vec![],
        notes: Notes::default(),
        source: EventSource::Typed,
        logged_by: test_id(JORDAN),
        performed_by: None,
        fuel: Some(FuelDetails {
            volume_ml: 60_000,
            cost_minor: Some(5_400),
            currency: CurrencyCode::USD,
            filled_full: true,
            missed_previous: false,
            highway_pct: 0,
            towing_pct: 0,
            hauling_pct: 0,
            towed: vec![],
            reported_economy: None,
        }),
        work: None,
        lifecycle: None,
        reading_override: None,
        status: EventStatus::Finalized,
        last_edited_at: at(),
        received_at: at(),
        finalized: None,
        corrects: None,
        correction_reason: None,
    }
}

fn squawk() -> Squawk {
    Squawk {
        asset: test_id(TRUCK),
        description: SquawkText::parse("Wipers streak").unwrap(),
        notes: Notes::default(),
        severity: Severity::Low,
        opened_at: at(),
        opened_by: test_id(SAM),
        found_on: Some(test_id(FUEL_UP)),
        received_at: at(),
    }
}

fn stored(byte: u8, bytes: u64) -> StoredFile {
    StoredFile {
        hash: FileHash::from_bytes([byte; 32]),
        bytes,
    }
}

/// The truck's main photo, with its location, its EXIF, and its original.
fn photo() -> Attachment {
    Attachment {
        asset: Some(test_id(TRUCK)),
        owner: AttachmentOwner::Vehicle,
        file: stored(1, 600_000),
        thumbnail: Some(stored(2, 30_000)),
        name: FileName::from_upload("IMG_0412.HEIC").unwrap(),
        content: Content::Photo {
            size: PhotoSize::Medium,
            width: 2560,
            height: 1920,
            metadata: PhotoMetadata {
                taken_at: Some(at()),
                coordinates: Some(Coordinates::parse("39.7817", "-89.6501").unwrap()),
                camera: Some("Example phone".into()),
                raw: Some(stored(3, 4_000)),
            },
            original: Some(Original {
                file: stored(4, 2_000_000),
                file_type: crate::attachment::FileType::Heic,
            }),
        },
        added_at: at(),
        added_by: test_id(JORDAN),
        received_at: at(),
    }
}

/// A vehicle file's records: the truck, its odometer, a fuel-up, a squawk found on it, and a
/// photo; Jordan and Sam.
fn sample() -> ArchiveData {
    ArchiveData {
        people: vec![
            person(JORDAN, "jordan", "Jordan"),
            person(SAM, "sam", "Sam"),
        ],
        vehicles: vec![VehicleRecords {
            id: test_id(TRUCK),
            asset: truck(),
            meters: vec![(test_id(ODOMETER), odometer())],
            custom_fields: vec![],
            requirements: vec![],
            bundles: vec![],
            specs: vec![],
            usages: vec![],
            documents: vec![],
            plates: vec![],
            squawks: vec![(test_id(SQUAWK), squawk())],
            events: vec![(test_id(FUEL_UP), fuel_up())],
            attachments: vec![(test_id(PHOTO), photo())],
        }],
        references: vec![],
        shared_attachments: vec![],
        household: None,
    }
}

fn new_archive(kind: ArchiveKind, options: ExportOptions) -> NewArchive {
    NewArchive {
        kind,
        id: test_id(900),
        made: at(),
        app: "0.6.0".into(),
        from: test_id(901),
        options,
        left_out: vec![],
    }
}

/// `data` as a vehicle file, encoded then read back.
fn round_trip(kind: ArchiveKind, data: &ArchiveData) -> Result<ArchiveData, ArchiveError> {
    let encoded = encode(new_archive(kind, ExportOptions::BACKUP), data)?;
    let manifest = read_manifest(&encoded.manifest_json)?;
    read_data(&manifest, &encoded.data_json)
}

fn vehicle_file() -> ArchiveData {
    let mut data = sample();
    prepare(ArchiveKind::Vehicle, ExportOptions::BACKUP, &mut data);
    data
}

#[test]
fn a_vehicle_file_reads_back_the_same() {
    let data = vehicle_file();
    assert_eq!(round_trip(ArchiveKind::Vehicle, &data), Ok(data));
}

#[test]
fn the_manifest_names_the_format_and_the_data_hash() {
    let data = vehicle_file();
    let encoded = encode(
        new_archive(ArchiveKind::Vehicle, ExportOptions::VEHICLE),
        &data,
    )
    .unwrap();
    let manifest = read_manifest(&encoded.manifest_json).unwrap();
    assert_eq!(manifest.format, FORMAT_NAME);
    assert_eq!(manifest.version, FORMAT_VERSION);
    assert_eq!(manifest.options, ExportOptions::VEHICLE);
    assert_eq!(manifest.data_hash, FileHash::of(&encoded.data_json));
    assert_eq!(manifest, encoded.manifest);
}

#[test]
fn a_newer_version_is_refused_before_its_other_fields_are_read() {
    let newer = br#"{"format": "vehicle-manager-archive", "version": 2, "something": "new"}"#;
    assert_eq!(
        read_manifest(newer),
        Err(ArchiveError::NewerVersion { version: 2 })
    );
}

#[test]
fn another_format_or_garbage_is_not_an_archive() {
    for bytes in [
        br#"{"format": "something-else", "version": 1}"#.as_slice(),
        br#"{"format": "vehicle-manager-archive", "version": 0}"#,
        b"PK\x03\x04 not json",
        b"",
    ] {
        assert_eq!(read_manifest(bytes), Err(ArchiveError::NotAnArchive));
    }
}

#[test]
fn changed_data_is_damaged() {
    let encoded = encode(
        new_archive(ArchiveKind::Vehicle, ExportOptions::VEHICLE),
        &vehicle_file(),
    )
    .unwrap();
    let mut changed = encoded.data_json.clone();
    changed.pop();
    assert_eq!(
        read_data(&encoded.manifest, &changed),
        Err(ArchiveError::Damaged)
    );
}

#[test]
fn there_is_one_upcaster_per_version_after_the_first() {
    assert_eq!(
        UPCASTERS.len() + 1,
        usize::try_from(FORMAT_VERSION).unwrap()
    );
}

/// Test steps: version 1 named the vehicles `assets`; version 2 added `notes`.
fn rename_assets(mut value: Value) -> Result<Value, ArchiveError> {
    let object = value.as_object_mut().ok_or(ArchiveError::WrongShape)?;
    let assets = object.remove("assets").ok_or(ArchiveError::WrongShape)?;
    object.insert("vehicles".into(), assets);
    Ok(value)
}

fn add_notes(mut value: Value) -> Result<Value, ArchiveError> {
    let object = value.as_object_mut().ok_or(ArchiveError::WrongShape)?;
    object.insert("notes".into(), Value::String(String::new()));
    Ok(value)
}

#[test]
fn an_older_version_is_upcast_one_step_at_a_time() {
    let steps: &[Upcaster] = &[rename_assets, add_notes];
    let version_1 = serde_json::json!({ "assets": [1] });
    assert_eq!(
        upcast(steps, 1, version_1),
        Ok(serde_json::json!({ "vehicles": [1], "notes": "" }))
    );
    // Version 2 needs only the second step, and the newest none.
    let version_2 = serde_json::json!({ "vehicles": [1] });
    assert_eq!(
        upcast(steps, 2, version_2),
        Ok(serde_json::json!({ "vehicles": [1], "notes": "" }))
    );
    let newest = serde_json::json!({ "vehicles": [1], "notes": "" });
    assert_eq!(upcast(steps, 3, newest.clone()), Ok(newest));
    assert_eq!(
        upcast(steps, 4, Value::Null),
        Err(ArchiveError::NewerVersion { version: 4 })
    );
}

#[test]
fn without_exact_locations_towns_and_place_names_stay() {
    let mut data = sample();
    prepare(ArchiveKind::Vehicle, ExportOptions::VEHICLE, &mut data);
    let (_, event) = &data.vehicles[0].events[0];
    assert_eq!(event.location.coordinates, None);
    assert_eq!(event.location.accuracy_m, None);
    assert_eq!(event.location.fix_time, None);
    assert_eq!(event.location.saved_place, None);
    assert_eq!(event.location.place, fuel_up().location.place);
    assert_eq!(event.location.place_name, fuel_up().location.place_name);

    let (_, attachment) = &data.vehicles[0].attachments[0];
    let Content::Photo {
        metadata, original, ..
    } = &attachment.content
    else {
        panic!("a photo");
    };
    assert_eq!(metadata.coordinates, None);
    assert_eq!(metadata.raw, None, "EXIF holds the location too");
    assert_eq!(metadata.camera.as_deref(), Some("Example phone"));
    assert_eq!(*original, None, "originals are off too");
    // Only the photo and its thumbnail are left to pack.
    assert_eq!(
        files(&data),
        BTreeSet::from([stored(1, 0).hash, stored(2, 0).hash])
    );
}

#[test]
fn with_everything_the_files_are_all_named() {
    let data = vehicle_file();
    assert_eq!(
        files(&data),
        (1..=4).map(|byte| stored(byte, 0).hash).collect()
    );
    // A vehicle file never names a saved place, even with exact locations.
    assert_eq!(data.vehicles[0].events[0].1.location.saved_place, None);
    assert!(data.vehicles[0].events[0].1.location.coordinates.is_some());
}

#[test]
fn without_files_there_are_no_attachments_or_main_photo() {
    let mut data = sample();
    let options = ExportOptions {
        files: false,
        ..ExportOptions::VEHICLE
    };
    prepare(ArchiveKind::Vehicle, options, &mut data);
    assert!(data.vehicles[0].attachments.is_empty());
    assert_eq!(data.vehicles[0].asset.main_photo, None);
    assert!(files(&data).is_empty());
    assert_eq!(round_trip(ArchiveKind::Vehicle, &data), Ok(data));
}

#[test]
fn a_record_naming_something_missing_is_refused() {
    let mut data = vehicle_file();
    data.vehicles[0].meters.clear();
    assert_eq!(
        round_trip(ArchiveKind::Vehicle, &data),
        Err(ArchiveError::DanglingReference {
            from: "event",
            to: "meter",
            id: test_id::<Meter>(ODOMETER).to_string(),
        })
    );

    let mut data = vehicle_file();
    data.people.retain(|person| person.id != test_id(SAM));
    assert!(matches!(
        round_trip(ArchiveKind::Vehicle, &data),
        Err(ArchiveError::DanglingReference {
            from: "squawk",
            to: "person",
            ..
        })
    ));

    let mut data = vehicle_file();
    data.vehicles[0].squawks[0].1.asset = test_id(999);
    assert!(matches!(
        round_trip(ArchiveKind::Vehicle, &data),
        Err(ArchiveError::DanglingReference {
            from: "squawk",
            to: "vehicle",
            ..
        })
    ));

    // A saved place a vehicle file doesn't hold.
    let mut data = vehicle_file();
    data.vehicles[0].events[0].1.location.saved_place = Some(test_id(PLACE));
    assert!(matches!(
        round_trip(ArchiveKind::Vehicle, &data),
        Err(ArchiveError::DanglingReference {
            from: "event",
            to: "saved place",
            ..
        })
    ));
}

#[test]
fn a_vehicle_file_holds_one_vehicle_and_a_backup_its_household() {
    let mut two = vehicle_file();
    two.vehicles.push(two.vehicles[0].clone());
    assert_eq!(
        round_trip(ArchiveKind::Vehicle, &two),
        Err(ArchiveError::WrongShape)
    );
    assert_eq!(
        round_trip(ArchiveKind::Backup, &vehicle_file()),
        Err(ArchiveError::WrongShape)
    );
}

#[test]
fn a_backup_needs_its_groups() {
    let mut backup = sample();
    backup.household = Some(Household::default());
    // Its saved place would be refused first (the household holds none).
    backup.vehicles[0].events[0].1.location.saved_place = None;
    assert!(matches!(
        round_trip(ArchiveKind::Backup, &backup),
        Err(ArchiveError::DanglingReference {
            from: "vehicle",
            to: "group",
            ..
        })
    ));
}

/// Version 1's sample file: `crates/domain/fixtures/archive-v1.json`.
const SAMPLE_V1: &str = include_str!("../../fixtures/archive-v1.json");

/// The sample's records, as written now.
fn sample_json() -> String {
    let mut json = String::from_utf8(serde_json::to_vec_pretty(&vehicle_file()).unwrap()).unwrap();
    json.push('\n');
    json
}

/// **Freezes the format.** If this fails, `ArchiveData`'s JSON changed: files already made
/// would no longer read. Raise [`FORMAT_VERSION`], add an upcaster from the old form, and
/// keep this file as the old version's sample (`archive-v1.json` stays, read through the
/// upcaster); then write the new version's with `write_sample_archive`.
#[test]
fn the_format_matches_its_version_1_sample() {
    assert_eq!(sample_json(), SAMPLE_V1);
}

#[test]
fn the_version_1_sample_still_reads() {
    let manifest = Manifest {
        data_hash: FileHash::of(SAMPLE_V1.as_bytes()),
        ..encode(
            new_archive(ArchiveKind::Vehicle, ExportOptions::BACKUP),
            &vehicle_file(),
        )
        .unwrap()
        .manifest
    };
    assert_eq!(
        read_data(&manifest, SAMPLE_V1.as_bytes()),
        Ok(vehicle_file())
    );
}

/// Writes the sample file; run only when making a new version's
/// (`cargo test -p domain write_sample_archive -- --ignored`).
#[test]
#[ignore = "writes the sample file"]
fn write_sample_archive() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/archive-v1.json");
    std::fs::write(path, sample_json()).unwrap();
}

#[test]
fn the_people_named_are_everyone_the_records_name() {
    // Jordan logged the fuel-up and added the photo; Sam opened the squawk.
    assert_eq!(
        people_named(&sample()),
        BTreeSet::from([test_id(JORDAN), test_id(SAM)])
    );
}

#[test]
fn a_file_name_is_the_vehicle_and_the_date() {
    assert_eq!(
        file_name("Test truck", "2026-12-10"),
        "Test truck 2026-12-10.zip"
    );
    assert_eq!(
        file_name("AC/DC: \"tour\" van?", "2026-12-10"),
        "AC-DC- -tour- van- 2026-12-10.zip"
    );
    assert_eq!(file_name("  ", "2026-12-10"), "Vehicle 2026-12-10.zip");
    assert_eq!(
        file_name(&"x".repeat(100), "2026-12-10"),
        format!("{} 2026-12-10.zip", "x".repeat(60))
    );
}
