//! A truck's costs and distance by year, test-first.

use super::*;
use crate::custom_field::FieldKey;
use crate::dates::EventDates;
use crate::event::{
    Event, EventLocation, EventSource, EventStatus, FuelDetails, Part, Reading, ReadingSet, Task,
    WorkDetails,
};
use crate::label::Label;
use crate::lifecycle::{Acquisition, Disposal, DisposalMethod, Return};
use crate::location::LocationSource;
use crate::meter::{MeterDirection, MeterUnit};
use crate::notes::Notes;
use crate::test_support::test_id;

pub(super) const TRUCK: u32 = 1;
pub(super) const ODOMETER: u32 = 10;
pub(super) const HOURS: u32 = 11;
const TRIP: u32 = 12;
pub(super) const MILE: i64 = 1_609;

pub(super) fn usd() -> CurrencyCode {
    CurrencyCode::USD
}

pub(super) fn cad() -> CurrencyCode {
    CurrencyCode::parse("CAD").unwrap()
}

pub(super) fn meter(name: &str, dimension: MeterDimension, unit: MeterUnit) -> Meter {
    Meter {
        asset: test_id(TRUCK),
        name: Label::parse(name).unwrap(),
        dimension,
        unit,
        precision: 0,
        description: None,
        required_for: vec![],
        direction: MeterDirection::Up,
        reset_to: None,
        key: FieldKey::parse(&name.to_lowercase().replace(' ', "-")).unwrap(),
        formula: None,
    }
}

/// A trip meter (resettable), an hour meter, and the odometer fuel-ups require.
pub(super) fn meters() -> Vec<(MeterId, Meter)> {
    vec![
        (
            test_id(TRIP),
            Meter {
                reset_to: Some(0),
                ..meter("Trip", MeterDimension::Distance, MeterUnit::Miles)
            },
        ),
        (
            test_id(HOURS),
            meter("Engine hours", MeterDimension::Duration, MeterUnit::Hours),
        ),
        (
            test_id(ODOMETER),
            Meter {
                required_for: vec![EventKind::Fuel],
                ..meter("Odometer", MeterDimension::Distance, MeterUnit::Miles)
            },
        ),
    ]
}

/// Midday on `date` (`2025-03-01`) in New York.
pub(super) fn on(date: &str) -> UnixMillis {
    crate::dates::local_to_utc(date, "12:00", &zone()).unwrap()
}

pub(super) fn zone() -> TimeZone {
    TimeZone::parse("America/New_York").unwrap()
}

/// A reading on `date`, at `odometer` miles.
pub(super) fn reading(id: u32, date: &str, odometer: i64) -> EventView {
    let at = on(date);
    EventView {
        id: test_id(id),
        event: Event {
            asset: test_id(TRUCK),
            kind: EventKind::Reading,
            dates: EventDates::new(at, None, zone()).unwrap(),
            location: EventLocation {
                place: None,
                coordinates: None,
                accuracy_m: None,
                fix_time: None,
                source: LocationSource::Manual,
                place_name: None,
                saved_place: None,
                geocoder_version: None,
                missing_reason: None,
            },
            readings: vec![Reading {
                meter: test_id(ODOMETER),
                value: odometer * MILE,
                reset: false,
            }],
            skipped: vec![],
            fields: vec![],
            notes: Notes::default(),
            source: EventSource::Typed,
            logged_by: test_id(100),
            performed_by: None,
            fuel: None,
            work: None,
            lifecycle: None,
            reading_override: None,
            status: EventStatus::Finalized,
            last_edited_at: at,
            received_at: at,
            finalized: None,
            corrects: None,
            correction_reason: None,
        },
        corrected_by: None,
        may_change: false,
        may_correct: false,
        logged_by_name: "jordan".into(),
        finalized_by_name: None,
        calculated: vec![],
    }
}

