//! A vehicle's spreadsheet files (phaseplan-6.md 6f, #093): its fuel-ups, its jobs, and its
//! costs by year, as CSV ([`crate::csv_utils`]).
//!
//! - **What counts** is what the reports count: an event that has been corrected is left out
//!   and its correction is in instead; drafts are in. Rows are oldest first (years newest
//!   first, as Reports → Costs lists them).
//! - **Units** are the person's, named in the headings ("Odometer (mi)", "Fuel (gal)").
//! - **Money** is a plain number in its currency's decimals, beside a Currency column; no
//!   amount is converted.
//! - **Dates** are local, where the event happened: the date (`2026-12-13`), the time
//!   (`15:30`), and the time zone (`America/Chicago`).

use crate::api::EventView;
use crate::csv_utils::{Cell, Csv};
use crate::event::{Event, Part, Performer, Task};
use crate::fuel::{FillPart, FuelSummary, fuel_meter};
use crate::i18n::{MessageArg, MessageId, Translator, messages};
use crate::location::TimeZone;
use crate::meter::{EventKind, Meter, MeterDimension, MeterId, MeterUnit};
use crate::preferences::{CurrencyCode, DistanceUnit, EconomyUnit, Preferences, VolumeUnit};
use crate::quantity::{
    distance_value, economy_value, money_value, quantity_value, reading_value, unit_price,
    volume_value,
};

use super::{VehicleCosts, cost_per, distance_meter};

/// Which spreadsheet file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// A row per fill-up.
    FuelUps,
    /// A row per task of each maintenance or repair job.
    Jobs,
    /// A row per year (and per other currency in a year).
    Costs,
}

impl Sheet {
    /// Every sheet, in the menu's order.
    pub const ALL: [Self; 3] = [Self::FuelUps, Self::Jobs, Self::Costs];

    /// The word for it in the file's name.
    const fn file_word(self) -> MessageId {
        match self {
            Self::FuelUps => messages::CSV_FILE_FUEL_UPS,
            Self::Jobs => messages::CSV_FILE_JOBS,
            Self::Costs => messages::CSV_FILE_COSTS,
        }
    }
}

/// The file's name: the vehicle's, what it holds, and the date it was made, e.g.
/// "Test truck fuel-ups 2026-12-13.csv" (see [`crate::archive::file_name`]).
#[must_use]
pub fn file_name(vehicle: &str, sheet: Sheet, date: &str) -> String {
    let words = format!("{} {date}", tr(sheet.file_word()));
    crate::archive::named_file(vehicle, &words, "csv")
}

fn tr(id: MessageId) -> String {
    Translator::english().tr(id)
}

fn tr_unit(id: MessageId, unit: MessageId) -> String {
    Translator::english().tr_with(id, &[("unit", MessageArg::from(tr(unit)))])
}

/// The events that count, oldest first.
fn counting(events: &[EventView]) -> Vec<&EventView> {
    let mut counting: Vec<&EventView> = events
        .iter()
        .filter(|view| view.corrected_by.is_none())
        .collect();
    counting.sort_by_key(|view| view.event.dates.start);
    counting
}

/// `at` where `zone` says (UTC if the zone isn't known): date, time, and the zone's name.
fn when(at: crate::time::UnixMillis, zone: &TimeZone) -> [Cell; 3] {
    let (date, time, zone) = crate::dates::utc_to_local(at, zone).map_or_else(
        |_| {
            let utc = TimeZone::utc();
            let (date, time) = crate::dates::utc_to_local(at, &utc).unwrap_or_default();
            (date, time, utc)
        },
        |(date, time)| (date, time, zone.clone()),
    );
    [
        Cell::text(date),
        Cell::text(time),
        Cell::text(zone.as_str()),
    ]
}

/// The headings for [`when`].
fn when_headings() -> [String; 3] {
    [
        tr(messages::CSV_DATE),
        tr(messages::CSV_TIME),
        tr(messages::CSV_ZONE),
    ]
}

