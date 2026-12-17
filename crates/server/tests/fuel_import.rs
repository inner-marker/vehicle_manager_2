//! Importing past fuel-ups (phaseplan-6.md 8d, decision #095): a CSV and a workbook read,
//! checked, and imported; each kind of row kept out with the rest imported; a row fixed by hand;
//! the same file twice; readings out of order with records already here; the app's own
//! Fuel-ups CSV; and who may.

mod common;
#[path = "common/workbook.rs"]
mod workbook;

// In a `#[cfg(test)]` module so clippy treats the helpers as test code too (unwrap allowed).
#[cfg(test)]
mod fuel_import {
    use axum::body::Body;

    use crate::common::{NOW, setup};
    use crate::workbook::{Cell, workbook};
    use domain::access::ActiveMode;
    use domain::api::{
        AssetsOutcome, EventsOutcome, FixedRow, FuelImportCheck, FuelImportFile, FuelImportOutcome,
        FuelImportProblem, FuelImportSettings, UploadToken,
    };
    use domain::asset::AssetId;
    use domain::asset_form::AssetForm;
    use domain::dates::EventDates;
    use domain::event::{
        Event, EventInput, EventLocation, EventSource, EventStatus, FuelDetails, Reading,
    };
    use domain::fuel_import::RowTrouble;
    use domain::i18n::{MessageId, messages};
    use domain::location::{LocationSource, Place, TimeZone};
    use domain::meter::{EventKind, MeterId};
    use domain::notes::Notes;
    use domain::preferences::{CurrencyCode, Preferences};
    use domain::sheet_utils::DateOrder;
    use domain::test_support::{ManualClock, test_id};
    use geocoder::Geocoder;
    use server::assets::{AssetsContext, add as add_vehicle, view as vehicle_page};
    use server::fuel_import::{FuelImportContext, check, import, receive};
    use server::groups::ensure_default_group;
    use server::health::Health;
    use server::sessions::SignedIn;
    use storage::Database;
    use storage::files::FileStore;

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

    /// The small test map from `geocoder::test_map`, opened.
    async fn test_map() -> (tempfile::TempDir, Geocoder) {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("geodata-test.gpkg");
        geocoder::test_map::write(&path, geocoder::FORMAT)
            .await
            .unwrap();
        let geocoder = Geocoder::open(&path).await.unwrap();
        (temp, geocoder)
    }

    /// A vehicle named `name`, added by Jordan; it and its odometer.
    async fn vehicle(
        database: &Database,
        jordan: &SignedIn,
        clock: &ManualClock,
        name: &str,
    ) -> (AssetId, MeterId) {
        let admin = in_mode(jordan, ActiveMode::Admin);
        ensure_default_group(database, test_id(901), Health::Healthy, clock)
            .await
            .unwrap();
        let group = database.groups().await.unwrap()[0].0;
        let form = AssetForm {
            name: name.into(),
            ..AssetForm::new("truck", group)
        };
        let AssetsOutcome::Added { id, .. } =
            add_vehicle(&context(database, &admin, clock), &form).await
        else {
            panic!("the vehicle wasn't added");
        };
        let AssetsOutcome::Asset { view } =
            vehicle_page(&context(database, &admin, clock), id).await
        else {
            panic!("no page");
        };
        (id, view.meters.first().unwrap().0)
    }

    /// The place chosen for rows without one.
    fn chosen_place() -> EventLocation {
        EventLocation {
            place: Some(Place::parse("Alpha", "North", "AA").unwrap()),
            coordinates: None,
            accuracy_m: None,
            fix_time: None,
            source: LocationSource::Manual,
            place_name: None,
            saved_place: None,
            geocoder_version: None,
            missing_reason: None,
        }
    }

    /// The settings as suggested for `file` on `asset`.
    fn suggested(asset: AssetId, file: &FuelImportFile) -> FuelImportSettings {
        FuelImportSettings {
            asset,
            sheet: file.sheet,
            columns: file.columns.iter().map(|column| column.suggested).collect(),
            order: file
                .date_orders
                .first()
                .copied()
                .unwrap_or(DateOrder::YearMonthDay),
            currency: CurrencyCode::USD,
            full_by_default: true,
            minutes: 720,
            zone: utc(),
            place: None,
            fixed: Vec::new(),
        }
    }

    fn file(outcome: FuelImportOutcome) -> FuelImportFile {
        let FuelImportOutcome::File { file } = outcome else {
            panic!("not read: {outcome:?}");
        };
        *file
    }