/// A fuel-up costing `dollars` in `currency`.
pub(super) fn fuel(
    id: u32,
    date: &str,
    odometer: i64,
    dollars: i64,
    currency: CurrencyCode,
) -> EventView {
    let mut view = reading(id, date, odometer);
    view.event.kind = EventKind::Fuel;
    view.event.fuel = Some(FuelDetails {
        volume_ml: 50_000,
        cost_minor: Some(dollars * 100),
        currency,
        filled_full: true,
        missed_previous: false,
        highway_pct: 50,
        towing_pct: 0,
        hauling_pct: 0,
        towed: vec![],
        reported_economy: None,
    });
    view
}

/// A job: `parts` dollars of parts and `labor` dollars of labor.
pub(super) fn job(id: u32, date: &str, odometer: i64, parts: i64, labor: i64) -> EventView {
    let mut view = reading(id, date, odometer);
    view.event.kind = EventKind::Maintenance;
    view.event.work = Some(WorkDetails {
        tasks: vec![Task {
            title: Label::parse("Oil change").unwrap(),
            requirement: None,
            notes: Notes::default(),
            parts: vec![Part {
                description: "Oil".into(),
                part_number: None,
                quantity_milli: 1_000,
                unit_price_minor: Some(parts * 100),
                spec: None,
            }],
            labor_seconds: None,
            labor_cost_minor: Some(labor * 100),
            resets_from: ReadingSet::Start,
            next_due: None,
        }],
        end_readings: vec![],
        dispositions: vec![],
        currency: usd(),
        complaint: None,
        cause: None,
    });
    view
}

fn lifecycle(id: u32, date: &str, details: LifecycleDetails) -> EventView {
    let mut view = reading(id, date, 0);
    view.event.readings.clear();
    view.event.kind = details.kind();
    view.event.lifecycle = Some(details);
    view
}

fn money(dollars: i64) -> Money {
    Money {
        minor: dollars * 100,
        currency: usd(),
    }
}

#[test]
fn costs_by_year_and_category_with_other_currencies_apart() {
    let events = [
        reading(1, "2024-12-30", 9_000),
        fuel(2, "2025-01-10", 10_000, 60, usd()),
        job(3, "2025-03-01", 11_000, 40, 50),
        fuel(4, "2025-07-04", 12_000, 70, cad()),
        lifecycle(
            5,
            "2025-08-01",
            LifecycleDetails::Returned(Return {
                sent_out: test_id(99),
                cost: Some(money(300)),
            }),
        ),
        fuel(6, "2025-12-31", 15_000, 80, usd()),
        fuel(7, "2026-02-01", 16_000, 65, usd()),
    ];
    let costs = vehicle_costs(&events, &meters(), usd());
    assert_eq!(
        costs.years.iter().map(|year| year.year).collect::<Vec<_>>(),
        [2026, 2025, 2024],
        "newest first"
    );
    let year = costs.year(2025).unwrap();
    assert_eq!(
        year.home,
        Costs {
            fuel: 14_000,
            work: 9_000,
            send_outs: 30_000
        }
    );
    assert_eq!(year.home.total(), 53_000);
    assert_eq!(
        year.other,
        [(
            cad(),
            Costs {
                fuel: 7_000,
                ..Costs::default()
            }
        )],
        "never converted"
    );
    assert_eq!(year.records, 5);
    // 2025: the last reading (15,000) less the last one before the year (9,000).
    assert_eq!(year.distance, Some(6_000 * MILE));
    // 2024: one reading alone, nothing to compare it with.
    assert_eq!(costs.year(2024).unwrap().distance, None);
    assert_eq!(costs.year(2026).unwrap().distance, Some(1_000 * MILE));
    assert_eq!(costs.dimension, Some(MeterDimension::Distance));
}

