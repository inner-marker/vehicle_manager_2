//! Matching a fuel-up file's columns, and reading its rows.

use super::*;
use crate::custom_field::FieldKey;
use crate::event::FieldData;
use crate::label::Label;
use crate::meter::{EventKind, MeterDirection};
use crate::test_support::test_id;

const ODOMETER: u32 = 10;
const HOURS: u32 = 11;
const TRIP_TIME: u32 = 20;
const TOLL: u32 = 21;
const PREMIUM: u32 = 22;

fn meter(name: &str, dimension: MeterDimension, unit: MeterUnit, precision: u8) -> Meter {
    Meter {
        asset: test_id(1),
        name: Label::parse(name).unwrap(),
        dimension,
        unit,
        precision,
        description: None,
        required_for: vec![],
        direction: MeterDirection::Up,
        reset_to: None,
        key: FieldKey::parse(&name.to_lowercase().replace(' ', "-")).unwrap(),
        formula: None,
    }
}

/// An odometer fuel-ups require, and an hour meter.
fn meters() -> Vec<(MeterId, Meter)> {
    vec![
        (
            test_id(HOURS),
            meter(
                "Engine hours",
                MeterDimension::Duration,
                MeterUnit::Hours,
                1,
            ),
        ),
        (
            test_id(ODOMETER),
            Meter {
                required_for: vec![EventKind::Fuel],
                ..meter("Odometer", MeterDimension::Distance, MeterUnit::Miles, 0)
            },
        ),
    ]
}

fn field(label: &str, kind: FieldKind) -> CustomField {
    CustomField {
        asset: test_id(1),
        shown_on: vec![EventKind::Fuel],
        key: FieldKey::parse(&label.to_lowercase().replace(' ', "-")).unwrap(),
        label: Label::parse(label).unwrap(),
        kind,
        enabled: true,
        required_for: vec![],
        range: None,
    }
}

/// A trip time, a toll paid (a number with two decimals), and premium fuel (yes or no).
fn fields() -> Vec<(CustomFieldId, CustomField)> {
    vec![
        (test_id(TRIP_TIME), field("Trip time", FieldKind::Duration)),
        (
            test_id(TOLL),
            field("Toll", FieldKind::Number { decimals: 2 }),
        ),
        (test_id(PREMIUM), field("Premium", FieldKind::YesNo)),
    ]
}

fn headings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn row(cells: &[&str]) -> Vec<String> {
    headings(cells)
}

fn odometer(unit: Option<DistanceUnit>) -> ColumnKind {
    ColumnKind::Reading {
        meter: test_id(ODOMETER),
        unit,
    }
}

/// Reads `cells` with `columns`, in US units and dollars, full by default.
fn read(columns: &[ColumnKind], cells: &[&str]) -> Result<FuelRow, RowProblem> {
    let (meters, fields, units) = (meters(), fields(), Preferences::default());
    Reader {
        columns,
        meters: &meters,
        fields: &fields,
        units: &units,
        order: DateOrder::MonthDayYear,
        currency: CurrencyCode::USD,
        full_by_default: true,
    }
    .read(&row(cells))
}

fn problem(columns: &[ColumnKind], cells: &[&str]) -> RowProblem {
    read(columns, cells).unwrap_err()
}

#[test]
fn this_app_s_own_headings_match() {
    let own = headings(&[
        "Date",
        "Time",
        "Time zone",
        "Odometer (km)",
        "Fuel (gal (UK))",
        "Cost",
        "Currency",
        "Price per gal (UK)",
        "Full tank",
        "Missed a fill-up before",
        "Highway (%)",
        "Towing (%)",
        "Hauling (%)",
        "Economy (mpg (UK))",
        "Notes",
    ]);
    assert_eq!(
        suggest_columns(&own, &meters(), &[]),
        vec![
            ColumnKind::Date,
            ColumnKind::Time,
            ColumnKind::Zone,
            odometer(Some(DistanceUnit::Kilometers)),
            ColumnKind::Fuel {
                unit: Some(VolumeUnit::ImperialGallons)
            },
            ColumnKind::Cost,
            ColumnKind::Currency,
            ColumnKind::Price {
                unit: Some(VolumeUnit::ImperialGallons)
            },
            ColumnKind::FullTank,
            ColumnKind::MissedPrevious,
            ColumnKind::Highway,
            ColumnKind::Towing,
            ColumnKind::Hauling,
            ColumnKind::Ignore,
            ColumnKind::Notes,
        ]
    );
}