const fn distance_abbr(unit: DistanceUnit) -> MessageId {
    match unit {
        DistanceUnit::Miles => messages::UNIT_ABBR_MI,
        DistanceUnit::Kilometers => messages::UNIT_ABBR_KM,
    }
}

const fn volume_abbr(unit: VolumeUnit) -> MessageId {
    match unit {
        VolumeUnit::UsGallons => messages::UNIT_ABBR_GAL,
        VolumeUnit::ImperialGallons => messages::UNIT_ABBR_GAL_UK,
        VolumeUnit::Liters => messages::UNIT_ABBR_L,
    }
}

const fn economy_abbr(unit: EconomyUnit) -> MessageId {
    match unit {
        EconomyUnit::MpgUs => messages::UNIT_ABBR_MPG,
        EconomyUnit::MpgUk => messages::UNIT_ABBR_MPG_UK,
        EconomyUnit::KmPerLiter => messages::UNIT_ABBR_KM_PER_L,
        EconomyUnit::LitersPer100Km => messages::UNIT_ABBR_L_PER_100_KM,
    }
}

/// The meter a sheet's readings column shows: its heading, and each reading as a number.
struct ReadingColumn {
    meter: MeterId,
    dimension: MeterDimension,
    heading: String,
}

impl ReadingColumn {
    /// The column for `meter` (an odometer in the person's distance unit, or an hour meter).
    fn new((meter, dimension): (MeterId, MeterDimension), units: &Preferences) -> Self {
        let heading = match dimension {
            MeterDimension::Duration => tr_unit(messages::CSV_HOUR_METER, messages::UNIT_ABBR_H),
            MeterDimension::Distance | MeterDimension::Percentage => {
                tr_unit(messages::CSV_ODOMETER, distance_abbr(units.distance))
            }
        };
        Self {
            meter,
            dimension,
            heading,
        }
    }

    fn cell(&self, event: &Event, units: &Preferences) -> Cell {
        Cell::number_or_empty(event.reading(self.meter).map(|raw| match self.dimension {
            MeterDimension::Duration => reading_value(raw, MeterUnit::Hours, 1),
            MeterDimension::Distance | MeterDimension::Percentage => {
                distance_value(raw, units.distance)
            }
        }))
    }
}

fn yes_no(yes: bool) -> Cell {
    Cell::text(tr(if yes {
        messages::CSV_YES
    } else {
        messages::CSV_NO
    }))
}

/// An amount in its currency's decimals, or empty.
fn money(minor: Option<i64>, currency: CurrencyCode) -> Cell {
    Cell::number_or_empty(minor.map(|minor| money_value(minor, currency)))
}