    fn checked(outcome: FuelImportOutcome) -> FuelImportCheck {
        let FuelImportOutcome::Checked { check } = outcome else {
            panic!("not checked: {outcome:?}");
        };
        *check
    }

    /// Each trouble's row, column, and problem.
    fn troubles(troubles: &[RowTrouble]) -> Vec<(usize, Option<usize>, MessageId)> {
        troubles
            .iter()
            .map(|trouble| (trouble.row, trouble.column, trouble.problem))
            .collect()
    }

    /// The vehicle's events, oldest first.
    async fn events_of(database: &Database, asset: AssetId) -> Vec<Event> {
        let mut events: Vec<Event> = database
            .events_of(asset)
            .await
            .unwrap()
            .into_iter()
            .map(|(_, event)| event)
            .collect();
        events.sort_by_key(|event| event.dates.start);
        events
    }

    const FILE: &str = "Date,Odometer (mi),Fuel (gal),Total,City,State,Notes
2024-03-01,1000,10.5,$41.20,Alpha,North,first fill
2024-03-08,1250,11,$43.00,Alpha,,
2024-03-15,1400,abc,$1,Alpha,,
2024-03-22,1100,9,$30,Alpha,,
2024-03-29,1500,10,$40,Nowhere,,
,1600,10,$40,Alpha,,
";

    /// A reading that doesn't fit its neighbours in time.
    fn out_of_order() -> MessageId {
        messages::EVENT_READING_OUT_OF_ORDER
    }

    /// Row 4 of [`FILE`], fixed by hand.
    fn row_4_fixed() -> FixedRow {
        FixedRow {
            row: 4,
            values: ["2024-03-15", "1400", "9.5", "$38", "Alpha", "", ""]
                .map(str::to_owned)
                .to_vec(),
        }
    }

    /// Imports `text` onto `truck` with the suggested settings and row 4 fixed: the settings
    /// and the answer.
    async fn import_file(
        importing: FuelImportContext<'_>,
        truck: AssetId,
        text: &str,
    ) -> (FuelImportSettings, FuelImportOutcome) {
        let read = file(receive(importing, truck, Body::from(text.to_owned())).await);
        let mut settings = suggested(truck, &read);
        settings.fixed = vec![row_4_fixed()];
        let outcome = import(importing, &read.upload, &settings).await;
        (settings, outcome)
    }