#[test]
fn other_apps_headings_match_by_their_usual_words() {
    let other = headings(&[
        "Fill Date",
        "Mileage",
        "Gallons",
        "Price/Gal",
        "Total",
        "Station",
        "City",
        "State",
        "Lat",
        "Lng",
        "Comments",
        "Memo",
        "Engine Hours",
        "Odd column",
    ]);
    assert_eq!(
        suggest_columns(&other, &meters(), &[]),
        vec![
            ColumnKind::Date,
            odometer(Some(DistanceUnit::Miles)),
            ColumnKind::Fuel {
                unit: Some(VolumeUnit::UsGallons)
            },
            ColumnKind::Price {
                unit: Some(VolumeUnit::UsGallons)
            },
            ColumnKind::Cost,
            ColumnKind::PlaceName,
            ColumnKind::City,
            ColumnKind::Region,
            ColumnKind::Latitude,
            ColumnKind::Longitude,
            ColumnKind::Notes,
            // A second notes column is left for the person to choose.
            ColumnKind::Ignore,
            ColumnKind::Reading {
                meter: test_id(HOURS),
                unit: None
            },
            ColumnKind::Ignore,
        ]
    );
}

#[test]
fn a_custom_field_s_own_name_matches_first() {
    let names = headings(&["Date", "Liters", "Toll", "Trip time", "premium"]);
    assert_eq!(
        suggest_columns(&names, &meters(), &fields()),
        vec![
            ColumnKind::Date,
            ColumnKind::Fuel {
                unit: Some(VolumeUnit::Liters)
            },
            ColumnKind::Field {
                field: test_id(TOLL)
            },
            ColumnKind::Field {
                field: test_id(TRIP_TIME)
            },
            ColumnKind::Field {
                field: test_id(PREMIUM)
            },
        ]
    );
}

#[test]
fn without_an_odometer_a_mileage_column_is_ignored() {
    assert_eq!(
        suggest_columns(&headings(&["Odometer"]), &[], &[]),
        vec![ColumnKind::Ignore]
    );
}

#[test]
fn a_date_and_fuel_column_are_needed_and_each_thing_once() {
    assert_eq!(
        missing_columns(&[ColumnKind::Cost, ColumnKind::Ignore, ColumnKind::Ignore]),
        vec![
            messages::FUEL_IMPORT_NEED_DATE,
            messages::FUEL_IMPORT_NEED_FUEL
        ]
    );
    let twice = [
        ColumnKind::DateTime,
        ColumnKind::Fuel { unit: None },
        ColumnKind::Fuel {
            unit: Some(VolumeUnit::Liters),
        },
    ];
    assert_eq!(missing_columns(&twice), vec![messages::FUEL_IMPORT_TWICE]);
    assert!(missing_columns(&[ColumnKind::Date, ColumnKind::Fuel { unit: None }]).is_empty());
}

#[test]
fn a_row_of_this_app_s_own_file_reads_back() {
    let columns = [
        ColumnKind::Date,
        ColumnKind::Time,
        ColumnKind::Zone,
        odometer(Some(DistanceUnit::Miles)),
        ColumnKind::Fuel {
            unit: Some(VolumeUnit::UsGallons),
        },
        ColumnKind::Cost,
        ColumnKind::Currency,
        ColumnKind::Price {
            unit: Some(VolumeUnit::UsGallons),
        },
        ColumnKind::FullTank,
        ColumnKind::MissedPrevious,
        ColumnKind::Highway,
        ColumnKind::Towing,
        ColumnKind::Hauling,
        ColumnKind::Ignore,
        ColumnKind::Notes,
    ];
    let fill = read(
        &columns,
        &[
            "2025-03-14",
            "15:30",
            "America/New_York",
            "52310.0",
            "10.000",
            "41.20",
            "CAD",
            "4.120",
            "No",
            "Yes",
            "60",
            "0",
            "10",
            "31.2",
            "'=Card ending 1234",
        ],
    )
    .unwrap();
    assert_eq!(fill.date, jiff::civil::date(2025, 3, 14));
    assert_eq!(fill.time, Some(jiff::civil::time(15, 30, 0, 0)));
    assert_eq!(
        fill.zone,
        Some(TimeZone::parse("America/New_York").unwrap())
    );
    assert_eq!(
        fill.readings,
        vec![Reading {
            meter: test_id(ODOMETER),
            value: parse_distance("52310", DistanceUnit::Miles).unwrap(),
            reset: false,
        }]
    );
    assert_eq!(
        fill.fuel,
        FuelDetails {
            volume_ml: parse_volume("10", VolumeUnit::UsGallons).unwrap(),
            cost_minor: Some(4120),
            currency: CurrencyCode::parse("CAD").unwrap(),
            filled_full: false,
            missed_previous: true,
            highway_pct: 60,
            towing_pct: 0,
            hauling_pct: 10,
            towed: vec![],
            reported_economy: None,
        }
    );
    // The guard against formulas comes off.
    assert_eq!(fill.notes.as_str(), "=Card ending 1234");
    assert_eq!(fill.place, PlaceText::default());
}