/// Fuel-ups: a row per fill-up, with `fuel`'s economy figure on each fill that ends a
/// stretch.
#[must_use]
pub fn fuel_ups(
    events: &[EventView],
    meters: &[(MeterId, Meter)],
    fuel: Option<&FuelSummary>,
    units: &Preferences,
) -> Csv {
    let odometer = fuel_meter(meters)
        .map(|meter| ReadingColumn::new((meter, MeterDimension::Distance), units));
    let mut csv = Csv::new();
    let mut headings = when_headings().to_vec();
    headings.extend(odometer.as_ref().map(|column| column.heading.clone()));
    headings.extend([
        tr_unit(messages::CSV_FUEL, volume_abbr(units.volume)),
        tr(messages::CSV_COST),
        tr(messages::CSV_CURRENCY),
        tr_unit(messages::CSV_PRICE, volume_abbr(units.volume)),
        tr(messages::CSV_FULL),
        tr(messages::CSV_MISSED),
        tr(messages::CSV_HIGHWAY),
        tr(messages::CSV_TOWING),
        tr(messages::CSV_HAULING),
        tr_unit(messages::CSV_ECONOMY, economy_abbr(units.economy)),
        tr(messages::CSV_NOTES),
    ]);
    csv.headings(&headings);
    for view in counting(events) {
        let event = &view.event;
        let Some(fill) = &event.fuel else { continue };
        let economy = fuel
            .and_then(|summary| {
                let (_, part) = summary.parts.iter().find(|(id, _)| *id == view.id)?;
                match part {
                    FillPart::Ends { stretch } => summary.stretches.get(*stretch)?.economy(),
                    FillPart::BeforeFirstFull | FillPart::Starts | FillPart::Partial { .. } => None,
                }
            })
            .map(|economy| economy_value(economy, units.economy))
            .filter(|value| !value.is_empty());
        let mut row = when(event.dates.start, &event.dates.zone).to_vec();
        row.extend(odometer.as_ref().map(|column| column.cell(event, units)));
        row.extend([
            Cell::number(volume_value(fill.volume_ml, units.volume)),
            money(fill.cost_minor, fill.currency),
            Cell::text(fill.currency.as_str()),
            Cell::number_or_empty(
                fill.cost_minor
                    .and_then(|cost| unit_price(cost, fill.volume_ml, fill.currency, units.volume)),
            ),
            yes_no(fill.filled_full),
            yes_no(fill.missed_previous),
            Cell::number(fill.highway_pct.to_string()),
            Cell::number(fill.towing_pct.to_string()),
            Cell::number(fill.hauling_pct.to_string()),
            Cell::number_or_empty(economy),
            Cell::text(event.notes.as_str()),
        ]);
        csv.row(&row);
    }
    csv
}

/// Who did a job: the person or shop named, else who logged it.
fn done_by(view: &EventView) -> String {
    match &view.event.performed_by {
        Some(Performer::Named { name, .. }) => name.clone(),
        Some(Performer::User { .. }) | None => view.logged_by_name.clone(),
    }
}

