//! The import steps' pure parts: who sees the button, the columns' choices, the settings sent
//! (with the rows fixed by hand), the rows that won't go in, and the file of them.

use domain::access::{ActiveMode, Permissions, Role};
use domain::api::{FuelImportColumn, UploadToken};
use domain::custom_field::FieldKey;
use domain::label::Label;
use domain::location::Coordinates;
use domain::meter::{MeterDirection, MeterUnit};
use domain::test_support::test_id;

use super::*;

fn meter(name: &str, dimension: MeterDimension) -> Meter {
    Meter {
        asset: test_id(1),
        name: Label::parse(name).unwrap(),
        dimension,
        unit: MeterUnit::Miles,
        precision: 0,
        description: None,
        required_for: vec![],
        direction: MeterDirection::Up,
        reset_to: None,
        key: FieldKey::parse(&name.to_lowercase().replace(' ', "-")).unwrap(),
        formula: None,
    }
}

fn meters() -> Vec<(MeterId, Meter)> {
    vec![
        (test_id(10), meter("Odometer", MeterDimension::Distance)),
        (test_id(11), meter("Engine hours", MeterDimension::Duration)),
    ]
}

fn file() -> FuelImportFile {
    let column = |heading: &str, suggested| FuelImportColumn {
        heading: heading.to_owned(),
        samples: vec![],
        suggested,
    };
    FuelImportFile {
        upload: UploadToken::from_bytes([1; 16]),
        sheets: vec!["Log".to_owned(), "Notes".to_owned()],
        sheet: 0,
        columns: vec![
            column("Date", ColumnKind::Date),
            column(
                "Gal",
                ColumnKind::Fuel {
                    unit: Some(VolumeUnit::UsGallons),
                },
            ),
            column("Pump", ColumnKind::Ignore),
        ],
        rows: 3,
        date_orders: vec![DateOrder::DayMonthYear],
    }
}

fn trouble(row: usize, column: Option<usize>, problem: MessageId) -> RowTrouble {
    RowTrouble {
        row,
        values: vec![format!("value {row}"), "10".to_owned(), String::new()],
        column,
        problem,
    }
}

#[test]
fn the_button_is_a_maintainers_in_maintainer_mode_while_it_takes_records() {
    let maintainer = Permissions::of_role(Role::Maintainer);
    assert!(may_import(maintainer, ActiveMode::Maintainer, true));
    assert!(may_import(
        Permissions::of_role(Role::Admin),
        ActiveMode::Admin,
        true
    ));
    // Not in Driver mode, not for a Driver, and not once it's disposed of.
    assert!(!may_import(maintainer, ActiveMode::Driver, true));
    assert!(!may_import(
        Permissions::of_role(Role::Driver),
        ActiveMode::Maintainer,
        true
    ));
    assert!(!may_import(maintainer, ActiveMode::Maintainer, false));
}

#[test]
fn every_kind_reads_back_from_its_select_value() {
    let mut kinds: Vec<ColumnKind> = KINDS.iter().map(|(_, kind, _)| *kind).collect();
    kinds.push(ColumnKind::Reading {
        meter: test_id(10),
        unit: None,
    });
    kinds.push(ColumnKind::Field { field: test_id(30) });
    for kind in kinds {
        assert_eq!(kind_from(&kind_value(kind)), Some(kind), "{kind:?}");
    }
    // A unit isn't part of the value.
    let litres = ColumnKind::Fuel {
        unit: Some(VolumeUnit::Liters),
    };
    assert_eq!(kind_value(litres), "fuel");
    assert_eq!(kind_from("nonsense"), None);
    assert_eq!(kind_from("meter:not-an-id"), None);
}

#[test]
fn the_list_has_the_vehicles_meters_and_fields() {
    let options = kind_options(&meters(), &[]);
    let values: Vec<&str> = options.iter().map(|(value, _)| value.as_str()).collect();
    assert_eq!(values[..5], ["ignore", "date", "time", "date-time", "zone"]);
    assert_eq!(values[5], format!("meter:{}", test_id::<Meter>(10)));
    assert_eq!(options[5].1, "Odometer");
    assert_eq!(options.len(), KINDS.len() + 2);
    assert_eq!(options[0].1, "(not imported)");
}

