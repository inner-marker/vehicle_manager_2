//! Exporting a vehicle (phaseplan-6.md 6c, decision #093): who may, what the `.zip` holds, what
//! each option leaves out, and the files a desktop doesn't have listed as left out. Importing one
//! (6d): onto another server, as a copy, people linked and made, and every unsafe or damaged file
//! refused with nothing written.

mod common;

// In a `#[cfg(test)]` module so clippy treats the helpers as test code too (unwrap allowed).
#[cfg(test)]
mod archive {
    use std::io::Read;

    use axum::body::Body;

    use crate::common::{NOW, setup};
    use domain::access::{ActiveMode, AssetAction, GrantTarget, Permissions, available_modes};
    use domain::api::{ArchiveSummary, ImportOutcome, ImportProblem};
    use domain::api::{
        AssetsOutcome, AttachmentInput, EventsOutcome, UploadOutcome, UploadPurpose,
    };
    use domain::api::{RolesOutcome, UserAdminOutcome};
    use domain::archive::import::{ImportChoices, PersonChoice};
    use domain::archive::{
        ArchiveData, ArchiveKind, DATA_FILE, ExportOptions, MANIFEST_FILE, Manifest, read_data,
        read_manifest,
    };
    use domain::asset::AssetId;
    use domain::asset::AssetName;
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
    use domain::user::Username;
    use image::{ImageBuffer, Rgb};
    use server::archive::import::{import_vehicle, receive};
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

    // Importing (phaseplan-6.md 6d).

