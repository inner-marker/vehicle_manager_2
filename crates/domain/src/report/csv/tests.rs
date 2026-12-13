//! A truck's spreadsheet files: their headings in each unit, and their rows.

use super::super::tests::{MILE, ODOMETER, cad, fuel, job, meters, reading, usd};
use super::*;
use crate::event::Performer;
use crate::fuel::{Fill, summarize};
use crate::label::Label;
use crate::notes::Notes;
use crate::preferences::{DistanceUnit, EconomyUnit, VolumeUnit};
use crate::test_support::test_id;

/// The file's lines, without the byte-order mark.
fn lines(csv: &Csv) -> Vec<String> {
    csv.as_str()
        .trim_start_matches('\u{feff}')
        .split("\r\n")
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

fn us() -> Preferences {
    Preferences {
        distance: DistanceUnit::Miles,
        volume: VolumeUnit::UsGallons,
        economy: EconomyUnit::MpgUs,
        currency: usd(),
        ..Preferences::default()
    }
}

fn metric() -> Preferences {
    Preferences {
        distance: DistanceUnit::Kilometers,
        volume: VolumeUnit::Liters,
        economy: EconomyUnit::LitersPer100Km,
        currency: cad(),
        ..Preferences::default()
    }
}

/// The fuel summary of `events`, as the server works it out.
fn summary(events: &[EventView]) -> FuelSummary {
    let fills: Vec<Fill> = events
        .iter()
        .filter_map(|view| Fill::of(view.id, &view.event, Some(test_id(ODOMETER))))
        .collect();
    summarize(&fills, crate::time::UnixMillis::EPOCH)
}

#[test]
fn a_file_name_says_the_vehicle_what_and_when() {
    assert_eq!(
        file_name("Test truck", Sheet::FuelUps, "2026-12-13"),
        "Test truck fuel-ups 2026-12-13.csv"
    );
    assert_eq!(
        file_name("A/B: truck", Sheet::Jobs, "2026-12-13"),
        "A-B- truck jobs 2026-12-13.csv"
    );
    assert_eq!(
        file_name("", Sheet::Costs, "2026-12-13"),
        "Vehicle costs 2026-12-13.csv"
    );
}

#[test]
fn fuel_ups_in_miles_and_gallons_with_each_stretchs_economy() {
    let mut second = fuel(2, "2025-02-10", 10_300, 45, usd());
    second.event.notes = Notes::parse("Cheap, \"top tier\" station").unwrap();
    let events = [
        fuel(1, "2025-01-10", 10_000, 60, usd()),
        second,
        reading(3, "2025-02-20", 10_400),
    ];
    let csv = fuel_ups(&events, &meters(), Some(&summary(&events)), &us());
    let lines = lines(&csv);
    assert_eq!(
        lines[0],
        "Date,Time,Time zone,Odometer (mi),Fuel (gal),Cost,Currency,Price per gal,Full tank,\
         Missed a fill-up before,Highway (%),Towing (%),Hauling (%),Economy (mpg),Notes"
    );
    assert_eq!(lines.len(), 3, "a row per fill-up, readings left out");
    let odometer = distance_value(10_000 * MILE, DistanceUnit::Miles);
    assert_eq!(
        lines[1],
        format!(
            "2025-01-10,12:00,America/New_York,{odometer},13.209,60.00,USD,4.542,Yes,No,50,0,0,,"
        ),
        "the first full fill measures nothing yet"
    );
    let economy = summary(&events).stretches[0].economy().unwrap();
    assert!(lines[2].starts_with("2025-02-10,12:00,America/New_York,"));
    assert!(
        lines[2].ends_with(&format!(
            ",{},\"Cheap, \"\"top tier\"\" station\"",
            economy_value(economy, EconomyUnit::MpgUs)
        )),
        "{}",
        lines[2]
    );
}

#[test]
fn fuel_ups_in_kilometers_and_liters() {
    let events = [fuel(1, "2025-01-10", 10_000, 60, usd())];
    let lines = lines(&fuel_ups(&events, &meters(), None, &metric()));
    assert!(lines[0].starts_with("Date,Time,Time zone,Odometer (km),Fuel (L),"));
    assert!(lines[0].contains("Price per L,"));
    assert!(lines[0].contains("Economy (L/100 km),"));
    assert!(
        lines[1].starts_with("2025-01-10,12:00,America/New_York,16090.0,50.00,60.00,USD,1.200,"),
        "{}",
        lines[1]
    );
}

#[test]
fn a_corrected_fuel_up_is_left_out_for_its_correction() {
    let mut wrong = fuel(1, "2025-01-10", 10_000, 600, usd());
    wrong.corrected_by = Some(test_id(2));
    let events = [wrong, fuel(2, "2025-01-10", 10_000, 60, usd())];
    let lines = lines(&fuel_ups(&events, &meters(), None, &us()));
    assert_eq!(lines.len(), 2);
    assert!(lines[1].contains(",60.00,USD,"));
}

#[test]
fn jobs_have_a_row_per_task_with_the_parts_in_one_cell() {
    let mut visit = job(1, "2025-03-01", 11_000, 40, 50);
    if let Some(work) = visit.event.work.as_mut() {
        let task = &mut work.tasks[0];
        task.labor_seconds = Some(5_400);
        task.parts[0].part_number = Some("FL-500S".into());
        task.parts.push(Part {
            description: "Engine oil, 5W-30".into(),
            part_number: None,
            quantity_milli: 5_500,
            unit_price_minor: Some(800),
            spec: None,
        });
        let mut second = task.clone();
        second.title = Label::parse("=Wipers").unwrap();
        second.parts.clear();
        second.labor_seconds = None;
        second.labor_cost_minor = None;
        work.tasks.push(second);
    }
    visit.event.performed_by = Some(Performer::Named {
        name: "Test Garage".into(),
        contact: None,
    });
    let mut repair = job(2, "2025-04-01", 11_500, 0, 0);
    repair.event.kind = EventKind::Repair;
    if let Some(work) = repair.event.work.as_mut() {
        work.tasks.clear();
    }
    let lines = lines(&jobs(&[visit, repair], &meters(), &us()));
    assert_eq!(
        lines[0],
        "Date,Time,Time zone,Odometer (mi),Kind,Done by,Task,Labor (h),Labor cost,Parts,\
         Parts cost,Currency"
    );
    let odometer = distance_value(11_000 * MILE, DistanceUnit::Miles);
    assert_eq!(
        lines[1],
        format!(
            "2025-03-01,12:00,America/New_York,{odometer},Maintenance,Test Garage,Oil change,1.50,\
             50.00,\"Oil (FL-500S) × 1; Engine oil, 5W-30 × 5.5\",84.00,USD"
        )
    );
    assert!(
        lines[2].ends_with(",Maintenance,Test Garage,'=Wipers,,,,,USD"),
        "a task that starts like a formula stays text: {}",
        lines[2]
    );
    assert!(
        lines[3].ends_with(",Repair,jordan,,,,,,USD"),
        "a job without tasks has a row, done by whoever logged it: {}",
        lines[3]
    );
}

#[test]
fn costs_by_year_with_other_currencies_on_their_own_rows() {
    let events = [
        reading(1, "2024-12-30", 9_000),
        fuel(2, "2025-01-10", 10_000, 60, usd()),
        job(3, "2025-03-01", 11_000, 40, 50),
        fuel(4, "2025-07-04", 12_000, 70, cad()),
        fuel(5, "2025-12-31", 15_000, 80, usd()),
    ];
    let costs = super::super::vehicle_costs(&events, &meters(), usd());
    let lines = lines(&super::costs(&costs, &us()));
    assert_eq!(
        lines[0],
        "Year,Fuel,Maintenance & repairs,Send-outs,Total,Currency,Distance (mi),\
         Cost per mi,Records"
    );
    let distance = distance_value(6_000 * MILE, DistanceUnit::Miles);
    let per = money_value(
        cost_per(
            23_000,
            Some(6_000 * MILE),
            MeterDimension::Distance,
            DistanceUnit::Miles,
        )
        .unwrap(),
        usd(),
    );
    assert_eq!(
        lines[1],
        format!("2025,140.00,90.00,0.00,230.00,USD,{distance},{per},4")
    );
    assert_eq!(lines[2], "2025,70.00,0.00,0.00,70.00,CAD,,,");
    assert_eq!(lines[3], "2024,0.00,0.00,0.00,0.00,USD,,,1");
}

#[test]
fn costs_in_kilometers_name_kilometers() {
    let events = [fuel(1, "2025-01-10", 10_000, 60, usd())];
    let costs = super::super::vehicle_costs(&events, &meters(), cad());
    let lines = lines(&super::costs(&costs, &metric()));
    assert!(lines[0].contains(",Distance (km),Cost per km,"));
    assert_eq!(lines[1], "2025,0.00,0.00,0.00,0.00,CAD,,,1");
    assert_eq!(lines[2], "2025,60.00,0.00,0.00,60.00,USD,,,");
}