/// A task's parts in one cell: "Oil filter (FL-500S) × 1; Engine oil × 5.5".
fn parts_text(parts: &[Part]) -> String {
    parts
        .iter()
        .map(|part| {
            let quantity = MessageArg::from(quantity_value(part.quantity_milli));
            let description = MessageArg::from(part.description.as_str());
            match &part.part_number {
                Some(number) => Translator::english().tr_with(
                    messages::CSV_PART_NUMBERED,
                    &[
                        ("description", description),
                        ("number", MessageArg::from(number.as_str())),
                        ("quantity", quantity),
                    ],
                ),
                None => Translator::english().tr_with(
                    messages::CSV_PART,
                    &[("description", description), ("quantity", quantity)],
                ),
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// A task's own cells: the task, its labor time and cost, its parts and their cost.
fn task_cells(task: Option<&Task>, currency: CurrencyCode) -> [Cell; 5] {
    let Some(task) = task else {
        return [
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
        ];
    };
    let parts_cost = (!task.parts.is_empty()).then(|| task.parts_cost_minor());
    [
        Cell::text(task.title.as_str()),
        Cell::number_or_empty(
            task.labor_seconds
                .map(|seconds| reading_value(seconds, MeterUnit::Hours, 2)),
        ),
        money(task.labor_cost_minor, currency),
        Cell::text(parts_text(&task.parts)),
        money(parts_cost, currency),
    ]
}

/// Jobs: a row per task of each maintenance or repair job (a job without tasks has one row).
#[must_use]
pub fn jobs(events: &[EventView], meters: &[(MeterId, Meter)], units: &Preferences) -> Csv {
    let reading = distance_meter(meters).map(|meter| ReadingColumn::new(meter, units));
    let mut csv = Csv::new();
    let mut headings = when_headings().to_vec();
    headings.extend(reading.as_ref().map(|column| column.heading.clone()));
    headings.extend([
        tr(messages::CSV_KIND),
        tr(messages::CSV_DONE_BY),
        tr(messages::CSV_TASK),
        tr_unit(messages::CSV_LABOR_TIME, messages::UNIT_ABBR_H),
        tr(messages::CSV_LABOR_COST),
        tr(messages::CSV_PARTS),
        tr(messages::CSV_PARTS_COST),
        tr(messages::CSV_CURRENCY),
    ]);
    csv.headings(&headings);
    for view in counting(events) {
        let event = &view.event;
        let Some(work) = &event.work else { continue };
        let kind = tr(match event.kind {
            EventKind::Repair => messages::EVENT_KIND_REPAIR,
            EventKind::Maintenance
            | EventKind::Fuel
            | EventKind::Reading
            | EventKind::Acquired
            | EventKind::SentOut
            | EventKind::Returned
            | EventKind::Disposed => messages::EVENT_KIND_MAINTENANCE,
        });
        let tasks: Vec<Option<&Task>> = if work.tasks.is_empty() {
            vec![None]
        } else {
            work.tasks.iter().map(Some).collect()
        };
        for task in tasks {
            let mut row = when(event.dates.start, &event.dates.zone).to_vec();
            row.extend(reading.as_ref().map(|column| column.cell(event, units)));
            row.push(Cell::text(kind.as_str()));
            row.push(Cell::text(done_by(view)));
            row.extend(task_cells(task, work.currency));
            row.push(Cell::text(work.currency.as_str()));
            csv.row(&row);
        }
    }
    csv
}

/// Costs: a row per year in the household's currency (newest first), as Reports → Costs, and
/// a row for each other currency in a year (without a distance, as nothing is converted).
#[must_use]
pub fn costs(costs: &VehicleCosts, units: &Preferences) -> Csv {
    let home = units.currency;
    let (distance_heading, per_heading) = match costs.dimension {
        Some(MeterDimension::Duration) => (
            tr_unit(messages::CSV_DISTANCE, messages::UNIT_ABBR_H),
            tr_unit(messages::CSV_COST_PER, messages::UNIT_ABBR_H),
        ),
        _ => (
            tr_unit(messages::CSV_DISTANCE, distance_abbr(units.distance)),
            tr_unit(messages::CSV_COST_PER, distance_abbr(units.distance)),
        ),
    };
    let mut csv = Csv::new();
    csv.headings(&[
        tr(messages::CSV_YEAR),
        tr(messages::REPORTS_FUEL),
        tr(messages::REPORTS_WORK),
        tr(messages::REPORTS_SEND_OUTS),
        tr(messages::REPORTS_TOTAL),
        tr(messages::CSV_CURRENCY),
        distance_heading,
        per_heading,
        tr(messages::REPORTS_RECORDS),
    ]);
    let amounts = |costs: &super::Costs, currency| {
        [costs.fuel, costs.work, costs.send_outs, costs.total()]
            .map(|minor| Cell::number(money_value(minor, currency)))
    };
    for year in &costs.years {
        let distance =
            year.distance
                .zip(costs.dimension)
                .map(|(stored, dimension)| match dimension {
                    MeterDimension::Duration => reading_value(stored, MeterUnit::Hours, 1),
                    MeterDimension::Distance | MeterDimension::Percentage => {
                        distance_value(stored, units.distance)
                    }
                });
        let per = costs.dimension.and_then(|dimension| {
            cost_per(year.home.total(), year.distance, dimension, units.distance)
        });
        let mut row = vec![Cell::number(year.year.to_string())];
        row.extend(amounts(&year.home, home));
        row.extend([
            Cell::text(home.as_str()),
            Cell::number_or_empty(distance),
            money(per, home),
            Cell::number(year.records.to_string()),
        ]);
        csv.row(&row);
        for (currency, other) in year.other.iter().filter(|(_, other)| !other.is_empty()) {
            let mut row = vec![Cell::number(year.year.to_string())];
            row.extend(amounts(other, *currency));
            row.extend([
                Cell::text(currency.as_str()),
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
            ]);
            csv.row(&row);
        }
    }
    csv
}

#[cfg(test)]
mod tests;