    fn office<'a>(
        database: &'a Database,
        admin: &'a SignedIn,
        clock: &'a ManualClock,
    ) -> AdminContext<'a> {
        AdminContext {
            database,
            admin,
            health: Health::Healthy,
            clock,
        }
    }

    /// The truck's file, from a server of its own.
    async fn truck_file() -> Vec<u8> {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let truck = truck(&database, &store, &jordan, &sam, &clock).await;
        let admin = in_mode(&jordan, ActiveMode::Admin);
        exported(
            export(
                &database,
                &Files::Folder(store),
                &admin,
                truck,
                ExportOptions::VEHICLE,
            )
            .await,
        )
        .bytes
    }

    /// Another server: Jordan (its Admin, in Admin mode) and Sam, and its default group.
    async fn other_server() -> (tempfile::TempDir, Database, FileStore, SignedIn) {
        let (temp, database, jordan, _) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        ensure_default_group(&database, test_id(901), Health::Healthy, &clock)
            .await
            .unwrap();
        (temp, database, store, in_mode(&jordan, ActiveMode::Admin))
    }

    async fn upload_file(
        database: &Database,
        store: &FileStore,
        admin: &SignedIn,
        bytes: Vec<u8>,
    ) -> ImportOutcome {
        let clock = ManualClock::new(NOW);
        receive(&office(database, admin, &clock), store, Body::from(bytes)).await
    }

    fn ready(outcome: ImportOutcome) -> ArchiveSummary {
        let ImportOutcome::Ready { summary } = outcome else {
            panic!("expected a summary, got {outcome:?}");
        };
        *summary
    }

    /// Each person as suggested, into the first group.
    fn suggested(summary: &ArchiveSummary, as_copy: Option<&str>) -> ImportChoices {
        ImportChoices {
            as_copy: as_copy.map(|name| AssetName::parse(name).unwrap()),
            people: summary
                .people
                .iter()
                .map(|person| (person.person.id, person.suggestion))
                .collect(),
            group: summary.groups[0].0,
        }
    }

    async fn import(
        database: &Database,
        store: &FileStore,
        admin: &SignedIn,
        summary: &ArchiveSummary,
        choices: ImportChoices,
    ) -> ImportOutcome {
        let clock = ManualClock::new(NOW);
        import_vehicle(
            &office(database, admin, &clock),
            store,
            &summary.upload,
            choices,
        )
        .await
    }

    /// The `.zip`'s entries again, changed by `change`.
    fn rezip(bytes: &[u8], change: impl Fn(&str, Vec<u8>) -> Option<(String, Vec<u8>)>) -> Vec<u8> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut contents = Vec::new();
            entry.read_to_end(&mut contents).unwrap();
            if let Some((name, contents)) = change(&name, contents) {
                out.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                std::io::Write::write_all(&mut out, &contents).unwrap();
            }
        }
        out.finish().unwrap().into_inner()
    }

    #[tokio::test]
    async fn a_vehicle_moves_to_another_server_with_its_records_files_and_people() {
        let file = truck_file().await;
        let (temp, database, store, admin) = other_server().await;

        let summary = ready(upload_file(&database, &store, &admin, file.clone()).await);
        let in_file = summary.vehicle.clone().unwrap();
        assert_eq!(in_file.asset.name.as_str(), "Test truck");
        assert_eq!((in_file.events, in_file.attachments), (1, 1));
        assert!(!summary.already_here);
        assert_eq!(summary.imported_before, None);
        // Jordan and Sam are here with the same IDs (one household's people): linked.
        assert!(summary.people.iter().all(|person| person.suggestion
            == PersonChoice::Link {
                user: person.person.id
            }));

        let outcome = import(
            &database,
            &store,
            &admin,
            &summary,
            suggested(&summary, None),
        )
        .await;
        let ImportOutcome::Imported {
            asset,
            people_made,
            left_out,
        } = outcome
        else {
            panic!("not imported: {outcome:?}");
        };
        assert!(people_made.is_empty());
        assert_eq!(left_out, 0);
        let vehicle = database.asset(asset).await.unwrap().unwrap();
        assert_eq!(vehicle.group, summary.groups[0].0);
        assert_eq!(database.events_of(asset).await.unwrap().len(), 1);
        let attachments = database.attachments_of(asset).await.unwrap();
        assert_eq!(attachments.len(), 1);
        assert!(
            database
                .is_stored(&attachments[0].1.file.hash)
                .await
                .unwrap()
        );
        assert_eq!(vehicle.main_photo, in_file.asset.main_photo);
        assert_eq!(database.import_count().await.unwrap(), 1);
        let left: Vec<_> = std::fs::read_dir(temp.path().join("imports"))
            .unwrap()
            .collect();
        assert!(left.is_empty(), "the upload is removed");

        // The same file again: refused.
        let again = ready(upload_file(&database, &store, &admin, file).await);
        assert!(again.already_here);
        assert!(again.imported_before.is_some());
        assert_eq!(
            import(&database, &store, &admin, &again, suggested(&again, None)).await,
            ImportOutcome::Refused {
                problem: ImportProblem::AlreadyImported
            }
        );
    }

    /// A server with the truck, its Admin (in Admin mode), Sam, the truck, and the truck's file.
    async fn server_with_its_truck() -> (
        tempfile::TempDir,
        Database,
        FileStore,
        SignedIn,
        SignedIn,
        AssetId,
        Vec<u8>,
    ) {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let truck = truck(&database, &store, &jordan, &sam, &clock).await;
        let admin = in_mode(&jordan, ActiveMode::Admin);
        let file = exported(
            export(
                &database,
                &Files::Folder(store.clone()),
                &admin,
                truck,
                ExportOptions::VEHICLE,
            )
            .await,
        )
        .bytes;
        (temp, database, store, admin, sam, truck, file)
    }

    #[tokio::test]
    async fn a_vehicle_already_here_is_imported_as_a_copy_with_new_people() {
        let (_temp, database, store, admin, sam, truck, file) = server_with_its_truck().await;

        let summary = ready(upload_file(&database, &store, &admin, file.clone()).await);
        assert!(summary.already_here);
        assert_eq!(
            import(
                &database,
                &store,
                &admin,
                &summary,
                suggested(&summary, None)
            )
            .await,
            ImportOutcome::Refused {
                problem: ImportProblem::AlreadyHere
            }
        );

        // As a copy, with Sam as a new account (Sam's username is taken here).
        let mut choices = suggested(&summary, Some("Test truck (imported)"));
        for (person, choice) in &mut choices.people {
            if *person == sam.user {
                *choice = PersonChoice::New;
            }
        }
        let outcome = import(&database, &store, &admin, &summary, choices).await;
        let ImportOutcome::Imported {
            asset: copy,
            people_made,
            ..
        } = outcome
        else {
            panic!("not imported: {outcome:?}");
        };
        assert_ne!(copy, truck);
        assert_eq!(people_made, vec![Username::parse("sam2").unwrap()]);
        assert_eq!(
            database.asset(copy).await.unwrap().unwrap().name.as_str(),
            "Test truck (imported)"
        );
        let events = database.events_of(copy).await.unwrap();
        assert_eq!(events.len(), 1);
        assert_ne!(events[0].0, database.events_of(truck).await.unwrap()[0].0);
        let new_sam = database
            .user_by_username(&Username::parse("sam2").unwrap())
            .await
            .unwrap()
            .unwrap();
        assert!(new_sam.user.must_change_password);
        assert!(
            database.grants_for(new_sam.id).await.unwrap().is_empty(),
            "no role yet"
        );
        assert_eq!(
            events[0].1.logged_by, new_sam.id,
            "Sam's fuel-up is the new Sam's"
        );
        assert_eq!(database.assets().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_copy_of_the_same_file_may_be_made_again() {
        let (_temp, database, store, admin, _, _, file) = server_with_its_truck().await;
        for (name, count) in [("Test truck 2", 2), ("Test truck 3", 3)] {
            let summary = ready(upload_file(&database, &store, &admin, file.clone()).await);
            let outcome = import(
                &database,
                &store,
                &admin,
                &summary,
                suggested(&summary, Some(name)),
            )
            .await;
            assert!(
                matches!(outcome, ImportOutcome::Imported { .. }),
                "{outcome:?}"
            );
            assert_eq!(database.assets().await.unwrap().len(), count);
        }
    }

    #[tokio::test]
    async fn only_the_household_admin_in_admin_mode_imports() {
        let file = truck_file().await;
        let (_temp, database, store, admin) = other_server().await;
        let jordan = in_mode(&admin, ActiveMode::Maintainer);
        let (_, _, _, sam) = setup().await;
        for person in [&jordan, &in_mode(&sam, ActiveMode::Admin)] {
            assert_eq!(
                upload_file(&database, &store, person, file.clone()).await,
                ImportOutcome::NotAllowed
            );
        }
    }

    #[tokio::test]
    async fn unsafe_or_damaged_files_are_refused_and_nothing_is_written() {
        let file = truck_file().await;
        let (_temp, database, store, admin) = other_server().await;
        let refused = |problem| ImportOutcome::Refused { problem };

        let outside = rezip(&file, |name, contents| {
            Some((
                if name == DATA_FILE {
                    "../data.json".into()
                } else {
                    name.into()
                },
                contents,
            ))
        });
        let damaged = rezip(&file, |name, mut contents| {
            if name == DATA_FILE {
                let at = contents.iter().position(|byte| *byte == b'T').unwrap();
                contents[at] = b'X';
            }
            Some((name.into(), contents))
        });
        let newer = rezip(&file, |name, contents| {
            if name == MANIFEST_FILE {
                let mut manifest: serde_json::Value = serde_json::from_slice(&contents).unwrap();
                manifest["version"] = 99.into();
                return Some((name.into(), serde_json::to_vec(&manifest).unwrap()));
            }
            Some((name.into(), contents))
        });
        let extra = rezip(&file, |name, contents| Some((name.into(), contents)));
        let extra = rezip(&extra, |name, contents| {
            if name == MANIFEST_FILE {
                return Some(("notes.txt".into(), contents));
            }
            Some((name.into(), contents))
        });
        for (bytes, problem) in [
            (outside, ImportProblem::Unsafe),
            (damaged, ImportProblem::Damaged),
            (newer, ImportProblem::NewerVersion),
            (extra, ImportProblem::Unsafe),
            (b"not a zip at all".to_vec(), ImportProblem::NotAnArchive),
        ] {
            assert_eq!(
                upload_file(&database, &store, &admin, bytes).await,
                refused(problem)
            );
        }

        // A file whose contents don't match its name: read, but refused when it's imported.
        let swapped = rezip(&file, |name, contents| {
            if name.starts_with("files/") {
                return Some((name.into(), b"something else".to_vec()));
            }
            Some((name.into(), contents))
        });
        let summary = ready(upload_file(&database, &store, &admin, swapped).await);
        assert_eq!(
            import(
                &database,
                &store,
                &admin,
                &summary,
                suggested(&summary, None)
            )
            .await,
            refused(ImportProblem::Unsafe)
        );
        assert!(database.assets().await.unwrap().is_empty());
        assert_eq!(database.import_count().await.unwrap(), 0);
    }
}
