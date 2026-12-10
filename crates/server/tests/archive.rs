//! Exporting a vehicle (phaseplan-6.md 6c, decision #093): who may, what the `.zip` holds, what
//! each option leaves out, and the files a desktop doesn't have listed as left out.

mod common;

// In a `#[cfg(test)]` module so clippy treats the helpers as test code too (unwrap allowed).
#[cfg(test)]
mod archive {
    use std::io::Read;

    use crate::common::{NOW, setup};
    use domain::access::{ActiveMode, AssetAction, GrantTarget, Permissions, available_modes};
    use domain::api::{
        AssetsOutcome, AttachmentInput, EventsOutcome, UploadOutcome, UploadPurpose,
    };
    use domain::api::{RolesOutcome, UserAdminOutcome};
    use domain::archive::{
        ArchiveData, ArchiveKind, DATA_FILE, ExportOptions, MANIFEST_FILE, Manifest, read_data,
        read_manifest,
    };
    use domain::asset::AssetId;
    use domain::asset_form::AssetForm;
    use domain::attachment::{AttachmentOwner, Content, FileName, PhotoMetadata, PhotoSize};
    use domain::custom_role::CustomRole;
    use domain::dates::EventDates;
    use domain::event::{EventInput, EventLocation, EventSource, FuelDetails, Reading};
    use domain::label::Label;
    use domain::location::{Coordinates, LocationSource, Place, TimeZone};
    use domain::meter::{EventKind, MeterId};
    use domain::notes::Notes;
    use domain::preferences::CurrencyCode;
    use domain::test_support::{ManualClock, test_id};
    use image::{ImageBuffer, Rgb};
    use server::archive::{ExportOutcome, ExportedArchive, export_vehicle};
    use server::assets::{AssetsContext, add as add_vehicle, view as vehicle_page};
    use server::attachments::{UploadContext, upload};
    use server::custom_roles::add as add_role;
    use server::groups::ensure_default_group;
    use server::health::Health;
    use server::sessions::SignedIn;
    use server::user_admin::{AdminContext, set_custom_role};
    use storage::Database;
    use storage::files::{FileStore, Files};