#[test]
fn the_year_is_where_it_happened() {
    // 11:30 pm on 31 Dec in New York is already 2026 in UTC.
    let mut late = fuel(1, "2025-12-31", 1_000, 50, usd());
    late.event.dates = EventDates::new(
        crate::dates::local_to_utc("2025-12-31", "23:30", &zone()).unwrap(),
        None,
        zone(),
    )
    .unwrap();
    let costs = vehicle_costs(&[late], &meters(), usd());
    assert_eq!(costs.years[0].year, 2025);
}

#[test]
fn a_corrected_event_is_left_out_and_its_correction_counts() {
    let mut wrong = fuel(1, "2025-05-01", 1_000, 500, usd());
    wrong.corrected_by = Some(test_id(2));
    let mut right = fuel(2, "2025-05-01", 1_000, 50, usd());
    right.event.corrects = Some(test_id(1));
    let costs = vehicle_costs(&[wrong, right], &meters(), usd());
    assert_eq!(costs.years[0].home.fuel, 5_000);
    assert_eq!(costs.years[0].records, 1);
}

#[test]
fn the_first_year_with_readings_counts_from_its_first() {
    let events = [
        fuel(1, "2025-02-01", 1_000, 10, usd()),
        fuel(2, "2025-09-01", 4_500, 10, usd()),
    ];
    let costs = vehicle_costs(&events, &meters(), usd());
    assert_eq!(costs.years[0].distance, Some(3_500 * MILE));
    assert_eq!(costs.ownership.distance, Some(3_500 * MILE));
}

#[test]
fn ownership_has_the_prices_apart_and_running_costs_since() {
    let events = [
        lifecycle(
            1,
            "2019-06-12",
            LifecycleDetails::Acquired(Acquisition {
                from: None,
                price: Some(money(18_500)),
            }),
        ),
        fuel(2, "2024-01-01", 70_000, 100, usd()),
        job(3, "2025-01-01", 74_000, 20, 30),
        fuel(4, "2025-06-01", 78_400, 100, cad()),
        lifecycle(
            5,
            "2026-01-05",
            LifecycleDetails::Disposed(Disposal {
                method: DisposalMethod::Sold,
                to: None,
                price: Some(money(9_000)),
                withdrawn: false,
            }),
        ),
    ];
    let costs = vehicle_costs(&events, &meters(), usd());
    let ownership = &costs.ownership;
    assert_eq!(
        ownership.bought,
        Some((on("2019-06-12"), Some(money(18_500))))
    );
    assert_eq!(ownership.sold, Some((on("2026-01-05"), Some(money(9_000)))));
    assert_eq!(
        ownership.running.total(),
        15_000,
        "fuel and work, never the prices, and only in the home currency"
    );
    assert_eq!(ownership.distance, Some(8_400 * MILE));
    // Sold, and its costs still count in the years it had them.
    assert!(costs.year(2025).is_some());
}

#[test]
fn a_withdrawn_sale_isnt_a_sale() {
    let events = [lifecycle(
        1,
        "2026-01-05",
        LifecycleDetails::Disposed(Disposal {
            method: DisposalMethod::Sold,
            to: None,
            price: Some(money(9_000)),
            withdrawn: true,
        }),
    )];
    assert_eq!(
        vehicle_costs(&events, &meters(), usd()).ownership.sold,
        None
    );
}

#[test]
fn an_hour_meter_when_there_is_no_odometer_and_never_a_resettable_one() {
    let all = meters();
    assert_eq!(
        distance_meter(&all),
        Some((test_id(ODOMETER), MeterDimension::Distance))
    );
    let no_odometer: Vec<_> = all
        .iter()
        .filter(|(id, _)| *id != test_id(ODOMETER))
        .cloned()
        .collect();
    assert_eq!(
        distance_meter(&no_odometer),
        Some((test_id(HOURS), MeterDimension::Duration)),
        "the trip meter can be reset, so it's never used"
    );
    assert_eq!(distance_meter(&[]), None);
    let costs = vehicle_costs(&[fuel(1, "2025-01-01", 1, 10, usd())], &[], usd());
    assert_eq!((costs.dimension, costs.years[0].distance), (None, None));
}