#[test]
fn cells_read_as_people_type_them() {
    let columns = [
        ColumnKind::Date,
        ColumnKind::Fuel {
            unit: Some(VolumeUnit::Liters),
        },
        ColumnKind::Cost,
        odometer(Some(DistanceUnit::Kilometers)),
        ColumnKind::FullTank,
    ];
    let fill = read(
        &columns,
        &["Mar 14, 2025", "41,5", "€ 1.041,20", "84 120", "partial"],
    )
    .unwrap();
    assert_eq!(fill.time, None);
    assert_eq!(fill.fuel.volume_ml, 41_500);
    assert_eq!(fill.fuel.cost_minor, Some(104_120));
    assert_eq!(fill.readings[0].value, 84_120_000);
    assert!(!fill.fuel.filled_full);
    // Left out: the import's defaults.
    let plain = read(&columns, &["3/14/25", "41.5", "", "", ""]).unwrap();
    assert_eq!(plain.date, jiff::civil::date(2025, 3, 14));
    assert_eq!(plain.fuel.cost_minor, None);
    assert_eq!(plain.fuel.currency, CurrencyCode::USD);
    assert!(plain.fuel.filled_full);
    assert!(plain.readings.is_empty());
}

#[test]
fn the_cost_is_the_price_times_the_amount_when_not_given() {
    let gallons = ColumnKind::Fuel {
        unit: Some(VolumeUnit::UsGallons),
    };
    let per_gallon = ColumnKind::Price {
        unit: Some(VolumeUnit::UsGallons),
    };
    let columns = [ColumnKind::Date, gallons, per_gallon, ColumnKind::Cost];
    // 12.345 gal at $3.459: $42.701355, to the cent.
    let fill = read(&columns, &["2025-03-14", "12.345", "3.459", ""]).unwrap();
    assert_eq!(fill.fuel.cost_minor, Some(4270));
    // The Cost column wins when it's there.
    let fill = read(&columns, &["2025-03-14", "12.345", "3.459", "42.69"]).unwrap();
    assert_eq!(fill.fuel.cost_minor, Some(4269));
    // A price per liter with gallons: the amount is converted (10 gal is 37.854 L).
    let per_liter = ColumnKind::Price {
        unit: Some(VolumeUnit::Liters),
    };
    let fill = read(
        &[ColumnKind::Date, gallons, per_liter],
        &["2025-03-14", "10", "1.00"],
    )
    .unwrap();
    assert_eq!(fill.fuel.cost_minor, Some(3785));
}

#[test]
fn excel_s_date_and_time_numbers_read() {
    let columns = [
        ColumnKind::Date,
        ColumnKind::Time,
        ColumnKind::Fuel { unit: None },
    ];
    let fill = read(&columns, &["45730", "0.6458333333", "10"]).unwrap();
    assert_eq!(fill.date, jiff::civil::date(2025, 3, 14));
    assert_eq!(fill.time, Some(jiff::civil::time(15, 30, 0, 0)));
    let together = read(
        &[ColumnKind::DateTime, ColumnKind::Fuel { unit: None }],
        &["45730.6458333333", "10"],
    )
    .unwrap();
    assert_eq!(together.time, Some(jiff::civil::time(15, 30, 0, 0)));
}