    fn context<'a>(
        database: &'a Database,
        user: &'a SignedIn,
        clock: &'a ManualClock,
    ) -> AssetsContext<'a> {
        AssetsContext {
            database,
            database_id: test_id(900),
            user,
            health: Health::Healthy,
            clock,
            origin: server::origin::Origin::Online,
        }
    }

    fn in_mode(user: &SignedIn, mode: ActiveMode) -> SignedIn {
        SignedIn {
            mode,
            ..user.clone()
        }
    }

    fn utc() -> TimeZone {
        TimeZone::parse("UTC").unwrap()
    }

    /// A small JPEG.
    fn jpeg() -> Vec<u8> {
        let image = ImageBuffer::from_fn(320, 240, |_, _| Rgb([10_u8, 120, 200]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        bytes.into_inner()
    }

    /// A fuel-up at a point near Springfield, by whoever's context saves it.
    fn fuel_up(asset: AssetId, odometer: MeterId) -> EventInput {
        EventInput {
            asset,
            kind: EventKind::Fuel,
            dates: EventDates {
                start: NOW,
                end: None,
                zone: utc(),
            },
            location: EventLocation {
                place: Some(Place::parse("Springfield", "Illinois", "US").unwrap()),
                coordinates: Some(Coordinates::parse("39.7817", "-89.6501").unwrap()),
                accuracy_m: Some(10),
                fix_time: Some(NOW),
                source: LocationSource::Gps,
                place_name: None,
                saved_place: None,
                geocoder_version: None,
                missing_reason: None,
            },
            readings: vec![Reading {
                meter: odometer,
                value: 16_090_000,
                reset: false,
            }],
            skipped: vec![],
            fields: vec![],
            notes: Notes::default(),
            source: EventSource::Typed,
            performed_by: None,
            fuel: Some(FuelDetails {
                volume_ml: 40_000,
                cost_minor: Some(5_000),
                currency: CurrencyCode::USD,
                filled_full: true,
                missed_previous: false,
                highway_pct: 50,
                towing_pct: 0,
                hauling_pct: 0,
                towed: vec![],
                reported_economy: None,
            }),
            work: None,
            lifecycle: None,
            reading_override: None,
        }
    }

    /// Jordan's "Test truck", with Sam's fuel-up at a point and a photo of the truck. Gives the
    /// truck.
    async fn truck(
        database: &Database,
        store: &FileStore,
        jordan: &SignedIn,
        sam: &SignedIn,
        clock: &ManualClock,
    ) -> AssetId {
        let admin = in_mode(jordan, ActiveMode::Admin);
        ensure_default_group(database, test_id(901), Health::Healthy, clock)
            .await
            .unwrap();
        let group = database.groups().await.unwrap()[0].0;
        let form = AssetForm {
            name: "Test truck".into(),
            ..AssetForm::new("truck", group)
        };
        let AssetsOutcome::Added { id: truck, .. } =
            add_vehicle(&context(database, &admin, clock), &form).await
        else {
            panic!("the truck wasn't added");
        };
        let AssetsOutcome::Asset { view } =
            vehicle_page(&context(database, &admin, clock), truck).await
        else {
            panic!("no page");
        };
        let odometer = view.meters.first().unwrap().0;
        let saved =
            server::events::add(&context(database, sam, clock), fuel_up(truck, odometer)).await;
        assert!(matches!(saved, EventsOutcome::Saved { .. }), "{saved:?}");

        let files = Files::Folder(store.clone());
        let upload_context = UploadContext {
            database,
            files: &files,
            user: &admin,
            health: Health::Healthy,
            now: NOW,
        };
        let UploadOutcome::Uploaded { uploaded } = upload(
            &upload_context,
            UploadPurpose::Photo {
                size: PhotoSize::Small,
            },
            jpeg(),
        )
        .await
        else {
            panic!("the photo wasn't uploaded");
        };
        let added = server::attachments::add(
            &context(database, &admin, clock),
            &files,
            AttachmentInput {
                asset: truck,
                owner: AttachmentOwner::Vehicle,
                name: FileName::from_upload("truck.jpg").unwrap(),
                file: uploaded.file,
                thumbnail: uploaded.thumbnail,
                content: Content::Photo {
                    size: PhotoSize::Small,
                    width: 1,
                    height: 1,
                    metadata: PhotoMetadata::default(),
                    original: None,
                },
            },
        )
        .await;
        assert!(
            matches!(added, domain::api::AttachmentsOutcome::Saved { .. }),
            "{added:?}"
        );
        truck
    }

    async fn export(
        database: &Database,
        files: &Files,
        user: &SignedIn,
        asset: AssetId,
        options: ExportOptions,
    ) -> ExportOutcome {
        let clock = ManualClock::new(NOW);
        export_vehicle(
            &context(database, user, &clock),
            files,
            asset,
            options,
            &utc(),
            "0.6.0",
        )
        .await
    }

    /// The `.zip`'s entries, by name.
    fn entries(archive: &ExportedArchive) -> Vec<(String, Vec<u8>)> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&archive.bytes)).unwrap();
        (0..zip.len())
            .map(|index| {
                let mut entry = zip.by_index(index).unwrap();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                (entry.name().unwrap().into_owned(), bytes)
            })
            .collect()
    }

    /// The archive's manifest and records, read as an import reads them.
    fn read(archive: &ExportedArchive) -> (Manifest, ArchiveData) {
        let entries = entries(archive);
        let entry = |name: &str| {
            entries
                .iter()
                .find(|(entry, _)| entry == name)
                .unwrap()
                .1
                .clone()
        };
        let manifest = read_manifest(&entry(MANIFEST_FILE)).unwrap();
        let data = read_data(&manifest, &entry(DATA_FILE)).unwrap();
        (manifest, data)
    }

    fn exported(outcome: ExportOutcome) -> ExportedArchive {
        let ExportOutcome::Exported(archive) = outcome else {
            panic!("expected an archive, got {outcome:?}");
        };
        archive
    }

    #[tokio::test]
    async fn maintainers_and_admins_may_export_a_vehicle() {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let files = Files::Folder(store.clone());
        let clock = ManualClock::new(NOW);
        let truck = truck(&database, &store, &jordan, &sam, &clock).await;
        let options = ExportOptions::VEHICLE;

        // Sam is a Driver; Jordan, an Admin, has to be in Maintainer mode or above.
        assert_eq!(
            export(&database, &files, &sam, truck, options).await,
            ExportOutcome::NotAllowed
        );
        assert_eq!(
            export(&database, &files, &jordan, truck, options).await,
            ExportOutcome::NotAllowed
        );
        let maintainer = in_mode(&jordan, ActiveMode::Maintainer);
        let archive = exported(export(&database, &files, &maintainer, truck, options).await);
        assert_eq!(archive.name, "Test truck 2023-11-14.zip");
        assert_eq!(
            export(&database, &files, &maintainer, test_id(77), options).await,
            ExportOutcome::NotFound
        );
    }

    #[tokio::test]
    async fn a_custom_role_that_ticks_it_may_export_a_vehicle() {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let files = Files::Folder(store.clone());
        let clock = ManualClock::new(NOW);
        let truck = truck(&database, &store, &jordan, &sam, &clock).await;
        let admin = in_mode(&jordan, ActiveMode::Admin);
        let office = AdminContext {
            database: &database,
            admin: &admin,
            health: Health::Healthy,
            clock: &clock,
        };
        let chauffeur = CustomRole {
            name: Label::parse("Chauffeur").unwrap(),
            permissions: Permissions::of(&[AssetAction::LogFuel, AssetAction::ExportVehicle]),
        };
        let RolesOutcome::Saved { id } = add_role(&office, chauffeur).await else {
            panic!("the role wasn't added");
        };
        assert_eq!(
            set_custom_role(&office, sam.user, GrantTarget::AllAssets, id).await,
            UserAdminOutcome::Done
        );
        let sam_now = SignedIn {
            grants: database
                .grants_for(sam.user)
                .await
                .unwrap()
                .into_iter()
                .map(|(_, grant)| grant)
                .collect(),
            ..sam.clone()
        };
        // A Maintainer-level permission: the role offers Maintainer mode, where it's used.
        assert_eq!(
            available_modes(&sam_now.grants),
            [ActiveMode::Driver, ActiveMode::Maintainer]
        );
        assert_eq!(
            export(&database, &files, &sam_now, truck, ExportOptions::VEHICLE).await,
            ExportOutcome::NotAllowed,
            "not in Driver mode"
        );
        let sam_now = in_mode(&sam_now, ActiveMode::Maintainer);
        let archive =
            exported(export(&database, &files, &sam_now, truck, ExportOptions::VEHICLE).await);
        assert_eq!(archive.name, "Test truck 2023-11-14.zip");
    }

    #[tokio::test]
    async fn the_file_holds_the_vehicle_its_records_files_and_people() {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let files = Files::Folder(store.clone());
        let clock = ManualClock::new(NOW);
        let truck = truck(&database, &store, &jordan, &sam, &clock).await;
        let admin = in_mode(&jordan, ActiveMode::Admin);

        let archive =
            exported(export(&database, &files, &admin, truck, ExportOptions::VEHICLE).await);
        let (manifest, data) = read(&archive);
        assert_eq!(manifest.kind, ArchiveKind::Vehicle);
        assert_eq!(manifest.from, test_id(900));
        assert_eq!(manifest.app, "0.6.0");
        assert!(manifest.left_out.is_empty());
        assert_eq!(archive.left_out, 0);

        let vehicle = &data.vehicles[0];
        assert_eq!(vehicle.id, truck);
        assert_eq!(vehicle.asset.name.as_str(), "Test truck");
        assert_eq!(vehicle.events.len(), 1);
        assert_eq!(vehicle.attachments.len(), 1);
        // Jordan added the photo; Sam logged the fuel-up.
        let mut usernames: Vec<_> = data
            .people
            .iter()
            .map(|person| person.username.as_str().to_owned())
            .collect();
        usernames.sort();
        assert_eq!(usernames, ["jordan", "sam"]);

        // Without exact locations: the town stays, the point goes.
        let location = &vehicle.events[0].1.location;
        assert_eq!(location.coordinates, None);
        assert_eq!(
            location.place.as_ref().unwrap().city.as_str(),
            "Springfield"
        );

        // The photo and its thumbnail, each under its own hash, as stored.
        let names: Vec<String> = entries(&archive)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let photo = &vehicle.attachments[0].1;
        for hash in [&photo.file.hash, &photo.thumbnail.as_ref().unwrap().hash] {
            let name = format!("files/{}.jpg", hash.as_str());
            assert!(names.contains(&name), "{name} in {names:?}");
            assert_eq!(store.get(hash).unwrap(), entry_bytes(&archive, &name));
        }
    }

    fn entry_bytes(archive: &ExportedArchive, name: &str) -> Vec<u8> {
        entries(archive)
            .into_iter()
            .find(|(entry, _)| entry == name)
            .unwrap()
            .1
    }

    #[tokio::test]
    async fn each_option_leaves_out_what_it_says() {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let files = Files::Folder(store.clone());
        let clock = ManualClock::new(NOW);
        let truck = truck(&database, &store, &jordan, &sam, &clock).await;
        let admin = in_mode(&jordan, ActiveMode::Admin);

        let everything = ExportOptions::BACKUP;
        let (_, data) = read(&exported(
            export(&database, &files, &admin, truck, everything).await,
        ));
        assert!(data.vehicles[0].events[0].1.location.coordinates.is_some());

        let no_files = ExportOptions {
            files: false,
            ..ExportOptions::VEHICLE
        };
        let archive = exported(export(&database, &files, &admin, truck, no_files).await);
        let (manifest, data) = read(&archive);
        assert_eq!(manifest.options, no_files);
        assert!(data.vehicles[0].attachments.is_empty());
        assert!(
            entries(&archive)
                .iter()
                .all(|(name, _)| !name.starts_with("files/")),
            "no files"
        );
    }

    #[tokio::test]
    async fn files_not_here_are_listed_as_left_out() {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let truck = truck(&database, &store, &jordan, &sam, &clock).await;
        let admin = in_mode(&jordan, ActiveMode::Admin);

        // As a desktop that never downloaded the photo: a store without it.
        let elsewhere = tempfile::tempdir().unwrap();
        let empty = Files::Folder(FileStore::open(elsewhere.path()).unwrap());
        let archive =
            exported(export(&database, &empty, &admin, truck, ExportOptions::VEHICLE).await);
        let (manifest, data) = read(&archive);
        // Every file the records name (a small photo is its own thumbnail).
        let named = domain::archive::files(&data);
        assert!(!named.is_empty());
        assert_eq!(archive.left_out, named.len());
        assert_eq!(manifest.left_out, named.into_iter().collect::<Vec<_>>());
        assert!(
            entries(&archive)
                .iter()
                .all(|(name, _)| !name.starts_with("files/")),
            "no files"
        );
        // The records are all there; only the files are missing.
        assert_eq!(data.vehicles[0].attachments.len(), 1);
    }
}