#[test]
fn cost_per_mile_kilometer_and_hour() {
    let distance = Some(10_000 * MILE);
    assert_eq!(
        cost_per(
            310_000,
            distance,
            MeterDimension::Distance,
            DistanceUnit::Miles
        ),
        Some(31),
        "$3,100 over 10,000 mi: 31¢ a mile"
    );
    assert_eq!(
        cost_per(
            310_000,
            distance,
            MeterDimension::Distance,
            DistanceUnit::Kilometers
        ),
        Some(19)
    );
    assert_eq!(
        cost_per(
            24_000,
            Some(212 * 3_600),
            MeterDimension::Duration,
            DistanceUnit::Miles
        ),
        Some(113),
        "$240 over 212 hours"
    );
    assert_eq!(
        cost_per(100, None, MeterDimension::Distance, DistanceUnit::Miles),
        None
    );
    assert_eq!(
        cost_per(100, Some(0), MeterDimension::Distance, DistanceUnit::Miles),
        None
    );
}

#[test]
fn stored_events_leave_out_what_a_correction_replaces() {
    let wrong = fuel(1, "2025-05-01", 1_000, 500, usd());
    let mut right = fuel(2, "2025-05-01", 1_000, 50, usd());
    right.event.corrects = Some(test_id(1));
    let stored = [(wrong.id, wrong.event), (right.id, right.event)];
    let costs = vehicle_costs_of_events(&stored, &meters(), usd());
    assert_eq!(costs.years[0].home.fuel, 5_000);
    assert_eq!(costs.years[0].records, 1);
}

#[test]
fn household_totals_add_the_home_currency_and_list_others_apart() {
    let truck = vehicle_costs(
        &[
            fuel(1, "2026-01-10", 1_000, 60, usd()),
            fuel(2, "2026-02-10", 1_300, 20, cad()),
        ],
        &meters(),
        usd(),
    );
    let car = vehicle_costs(&[job(3, "2026-03-01", 500, 40, 50)], &meters(), usd());
    let row = |name: &str, costs: &VehicleCosts| VehicleYear {
        asset: test_id(TRUCK),
        name: name.to_owned(),
        archived: false,
        dimension: costs.dimension,
        costs: costs.year(2026).cloned().unwrap(),
    };
    let report = HouseholdCosts {
        year: 2026,
        years: vec![2026],
        currency: usd(),
        vehicles: vec![row("Test truck", &truck), row("Family car", &car)],
    };
    assert_eq!(
        report.total(),
        Costs {
            fuel: 6_000,
            work: 9_000,
            send_outs: 0
        }
    );
    assert_eq!(
        report.other(),
        [(
            "Test truck",
            cad(),
            Costs {
                fuel: 2_000,
                ..Costs::default()
            }
        )]
    );
    assert!(report.vehicles[0].costs.has_costs());
    assert!(!YearCosts::empty(2026).has_costs());
}

#[test]
fn price_per_unit_in_each_volume_unit() {
    // $40.00 for 10 US gallons (37,854 mL): $4.00 a gallon.
    let fill = FillCost {
        at: on("2026-01-10"),
        cost_minor: 4_000,
        volume_ml: 37_854,
    };
    let near = |got: Option<f64>, want: f64| (got.unwrap() - want).abs() < 0.001;
    assert!(near(fill.price(usd(), VolumeUnit::UsGallons), 4.0));
    assert!(near(fill.price(usd(), VolumeUnit::Liters), 40.0 / 37.854));
    assert!(near(
        fill.price(usd(), VolumeUnit::ImperialGallons),
        4.0 * 1.200_95
    ));
    let empty = FillCost {
        volume_ml: 0,
        ..fill
    };
    assert_eq!(empty.price(usd(), VolumeUnit::UsGallons), None);
}