#[test]
fn a_distance_or_volume_column_has_a_unit() {
    let meters = meters();
    let odometer = ColumnKind::Reading {
        meter: test_id(10),
        unit: None,
    };
    let hours = ColumnKind::Reading {
        meter: test_id(11),
        unit: None,
    };
    let units = |kind| -> Vec<&str> {
        unit_options(kind, &meters)
            .into_iter()
            .map(|(value, _)| value)
            .collect()
    };
    assert_eq!(units(odometer), ["", "mi", "km"]);
    assert_eq!(
        units(ColumnKind::Fuel { unit: None }),
        ["", "gal", "gal-uk", "l"]
    );
    assert_eq!(
        units(ColumnKind::Price { unit: None }),
        ["", "gal", "gal-uk", "l"]
    );
    assert!(units(hours).is_empty());
    assert!(units(ColumnKind::Cost).is_empty());
    for (kind, value) in [
        (odometer, "km"),
        (ColumnKind::Fuel { unit: None }, "gal-uk"),
        (ColumnKind::Price { unit: None }, "l"),
    ] {
        let chosen = with_unit(kind, value);
        assert_eq!(unit_value(chosen), value);
        assert_eq!(unit_value(with_unit(chosen, "")), "");
    }
}

#[test]
fn the_settings_sent_carry_the_choices_and_the_fixed_rows() {
    let file = file();
    let mut chosen = Choices::suggested(&file, CurrencyCode::USD);
    // The only order the dates read in.
    assert_eq!(chosen.order, DateOrder::DayMonthYear);
    assert_eq!(
        chosen.columns[1],
        ColumnKind::Fuel {
            unit: Some(VolumeUnit::UsGallons)
        }
    );
    chosen.time = "07:45".to_owned();
    chosen.fixed = with_fix(&chosen.fixed, 4, vec!["14/3/2025".to_owned()]);
    chosen.fixed = with_fix(&chosen.fixed, 2, vec!["1/3/2025".to_owned()]);
    // A second fix of a row replaces the first.
    chosen.fixed = with_fix(&chosen.fixed, 4, vec!["15/3/2025".to_owned()]);
    let zone = TimeZone::parse("America/New_York").unwrap();
    let settings = chosen.settings(&file, test_id(1), None, zone.clone());
    assert_eq!(settings.minutes, 7 * 60 + 45);
    assert_eq!(settings.zone, zone);
    assert_eq!(settings.columns, chosen.columns);
    assert!(settings.full_by_default);
    assert_eq!(
        settings.fixed,
        [
            FixedRow {
                row: 2,
                values: vec!["1/3/2025".to_owned()]
            },
            FixedRow {
                row: 4,
                values: vec!["15/3/2025".to_owned()]
            },
        ]
    );
    assert_eq!(minutes("not a time"), 720);
    assert_eq!(minutes("25:00"), 720);
}

#[test]
fn the_place_for_rows_without_is_a_saved_one_or_a_town_typed() {
    let saved = vec![(
        test_id(40),
        SavedPlace {
            owner: test_id(1),
            name: Label::parse("Home garage").unwrap(),
            coordinates: Coordinates::parse("35.5951", "-82.5515").unwrap(),
            radius_m: 150,
            place: Place::parse("Asheville", "North Carolina", "US").unwrap(),
        },
    )];
    assert_eq!(chosen_location(&PlaceChoice::None, &saved), None);
    let home = chosen_location(&PlaceChoice::Saved(test_id(40)), &saved).unwrap();
    assert_eq!(home.saved_place, Some(test_id(40)));
    assert_eq!(home.source, LocationSource::SavedPlace);
    assert_eq!(home.place_name.unwrap().as_str(), "Home garage");
    assert_eq!(
        chosen_location(&PlaceChoice::Saved(test_id(41)), &saved),
        None
    );
    let typed = PlaceChoice::Typed("Salem".into(), "MA".into(), "us".into());
    let town = chosen_location(&typed, &saved).unwrap();
    assert_eq!(town.place.unwrap().city.as_str(), "Salem");
    assert_eq!(town.source, LocationSource::Manual);
    // Not complete yet.
    let half = PlaceChoice::Typed("Salem".into(), String::new(), String::new());
    assert_eq!(chosen_location(&half, &saved), None);
    assert_eq!(place_value(&typed), "typed");
}