    #[tokio::test]
    async fn a_csv_is_checked_row_by_row_with_its_places_matched() {
        let (temp, database, jordan, _sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let (_map, geocoder) = test_map().await;
        let (truck, _) = vehicle(&database, &jordan, &clock, "Test truck").await;
        let maintainer = in_mode(&jordan, ActiveMode::Maintainer);
        let assets = context(&database, &maintainer, &clock);
        let importing = FuelImportContext {
            assets: &assets,
            store: &store,
            geocoder: Some(&geocoder),
        };

        let read = file(receive(importing, truck, Body::from(FILE)).await);
        assert!(read.sheets.is_empty());
        assert_eq!(read.rows, 6);
        assert_eq!(read.columns[0].heading, "Date");
        assert_eq!(read.columns[2].samples, ["10.5", "11", "abc"]);
        let settings = suggested(truck, &read);

        // Each kind of row that won't go in, with the rest ready.
        let found = checked(check(importing, &read.upload, &settings).await);
        assert!(found.missing.is_empty());
        assert_eq!(found.ready, 2);
        assert_eq!(
            found.span,
            Some(("2024-03-01".to_owned(), "2024-03-08".to_owned()))
        );
        assert_eq!(
            troubles(&found.troubles),
            [
                (4, Some(2), messages::FUEL_IMPORT_BAD_NUMBER),
                (5, None, out_of_order()),
                (6, Some(4), messages::FUEL_IMPORT_PLACE_NOT_FOUND),
                (7, Some(0), messages::FUEL_IMPORT_NO_DATE),
            ]
        );
        assert_eq!(found.troubles[0].values[2], "abc");
        // Each place looked up once: Alpha alone is the bigger one.
        let places: Vec<(String, Option<String>, usize)> = found
            .places
            .iter()
            .map(|found| {
                (
                    found.text.clone(),
                    found
                        .place
                        .as_ref()
                        .map(|place| place.region.as_str().to_owned()),
                    found.rows,
                )
            })
            .collect();
        assert_eq!(
            places,
            [
                ("Alpha".to_owned(), Some("South".to_owned()), 2),
                ("Alpha, North".to_owned(), Some("North".to_owned()), 1),
                ("Nowhere".to_owned(), None, 1),
            ]
        );

        // Columns that don't fit: nothing is read.
        let mut wrong = settings.clone();
        wrong.columns.pop();
        let checked_wrong = checked(check(importing, &read.upload, &wrong).await);
        assert_eq!(
            checked_wrong.missing,
            [messages::FUEL_IMPORT_COLUMNS_MISSING]
        );
    }

    #[tokio::test]
    async fn the_good_rows_and_a_fixed_one_are_imported_together() {
        let (temp, database, jordan, _sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let (_map, geocoder) = test_map().await;
        let (truck, odometer) = vehicle(&database, &jordan, &clock, "Test truck").await;
        let maintainer = in_mode(&jordan, ActiveMode::Maintainer);
        let assets = context(&database, &maintainer, &clock);
        let importing = FuelImportContext {
            assets: &assets,
            store: &store,
            geocoder: Some(&geocoder),
        };

        let read = file(receive(importing, truck, Body::from(FILE)).await);
        let mut settings = suggested(truck, &read);
        settings.fixed = vec![row_4_fixed()];
        let FuelImportOutcome::Imported {
            imported,
            headings,
            not_imported,
        } = import(importing, &read.upload, &settings).await
        else {
            panic!("not imported");
        };
        assert_eq!(imported, 3);
        assert_eq!(headings[6], "Notes");
        assert_eq!(
            not_imported.iter().map(|row| row.row).collect::<Vec<_>>(),
            [5, 6, 7]
        );

        // Written finalized, imported, and logged by the importer.
        let events = events_of(&database, truck).await;
        assert_eq!(events.len(), 3);
        for event in &events {
            assert_eq!(event.kind, EventKind::Fuel);
            assert_eq!(event.source, EventSource::Import);
            assert_eq!(event.status, EventStatus::Finalized);
            assert_eq!(event.logged_by, jordan.user);
            assert!(event.finalized.is_some());
        }
        let first = &events[0];
        assert_eq!(first.notes.as_str(), "first fill");
        assert_eq!(first.dates.zone.as_str(), "Etc/GMT");
        // Noon, in the place's zone.
        assert_eq!(
            domain::dates::utc_to_local(first.dates.start, &utc()).unwrap(),
            ("2024-03-01".to_owned(), "12:00".to_owned())
        );
        let fuel = first.fuel.as_ref().unwrap();
        assert_eq!(fuel.cost_minor, Some(4120));
        assert!(fuel.filled_full);
        assert_eq!(first.reading(odometer), Some(1_609_344));
        let place = first.location.place.as_ref().unwrap();
        assert_eq!(
            (place.city.as_str(), place.region.as_str()),
            ("Alpha", "North")
        );
        assert_eq!(events[2].reading(odometer), Some(2_253_082));

        // The upload is gone once imported.
        assert_eq!(
            check(importing, &read.upload, &settings).await,
            FuelImportOutcome::Refused {
                problem: FuelImportProblem::UploadGone
            }
        );
    }

    #[tokio::test]
    async fn the_same_file_again_imports_nothing_twice() {
        let (temp, database, jordan, _sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let (_map, geocoder) = test_map().await;
        let (truck, _) = vehicle(&database, &jordan, &clock, "Test truck").await;
        let maintainer = in_mode(&jordan, ActiveMode::Maintainer);
        let assets = context(&database, &maintainer, &clock);
        let importing = FuelImportContext {
            assets: &assets,
            store: &store,
            geocoder: Some(&geocoder),
        };
        let (settings, outcome) = import_file(importing, truck, FILE).await;
        assert!(matches!(
            outcome,
            FuelImportOutcome::Imported { imported: 3, .. }
        ));

        // Again, with a row out of order with what's now here.
        let again = format!("{FILE}2024-03-10,900,8,$30,Alpha,,\n");
        let read = file(receive(importing, truck, Body::from(again)).await);
        let found = checked(check(importing, &read.upload, &settings).await);
        assert_eq!(found.ready, 0);
        assert_eq!(
            troubles(&found.troubles),
            [
                (2, None, messages::FUEL_IMPORT_ALREADY_HERE),
                (3, None, messages::FUEL_IMPORT_ALREADY_HERE),
                (4, None, messages::FUEL_IMPORT_ALREADY_HERE),
                (5, None, out_of_order()),
                (6, Some(4), messages::FUEL_IMPORT_PLACE_NOT_FOUND),
                (7, Some(0), messages::FUEL_IMPORT_NO_DATE),
                (8, None, out_of_order()),
            ]
        );
        // Importing it writes nothing more.
        let (_, outcome) = import_file(importing, truck, FILE).await;
        assert!(matches!(
            outcome,
            FuelImportOutcome::Imported { imported: 0, .. }
        ));
        assert_eq!(events_of(&database, truck).await.len(), 3);
    }

    #[tokio::test]
    async fn a_workbook_imports_with_the_place_chosen_for_rows_without_one() {
        let (temp, database, jordan, _sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let (truck, odometer) = vehicle(&database, &jordan, &clock, "Test truck").await;
        let admin = in_mode(&jordan, ActiveMode::Admin);
        let assets = context(&database, &admin, &clock);
        // No place data: rows take the place chosen for them.
        let importing = FuelImportContext {
            assets: &assets,
            store: &store,
            geocoder: None,
        };
        let rows: &[&[Cell<'_>]] = &[
            &[
                Cell::Text("Date"),
                Cell::Text("Odometer (km)"),
                Cell::Text("Liters"),
                Cell::Text("Full"),
            ],
            &[
                Cell::Date(45_352.0),
                Cell::Number(1000.0),
                Cell::Number(40.0),
                Cell::Bool(true),
                // Past the headings: left out.
                Cell::Empty,
            ],
            &[
                Cell::Date(45_359.75),
                Cell::Number(1400.0),
                Cell::Number(35.5),
                Cell::Bool(false),
            ],
        ];
        let bytes = workbook(&[("Fuel log", rows)]);
        let read = file(receive(importing, truck, Body::from(bytes)).await);
        assert_eq!(read.sheets, ["Fuel log"]);
        // Its dates arrive written out, which every order reads alike: none to ask for.
        assert_eq!(read.date_orders, [DateOrder::YearMonthDay]);
        let mut settings = suggested(truck, &read);

        let without = checked(check(importing, &read.upload, &settings).await);
        assert_eq!(
            troubles(&without.troubles),
            [
                (2, None, messages::FUEL_IMPORT_NO_PLACE),
                (3, None, messages::FUEL_IMPORT_NO_PLACE),
            ]
        );

        settings.place = Some(chosen_place());
        let FuelImportOutcome::Imported { imported, .. } =
            import(importing, &read.upload, &settings).await
        else {
            panic!("not imported");
        };
        assert_eq!(imported, 2);
        let events = events_of(&database, truck).await;
        assert_eq!(events[0].reading(odometer), Some(1_000_000));
        assert_eq!(events[1].fuel.as_ref().unwrap().volume_ml, 35_500);
        assert!(!events[1].fuel.as_ref().unwrap().filled_full);
        // The date's own time, in the zone chosen.
        assert_eq!(
            domain::dates::utc_to_local(events[1].dates.start, &utc()).unwrap(),
            ("2024-03-08".to_owned(), "18:00".to_owned())
        );
        assert_eq!(events[1].location, chosen_place());
    }

    /// Sam's typed fuel-up, at the chosen place.
    fn fuel_up(asset: AssetId, odometer: MeterId) -> EventInput {
        EventInput {
            asset,
            kind: EventKind::Fuel,
            dates: EventDates {
                start: NOW,
                end: None,
                zone: utc(),
            },
            location: chosen_place(),
            readings: vec![Reading {
                meter: odometer,
                value: 16_090_000,
                reset: false,
            }],
            skipped: vec![],
            fields: vec![],
            notes: Notes::parse("Oil looked low").unwrap(),
            source: EventSource::Typed,
            performed_by: None,
            fuel: Some(FuelDetails {
                volume_ml: 40_000,
                cost_minor: Some(5_000),
                currency: CurrencyCode::USD,
                filled_full: false,
                missed_previous: true,
                highway_pct: 50,
                towing_pct: 10,
                hauling_pct: 0,
                towed: vec![],
                reported_economy: None,
            }),
            work: None,
            lifecycle: None,
            reading_override: None,
        }
    }

    #[tokio::test]
    async fn the_apps_own_fuel_ups_csv_imports_onto_another_vehicle() {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let (truck, odometer) = vehicle(&database, &jordan, &clock, "Test truck").await;
        let saved =
            server::events::add(&context(&database, &sam, &clock), fuel_up(truck, odometer)).await;
        assert!(matches!(saved, EventsOutcome::Saved { .. }), "{saved:?}");
        let EventsOutcome::Events { events } =
            server::events::list(&context(&database, &jordan, &clock), truck).await
        else {
            panic!("no events");
        };
        let meters = database.meters_of(truck).await.unwrap();
        let csv = domain::report::csv::fuel_ups(&events, &meters, None, &Preferences::default());

        let (van, van_odometer) = vehicle(&database, &jordan, &clock, "Test van").await;
        let maintainer = in_mode(&jordan, ActiveMode::Maintainer);
        let assets = context(&database, &maintainer, &clock);
        let importing = FuelImportContext {
            assets: &assets,
            store: &store,
            geocoder: None,
        };
        let read = file(receive(importing, van, Body::from(csv.as_str().to_owned())).await);
        let mut settings = suggested(van, &read);
        settings.place = Some(chosen_place());
        let FuelImportOutcome::Imported {
            imported,
            not_imported,
            ..
        } = import(importing, &read.upload, &settings).await
        else {
            panic!("not imported");
        };
        assert_eq!((imported, not_imported.len()), (1, 0));

        let original = &events_of(&database, truck).await[0];
        let copy = &events_of(&database, van).await[0];
        // To the minute, and the reading and amount as rounded in the file.
        assert_eq!(
            copy.dates.start.as_millis(),
            original.dates.start.as_millis() / 60_000 * 60_000
        );
        assert_eq!(copy.dates.zone, original.dates.zone);
        assert_eq!(copy.notes, original.notes);
        let (mine, theirs) = (copy.fuel.as_ref().unwrap(), original.fuel.as_ref().unwrap());
        assert_eq!(
            (
                mine.cost_minor,
                mine.currency,
                mine.filled_full,
                mine.missed_previous
            ),
            (
                theirs.cost_minor,
                theirs.currency,
                theirs.filled_full,
                theirs.missed_previous
            )
        );
        assert_eq!(
            (mine.highway_pct, mine.towing_pct, mine.hauling_pct),
            (50, 10, 0)
        );
        assert!((mine.volume_ml - theirs.volume_ml).abs() <= 2, "{mine:?}");
        // The file has tenths of a mile (161 m).
        let reading = copy.reading(van_odometer).unwrap();
        assert!((reading - 16_090_000).abs() <= 161, "{reading}");
    }

    #[tokio::test]
    async fn only_a_maintainer_in_maintainer_mode_may_import() {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let (truck, _) = vehicle(&database, &jordan, &clock, "Test truck").await;
        for (who, allowed) in [
            (sam.clone(), false),
            (in_mode(&jordan, ActiveMode::Driver), false),
            (in_mode(&jordan, ActiveMode::Maintainer), true),
        ] {
            let assets = context(&database, &who, &clock);
            let importing = FuelImportContext {
                assets: &assets,
                store: &store,
                geocoder: None,
            };
            let outcome = receive(importing, truck, Body::from(FILE)).await;
            assert_eq!(
                matches!(outcome, FuelImportOutcome::File { .. }),
                allowed,
                "{outcome:?}"
            );
            if !allowed {
                assert_eq!(outcome, FuelImportOutcome::NotAllowed);
                // Nor with an upload's token.
                let token = UploadToken::from_bytes([7; 16]);
                let settings = FuelImportSettings {
                    asset: truck,
                    sheet: 0,
                    columns: Vec::new(),
                    order: DateOrder::YearMonthDay,
                    currency: CurrencyCode::USD,
                    full_by_default: true,
                    minutes: 720,
                    zone: utc(),
                    place: None,
                    fixed: Vec::new(),
                };
                assert_eq!(
                    import(importing, &token, &settings).await,
                    FuelImportOutcome::NotAllowed
                );
            }
        }
        // A vehicle that isn't there.
        let maintainer = in_mode(&jordan, ActiveMode::Maintainer);
        let assets = context(&database, &maintainer, &clock);
        let importing = FuelImportContext {
            assets: &assets,
            store: &store,
            geocoder: None,
        };
        assert_eq!(
            receive(importing, test_id(999), Body::from(FILE)).await,
            FuelImportOutcome::NotFound
        );
    }

    #[tokio::test]
    async fn a_file_over_the_limit_is_refused() {
        let (temp, database, jordan, _sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        let (truck, _) = vehicle(&database, &jordan, &clock, "Test truck").await;
        let maintainer = in_mode(&jordan, ActiveMode::Maintainer);
        let assets = context(&database, &maintainer, &clock);
        let importing = FuelImportContext {
            assets: &assets,
            store: &store,
            geocoder: None,
        };
        let big = vec![b'a'; usize::try_from(domain::fuel_import::MAX_FILE_BYTES).unwrap() + 1];
        assert_eq!(
            receive(importing, truck, Body::from(big)).await,
            FuelImportOutcome::Refused {
                problem: FuelImportProblem::TooLarge
            }
        );
    }
}