#[test]
fn custom_fields_read_in_their_kind() {
    let columns = [
        ColumnKind::Date,
        ColumnKind::Fuel { unit: None },
        ColumnKind::Field {
            field: test_id(TOLL),
        },
        ColumnKind::Field {
            field: test_id(PREMIUM),
        },
        ColumnKind::Field {
            field: test_id(TRIP_TIME),
        },
    ];
    let fill = read(&columns, &["2025-03-14", "10", "$1,250.50", "Y", ""]).unwrap();
    assert_eq!(
        fill.fields,
        vec![
            FieldValue {
                field: test_id(TOLL),
                data: FieldData::Number(125_050),
            },
            FieldValue {
                field: test_id(PREMIUM),
                data: FieldData::YesNo(true),
            },
        ]
    );
    assert_eq!(
        problem(&columns, &["2025-03-14", "10", "1.234", "", ""]),
        RowProblem::at(2, messages::QUANTITY_TOO_PRECISE)
    );
    assert_eq!(
        problem(&columns, &["2025-03-14", "10", "", "maybe", ""]),
        RowProblem::at(3, messages::FUEL_IMPORT_BAD_YES_NO)
    );
}

#[test]
fn where_is_kept_as_written() {
    let columns = [
        ColumnKind::Date,
        ColumnKind::Fuel { unit: None },
        ColumnKind::PlaceName,
        ColumnKind::CityRegion,
        ColumnKind::Latitude,
        ColumnKind::Longitude,
    ];
    let fill = read(
        &columns,
        &[
            "2025-03-14",
            "10",
            "Corner Gas",
            "Asheville, NC",
            "35.5951",
            "-82.5515",
        ],
    )
    .unwrap();
    assert_eq!(
        fill.place,
        PlaceText {
            name: Some("Corner Gas".to_owned()),
            city_region: Some("Asheville, NC".to_owned()),
            coordinates: Some(Coordinates::parse("35.5951", "-82.5515").unwrap()),
            ..PlaceText::default()
        }
    );
    assert_eq!(
        problem(&columns, &["2025-03-14", "10", "", "", "35.5951", ""]),
        RowProblem::at(5, messages::FUEL_IMPORT_BAD_COORDINATES)
    );
    assert_eq!(
        problem(&columns, &["2025-03-14", "10", "", "", "135", "10"]),
        RowProblem::at(4, messages::FUEL_IMPORT_BAD_COORDINATES)
    );
}

#[test]
fn a_row_that_can_t_be_read_says_where_and_why() {
    let columns = [
        ColumnKind::Date,
        ColumnKind::Fuel { unit: None },
        ColumnKind::Time,
        ColumnKind::Zone,
        ColumnKind::Currency,
        ColumnKind::Highway,
        ColumnKind::FullTank,
        odometer(None),
    ];
    // Each case: a good row with one cell changed, and the problem it makes.
    let cases = [
        (0, "", messages::FUEL_IMPORT_NO_DATE),
        (0, "2/30/2025", messages::FUEL_IMPORT_BAD_DATE),
        (1, "", messages::FUEL_IMPORT_NO_FUEL),
        (1, "0", messages::FUEL_IMPORT_BAD_NUMBER),
        (1, "ten", messages::FUEL_IMPORT_BAD_NUMBER),
        (2, "25:00", messages::FUEL_IMPORT_BAD_TIME),
        (3, "Mars/Base", messages::FUEL_IMPORT_BAD_ZONE),
        (4, "dollars", messages::FUEL_IMPORT_BAD_CURRENCY),
        (5, "150", messages::FUEL_IMPORT_BAD_PERCENT),
        (6, "maybe", messages::FUEL_IMPORT_BAD_YES_NO),
        (7, "-5", messages::FUEL_IMPORT_BAD_NUMBER),
    ];
    let good = ["3/14/2025", "10", "", "", "", "", "", ""];
    assert!(read(&columns, &good).is_ok());
    for (column, text, why) in cases {
        let mut cells = good;
        cells[column] = text;
        assert_eq!(
            problem(&columns, &cells),
            RowProblem::at(column, why),
            "{cells:?}"
        );
    }
    // No date column at all.
    assert_eq!(
        problem(&[ColumnKind::Fuel { unit: None }], &["10"]),
        RowProblem {
            column: None,
            problem: messages::FUEL_IMPORT_NO_DATE
        }
    );
}