#[test]
fn rows_already_here_in_a_run_are_one_line_and_the_rest_one_each() {
    let troubles = [
        trouble(12, Some(1), messages::FUEL_IMPORT_BAD_NUMBER),
        trouble(51, None, messages::FUEL_IMPORT_ALREADY_HERE),
        trouble(52, None, messages::FUEL_IMPORT_ALREADY_HERE),
        trouble(53, None, messages::FUEL_IMPORT_ALREADY_HERE),
        trouble(60, None, messages::FUEL_IMPORT_ALREADY_HERE),
        trouble(97, Some(0), messages::FUEL_IMPORT_BAD_DATE),
    ];
    let lines = trouble_lines(&troubles);
    assert_eq!(lines.len(), 4);
    let headings = ["Date".to_owned(), "Gal".to_owned(), "Pump".to_owned()];
    let texts: Vec<String> = lines
        .iter()
        .map(|line| line_text(line, &headings))
        .collect();
    assert_eq!(
        texts,
        [
            "Row 12: Gal: Not a number",
            "Rows 51–53: Already here: a fuel-up on this day with this odometer reading",
            "Row 60: Already here: a fuel-up on this day with this odometer reading",
            "Row 97: Date: Not a date in the order chosen",
        ]
    );
    assert!(matches!(&lines[0], TroubleLine::One(one) if one.row == 12));
}

#[test]
fn the_rows_not_imported_file_keeps_the_columns_and_says_why() {
    let headings = ["Date".to_owned(), "Gal".to_owned(), "Pump".to_owned()];
    let (name, text) = not_imported_file(
        "Test truck",
        &headings,
        &[trouble(12, Some(1), messages::FUEL_IMPORT_BAD_NUMBER)],
    );
    assert_eq!(name, "Test truck fuel-ups not imported.csv");
    assert_eq!(
        text,
        "\u{feff}Date,Gal,Pump,Why not imported\r\nvalue 12,10,,Gal: Not a number\r\n"
    );
}

#[test]
fn each_refusal_says_why() {
    use domain::api::FuelImportProblem;
    for problem in [
        FuelImportProblem::TooLarge,
        FuelImportProblem::TooManyRows,
        FuelImportProblem::Unreadable,
        FuelImportProblem::Empty,
        FuelImportProblem::UploadGone,
    ] {
        assert_eq!(
            outcome_message(&FuelImportOutcome::Refused { problem }),
            problem.message()
        );
    }
    assert_eq!(
        outcome_message(&FuelImportOutcome::NotAllowed),
        messages::FUEL_IMPORT_NOT_ALLOWED
    );
    assert_eq!(
        outcome_message(&FuelImportOutcome::NotFound),
        messages::FUEL_IMPORT_NO_SUCH_VEHICLE
    );
    assert_eq!(
        outcome_message(&FuelImportOutcome::Unavailable),
        messages::IMPORT_UNAVAILABLE
    );
}

#[test]
fn the_steps_texts_read() {
    let read = |id, args: &[(&str, MessageArg)]| tr_with(id, args);
    assert_eq!(
        read(messages::FUEL_IMPORT_READY, &[("count", count(143))]),
        "143 fuel-ups ready to import"
    );
    assert_eq!(
        read(messages::FUEL_IMPORT_READY, &[("count", count(1))]),
        "1 fuel-up ready to import"
    );
    assert_eq!(
        read(messages::FUEL_IMPORT_WONT, &[("count", count(9))]),
        "9 rows won't be imported:"
    );
    assert_eq!(
        read(messages::FUEL_IMPORT_ACTION, &[("count", count(143))]),
        "Import 143 fuel-ups"
    );
    assert_eq!(
        read(messages::FUEL_IMPORT_DONE, &[("count", count(1))]),
        "Imported 1 fuel-up."
    );
    assert_eq!(
        read(messages::FUEL_IMPORT_DOWNLOAD, &[("count", count(9))]),
        "⬇ The 9 rows not imported (.csv)"
    );
    assert_eq!(
        read(
            messages::FUEL_IMPORT_PLACES_FOUND,
            &[("found", count(2)), ("count", count(3))]
        ),
        "2 of 3 places found"
    );
    assert_eq!(
        read(messages::FUEL_IMPORT_STEP, &[("step", count(2))]),
        "Step 2 of 3"
    );
    assert_eq!(
        date_shown("not a date", &Preferences::default()),
        "not a date"
    );
}