#[test]
fn fuel_trends_have_every_month_and_leave_other_currencies_apart() {
    let mut wrong = fuel(4, "2026-03-20", 1_200, 900, usd());
    wrong.corrected_by = Some(test_id(5));
    let events = [
        fuel(1, "2025-06-01", 500, 99, usd()),
        fuel(2, "2026-01-10", 1_000, 60, usd()),
        fuel(3, "2026-03-05", 1_100, 40, usd()),
        wrong,
        fuel(5, "2026-03-20", 1_200, 50, usd()),
        fuel(6, "2026-03-25", 1_300, 70, cad()),
    ];
    let trends = fuel_trends(
        &events,
        Some(on("2026-01-01")),
        on("2026-04-15"),
        &zone(),
        usd(),
    );
    assert_eq!(trends.fills.len(), 3, "the period's fills in dollars");
    assert_eq!(
        trends.other_currency, 1,
        "the CA$ fill is left out, and counted"
    );
    assert_eq!(
        trends
            .months
            .iter()
            .map(|month| (month.month, month.cost_minor, month.fills))
            .collect::<Vec<_>>(),
        [(1, 6_000, 1), (2, 0, 0), (3, 9_000, 2), (4, 0, 0)],
        "February and April had no fill-ups"
    );
    assert_eq!(trends.months[2].volume_ml, 100_000);
    // $150 over 150 L: $1 a liter.
    let average = trends.average_price(usd(), VolumeUnit::Liters).unwrap();
    assert!((average - 1.0).abs() < 1e-9);

    let all = fuel_trends(&events, None, on("2026-04-15"), &zone(), usd());
    assert_eq!(
        all.months.first().map(|month| (month.year, month.month)),
        Some((2025, 6))
    );
    assert_eq!(all.months.len(), 11, "June 2025 to April 2026");
    assert!(
        fuel_trends(&[], None, on("2026-04-15"), &zone(), usd())
            .months
            .is_empty()
    );
}

#[test]
fn the_service_history_lists_work_and_lifecycle_and_fuel_only_if_asked() {
    let mut wrong = job(3, "2026-02-01", 1_100, 999, 0);
    wrong.corrected_by = Some(test_id(4));
    let events = [
        reading(1, "2026-01-05", 1_000),
        fuel(2, "2026-01-10", 1_050, 60, usd()),
        wrong,
        job(4, "2026-02-01", 1_100, 40, 50),
        lifecycle(
            5,
            "2026-03-01",
            LifecycleDetails::Returned(Return {
                sent_out: test_id(99),
                cost: Some(money(300)),
            }),
        ),
        job(6, "2025-06-01", 500, 10, 0),
        fuel(7, "2026-03-10", 1_200, 30, cad()),
    ];
    let ids = |listed: &[&EventView]| listed.iter().map(|view| view.id).collect::<Vec<_>>();
    let all = service_history(&events, None, None, false);
    assert_eq!(
        ids(&all),
        [test_id(6), test_id(4), test_id(5)],
        "oldest first; no readings or fuel-ups; the correction instead of what it corrects"
    );
    let year = service_history(
        &events,
        Some(on("2026-01-01")),
        Some(on("2026-12-31")),
        true,
    );
    assert_eq!(
        ids(&year),
        [test_id(2), test_id(4), test_id(5), test_id(7)],
        "2026 only, with fuel-ups"
    );
    let (home, other) = history_totals(&year, usd());
    assert_eq!(
        home,
        Costs {
            fuel: 6_000,
            work: 9_000,
            send_outs: 30_000
        }
    );
    assert_eq!(
        other,
        [(
            cad(),
            Costs {
                fuel: 3_000,
                ..Costs::default()
            }
        )]
    );
    let (none, _) = history_totals(&all[..1], usd());
    assert_eq!(none.work, 1_000);
}