#[test]
fn the_date_order_comes_from_the_dates() {
    let columns = [ColumnKind::Fuel { unit: None }, ColumnKind::Date];
    let rows = |dates: &[&str]| -> Vec<Vec<String>> {
        dates.iter().map(|date| row(&["10", date])).collect()
    };
    assert_eq!(
        date_orders(&rows(&["3/14/2025", "4/2/2025", "45730"]), &columns),
        vec![DateOrder::MonthDayYear]
    );
    assert_eq!(
        date_orders(&rows(&["14.03.2025", "2.4.2025"]), &columns),
        vec![DateOrder::DayMonthYear]
    );
    assert_eq!(
        date_orders(&rows(&["3/4/2025", ""]), &columns),
        vec![DateOrder::MonthDayYear, DateOrder::DayMonthYear]
    );
}

#[test]
fn dates_that_read_the_same_in_every_order_need_no_choice() {
    let columns = [ColumnKind::Fuel { unit: None }, ColumnKind::Date];
    let rows = |dates: &[&str]| -> Vec<Vec<String>> {
        dates.iter().map(|date| row(&["10", date])).collect()
    };
    // A workbook's dates arrive written out, which every order reads alike.
    assert_eq!(
        date_orders(&rows(&["2025-03-14 12:00", "2025-04-02"]), &columns),
        vec![DateOrder::YearMonthDay]
    );
    // Days that are their own month read alike either way round.
    assert_eq!(
        date_orders(&rows(&["3/3/2025", "11/11/2025", ""]), &columns),
        vec![DateOrder::MonthDayYear]
    );
    // Only Excel's date numbers: nothing to choose.
    assert_eq!(
        date_orders(&rows(&["45730", "45745"]), &columns).len(),
        1
    );
    // One date that reads two ways still asks.
    assert_eq!(
        date_orders(&rows(&["3/3/2025", "3/4/2025"]), &columns),
        vec![DateOrder::MonthDayYear, DateOrder::DayMonthYear]
    );
}

#[test]
fn a_place_s_parts_come_from_its_columns_or_city_comma_state() {
    let parts = |city: &str, region: Option<&str>, country: Option<&str>| {
        Some(PlaceParts {
            city: city.to_owned(),
            region: region.map(str::to_owned),
            country: country.map(str::to_owned),
        })
    };
    let one = |text: &str| PlaceText {
        city_region: Some(text.to_owned()),
        ..PlaceText::default()
    };
    assert_eq!(
        one("Asheville, NC").parts(),
        parts("Asheville", Some("NC"), None)
    );
    assert_eq!(
        one(" Asheville ,NC, USA ").parts(),
        parts("Asheville", Some("NC"), Some("USA"))
    );
    assert_eq!(
        one("Paris, Île-de-France, Paris, France").parts(),
        parts("Paris, Île-de-France", Some("Paris"), Some("France"))
    );
    assert_eq!(one("Boone").parts(), parts("Boone", None, None));
    assert_eq!(one(", NC").parts(), None);
    assert_eq!(PlaceText::default().parts(), None);
    // The separate columns win.
    let both = PlaceText {
        city: Some("Boone".to_owned()),
        country: Some("US".to_owned()),
        city_region: Some("Asheville, NC".to_owned()),
        ..PlaceText::default()
    };
    assert_eq!(both.parts(), parts("Boone", Some("NC"), Some("US")));
}

/// Where every test row was.
fn somewhere() -> EventLocation {
    EventLocation {
        place: Some(crate::location::Place::parse("Asheville", "North Carolina", "US").unwrap()),
        coordinates: None,
        accuracy_m: None,
        fix_time: None,
        source: crate::location::LocationSource::Manual,
        place_name: None,
        saved_place: None,
        geocoder_version: None,
        missing_reason: None,
    }
}

fn input(cells: &[&str], minutes: u16) -> EventInput {
    let columns = [
        ColumnKind::Date,
        odometer(None),
        ColumnKind::Fuel { unit: None },
    ];
    read(&columns, cells)
        .unwrap()
        .into_input(
            test_id(1),
            somewhere(),
            TimeZone::parse("America/New_York").unwrap(),
            minutes,
        )
        .unwrap()
}

#[test]
fn a_row_becomes_an_imported_fuel_up_at_the_time_chosen_in_its_zone() {
    let fill = input(&["2025-03-14", "48210", "10.5"], 9 * 60 + 30);
    assert_eq!(fill.kind, EventKind::Fuel);
    assert_eq!(fill.source, EventSource::Import);
    assert_eq!(fill.location, somewhere());
    assert_eq!(
        utc_to_local(fill.dates.start, &fill.dates.zone).unwrap(),
        ("2025-03-14".to_owned(), "09:30".to_owned())
    );
    // 2025-03-14 09:30 in New York (daylight time) is 13:30 UTC.
    assert_eq!(
        utc_to_local(fill.dates.start, &TimeZone::utc()).unwrap(),
        ("2025-03-14".to_owned(), "13:30".to_owned())
    );
    // A time past the day's end is noon.
    let fill = input(&["2025-03-14", "48210", "10.5"], 24 * 60);
    assert_eq!(
        utc_to_local(fill.dates.start, &fill.dates.zone).unwrap().1,
        "12:00"
    );
}

#[test]
fn a_fuel_up_is_already_here_on_the_same_day_with_the_same_reading() {
    let here = input(&["2025-03-14", "48210", "10.5"], 720)
        .into_draft(test_id(2), crate::time::UnixMillis::from_millis(0));
    let odometer = Some(test_id(ODOMETER));
    let same =
        |cells: &[&str]| already_here(&input(cells, 720), std::slice::from_ref(&here), odometer);
    // Another time that day.
    assert!(already_here(
        &input(&["2025-03-14", "48210", "10.5"], 8 * 60),
        std::slice::from_ref(&here),
        odometer
    ));
    assert!(same(&["2025-03-14", "48210", "9"]));
    assert!(!same(&["2025-03-14", "48300", "10.5"]));
    assert!(!same(&["2025-03-15", "48210", "10.5"]));
    // Without a reading, the same amount.
    assert!(same(&["2025-03-14", "", "10.5"]));
    assert!(!same(&["2025-03-14", "", "9"]));
    // Without an odometer at all, the same amount.
    assert!(already_here(
        &input(&["2025-03-14", "1", "10.5"], 720),
        std::slice::from_ref(&here),
        None
    ));
}

#[test]
fn the_rows_not_imported_keep_their_values_and_say_why() {
    let troubles = [
        RowTrouble {
            row: 3,
            values: row(&["3/14/2025", "abc", "=cmd", "'+1"]),
            column: Some(1),
            problem: messages::FUEL_IMPORT_BAD_NUMBER,
        },
        RowTrouble {
            row: 9,
            values: row(&["", "10", "", "Joe's, downtown"]),
            column: Some(0),
            problem: messages::FUEL_IMPORT_NO_DATE,
        },
    ];
    let csv = not_imported_csv(
        &headings(&["Date", "Gallons", "Station", "Notes"]),
        &troubles,
        "Why not imported",
        |trouble| format!("Row {}: {}", trouble.row, trouble.problem.as_str()),
    );
    assert_eq!(
        csv,
        "\u{feff}Date,Gallons,Station,Notes,Why not imported\r\n\
         3/14/2025,abc,'=cmd,'+1,Row 3: fuel-import-bad-number\r\n\
         ,10,,\"Joe's, downtown\",Row 9: fuel-import-no-date\r\n"
    );
    // And it reads back as it was.
    let read_back = crate::csv_utils::read(&csv);
    assert_eq!(read_back[2][3], "Joe's, downtown");
}

#[test]
fn a_problem_goes_over_the_api_as_its_message_id() {
    let trouble = RowTrouble {
        row: 2,
        values: row(&["x"]),
        column: None,
        problem: messages::FUEL_IMPORT_NO_PLACE,
    };
    let json = serde_json::to_string(&trouble).unwrap();
    assert!(
        json.contains(r#""problem":"fuel-import-no-place""#),
        "{json}"
    );
    assert_eq!(serde_json::from_str::<RowTrouble>(&json).unwrap(), trouble);
    let unknown = json.replace("fuel-import-no-place", "no-such-message");
    assert!(serde_json::from_str::<RowTrouble>(&unknown).is_err());
}
