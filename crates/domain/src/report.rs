//! Reports (Phase 6 milestone 5; decision #092): a vehicle's running costs by year, its distance
//! and cost per mile, and what owning it cost.
//!
//! - **Running costs** are fuel (a fuel-up's cost), maintenance and repairs (a job's parts and
//!   labor), and send-outs (a return's cost) ([`CostCategory`]). Purchase and sale prices
//!   aren't running costs: they're [`Ownership`].
//! - **Only what counts:** an event that has been corrected is left out, and its correction
//!   counts instead; drafts count (they're records too). Deleted drafts are never in the list.
//! - **Currencies are never converted:** amounts in the household's currency are added up, and
//!   each other currency has its own totals ([`YearCosts::other`]).
//! - **A year** is the event's local year, where it happened.
//! - **Distance** comes from the vehicle's main meter ([`distance_meter`]): the main odometer,
//!   or an hour meter for a vehicle without one. A year's distance is its last reading less
//!   the last one before the year (or, in the first year with readings, its first). Without
//!   two readings to compare, there's no distance, and no cost per mile, rather than a guess.
//!
//! Amounts are in their currency's minor units; distances in the meter's stored unit (meters,
//! or seconds for hours).

use serde::{Deserialize, Serialize};

pub mod csv;

use crate::api::EventView;
use crate::asset::AssetId;
use crate::event::{Event, EventId};
use crate::lifecycle::{LifecycleDetails, Money};
use crate::location::TimeZone;
use crate::meter::{EventKind, Meter, MeterDimension, MeterId};
use crate::preferences::{CurrencyCode, DistanceUnit, VolumeUnit};
use crate::time::UnixMillis;

/// What a running cost was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CostCategory {
    /// Fuel-ups.
    Fuel,
    /// Maintenance and repairs: parts and labor.
    Work,
    /// What send-outs cost, on their return.
    SendOut,
}

/// Running costs in one currency, by category, in minor units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Costs {
    /// Fuel.
    pub fuel: i64,
    /// Maintenance and repairs.
    pub work: i64,
    /// Send-outs.
    pub send_outs: i64,
}

impl Costs {
    /// All three together.
    #[must_use]
    pub const fn total(&self) -> i64 {
        self.fuel + self.work + self.send_outs
    }

    /// Whether there's nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.fuel == 0 && self.work == 0 && self.send_outs == 0
    }

    fn add(&mut self, category: CostCategory, minor: i64) {
        match category {
            CostCategory::Fuel => self.fuel += minor,
            CostCategory::Work => self.work += minor,
            CostCategory::SendOut => self.send_outs += minor,
        }
    }

    fn plus(mut self, other: &Self) -> Self {
        self.fuel += other.fuel;
        self.work += other.work;
        self.send_outs += other.send_outs;
        self
    }
}

/// One year of a vehicle's running costs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearCosts {
    /// The year (local, where each event happened).
    pub year: i32,
    /// In the household's currency.
    pub home: Costs,
    /// In other currencies, each on its own (by currency code).
    pub other: Vec<(CurrencyCode, Costs)>,
    /// The distance (or hours) in the year, in the meter's stored unit, if it can be worked out.
    pub distance: Option<i64>,
    /// How many records it has (every kind that counts).
    pub records: u32,
}

/// What owning the vehicle cost: bought for, sold for, and running costs since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ownership {
    /// When it was acquired, and for how much, if recorded.
    pub bought: Option<(UnixMillis, Option<Money>)>,
    /// When it was disposed of, and what it brought in, if it has been.
    pub sold: Option<(UnixMillis, Option<Money>)>,
    /// Every year's running costs in the household's currency.
    pub running: Costs,
    /// The distance (or hours) over every reading, if there are two.
    pub distance: Option<i64>,
}

/// A vehicle's costs: by year (newest first) and over its ownership.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleCosts {
    /// What its distance is measured in, if it has a meter for it.
    pub dimension: Option<MeterDimension>,
    /// Years with costs or records, newest first.
    pub years: Vec<YearCosts>,
    /// Over its ownership.
    pub ownership: Ownership,
}

impl VehicleCosts {
    /// The year `year`'s costs, if it has any.
    #[must_use]
    pub fn year(&self, year: i32) -> Option<&YearCosts> {
        self.years.iter().find(|each| each.year == year)
    }
}

/// The meter a vehicle's distance is measured on: its main odometer (the distance meter
/// fuel-ups require, else its first typed one), else its first typed hour meter. Never a meter
/// worked out from others, or one that can be reset (its readings start over).
#[must_use]
pub fn distance_meter(meters: &[(MeterId, Meter)]) -> Option<(MeterId, MeterDimension)> {
    let usable = |meter: &Meter, dimension| {
        meter.dimension == dimension && !meter.derived() && !meter.resettable()
    };
    let pick = |dimension| {
        meters
            .iter()
            .filter(|(_, meter)| usable(meter, dimension))
            .find(|(_, meter)| meter.required_for.contains(&EventKind::Fuel))
            .or_else(|| meters.iter().find(|(_, meter)| usable(meter, dimension)))
            .map(|(id, _)| (*id, dimension))
    };
    pick(MeterDimension::Distance).or_else(|| pick(MeterDimension::Duration))
}

/// The local year `at` falls in, where it happened (UTC if the zone isn't known).
#[must_use]
pub fn local_year(at: UnixMillis, zone: &TimeZone) -> i32 {
    let local = crate::dates::utc_to_local(at, zone).or_else(|_| {
        TimeZone::parse("UTC")
            .map_err(|_| crate::dates::DateError::OutOfRange)
            .and_then(|utc| crate::dates::utc_to_local(at, &utc))
    });
    local
        .ok()
        .and_then(|(date, _)| date.get(..4).and_then(|year| year.parse().ok()))
        .unwrap_or(1970)
}

/// An event's running cost, if it has one: what for, how much, and in what.
fn running_cost(event: &Event) -> Option<(CostCategory, i64, CurrencyCode)> {
    if let Some(fuel) = &event.fuel {
        return fuel
            .cost_minor
            .map(|minor| (CostCategory::Fuel, minor, fuel.currency));
    }
    if let Some(work) = &event.work {
        let minor = work.total_cost_minor();
        return (minor != 0).then_some((CostCategory::Work, minor, work.currency));
    }
    match &event.lifecycle {
        Some(LifecycleDetails::Returned(back)) => back
            .cost
            .map(|cost| (CostCategory::SendOut, cost.minor, cost.currency)),
        _ => None,
    }
}

/// A vehicle's costs from its `events` (all of them, as the server lists them) and `meters`,
/// with `home` as the household's currency.
#[must_use]
pub fn vehicle_costs(
    events: &[EventView],
    meters: &[(MeterId, Meter)],
    home: CurrencyCode,
) -> VehicleCosts {
    costs_of(
        events
            .iter()
            .filter(|view| view.corrected_by.is_none())
            .map(|view| &view.event)
            .collect(),
        meters,
        home,
    )
}

/// A vehicle's costs from its stored `events` (as the database lists them: an event that
/// another one corrects is left out), for the server's reports.
#[must_use]
pub fn vehicle_costs_of_events(
    events: &[(EventId, Event)],
    meters: &[(MeterId, Meter)],
    home: CurrencyCode,
) -> VehicleCosts {
    let corrected: Vec<EventId> = events
        .iter()
        .filter_map(|(_, event)| event.corrects)
        .collect();
    costs_of(
        events
            .iter()
            .filter(|(id, _)| !corrected.contains(id))
            .map(|(_, event)| event)
            .collect(),
        meters,
        home,
    )
}

fn costs_of(
    mut counting: Vec<&Event>,
    meters: &[(MeterId, Meter)],
    home: CurrencyCode,
) -> VehicleCosts {
    counting.sort_by_key(|event| event.dates.start);
    let meter = distance_meter(meters);
    let mut years: Vec<YearCosts> = Vec::new();
    for event in &counting {
        let year = local_year(event.dates.start, &event.dates.zone);
        let index = years
            .iter()
            .position(|each| each.year == year)
            .unwrap_or_else(|| {
                years.push(YearCosts {
                    year,
                    home: Costs::default(),
                    other: Vec::new(),
                    distance: None,
                    records: 0,
                });
                years.len() - 1
            });
        let entry = &mut years[index];
        entry.records += 1;
        if let Some((category, minor, currency)) = running_cost(event) {
            if currency == home {
                entry.home.add(category, minor);
            } else if let Some((_, costs)) =
                entry.other.iter_mut().find(|(code, _)| *code == currency)
            {
                costs.add(category, minor);
            } else {
                let mut costs = Costs::default();
                costs.add(category, minor);
                entry.other.push((currency, costs));
            }
        }
    }
    let readings: Vec<(i32, i64)> = meter
        .map(|(id, _)| {
            counting
                .iter()
                .filter_map(|event| {
                    event
                        .reading(id)
                        .map(|value| (local_year(event.dates.start, &event.dates.zone), value))
                })
                .collect()
        })
        .unwrap_or_default();
    for entry in &mut years {
        entry.distance = year_distance(&readings, entry.year);
    }
    years.sort_by_key(|entry| std::cmp::Reverse(entry.year));
    let ownership = ownership(&counting, &years, &readings);
    VehicleCosts {
        dimension: meter.map(|(_, dimension)| dimension),
        years,
        ownership,
    }
}

/// A year's distance from `readings` (each with its year, in time order): its last reading
/// less the last one before it, or its first if none came before.
fn year_distance(readings: &[(i32, i64)], year: i32) -> Option<i64> {
    let last = readings
        .iter()
        .filter(|(each, _)| *each == year)
        .map(|(_, value)| *value)
        .next_back()?;
    let before = readings
        .iter()
        .filter(|(each, _)| *each < year)
        .map(|(_, value)| *value)
        .next_back()
        .or_else(|| {
            let mut in_year = readings.iter().filter(|(each, _)| *each == year);
            let first = in_year.next().map(|(_, value)| *value);
            // One reading alone: nothing to compare it with.
            in_year.next().and(first)
        })?;
    Some((last - before).max(0))
}

fn ownership(counting: &[&Event], years: &[YearCosts], readings: &[(i32, i64)]) -> Ownership {
    let mut bought = None;
    let mut sold = None;
    for event in counting {
        match &event.lifecycle {
            Some(LifecycleDetails::Acquired(acquisition)) => {
                bought = Some((event.dates.start, acquisition.price));
            }
            Some(LifecycleDetails::Disposed(disposal)) if !disposal.withdrawn => {
                sold = Some((event.dates.start, disposal.price));
            }
            _ => {}
        }
    }
    let distance = match (readings.first(), readings.last()) {
        (Some((_, first)), Some((_, last))) if readings.len() > 1 => Some((last - first).max(0)),
        _ => None,
    };
    Ownership {
        bought,
        sold,
        running: years
            .iter()
            .fold(Costs::default(), |sum, year| sum.plus(&year.home)),
        distance,
    }
}

impl YearCosts {
    /// A year with nothing in it.
    #[must_use]
    pub const fn empty(year: i32) -> Self {
        Self {
            year,
            home: Costs {
                fuel: 0,
                work: 0,
                send_outs: 0,
            },
            other: Vec::new(),
            distance: None,
            records: 0,
        }
    }

    /// Whether it has any running costs, in any currency.
    #[must_use]
    pub fn has_costs(&self) -> bool {
        !self.home.is_empty() || self.other.iter().any(|(_, costs)| !costs.is_empty())
    }
}

/// One vehicle's line in Household costs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleYear {
    /// The vehicle.
    pub asset: AssetId,
    /// Its name.
    pub name: String,
    /// Whether it's archived (retired or disposed): it's listed only in years with costs.
    pub archived: bool,
    /// What its distance is measured in, if it has a meter for it.
    pub dimension: Option<MeterDimension>,
    /// The year's costs (empty if it had none).
    pub costs: YearCosts,
}

/// Household costs: each vehicle the person can see, in one year (#092).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseholdCosts {
    /// The year shown.
    pub year: i32,
    /// The years there's anything to show (and this one), newest first.
    pub years: Vec<i32>,
    /// The person's currency: the one totalled.
    pub currency: CurrencyCode,
    /// The vehicles, by group, then name.
    pub vehicles: Vec<VehicleYear>,
}

impl HouseholdCosts {
    /// Every vehicle's running costs in the person's currency, together.
    #[must_use]
    pub fn total(&self) -> Costs {
        self.vehicles.iter().fold(Costs::default(), |sum, vehicle| {
            sum.plus(&vehicle.costs.home)
        })
    }

    /// The other currencies' costs: each vehicle with any, with them.
    #[must_use]
    pub fn other(&self) -> Vec<(&str, CurrencyCode, Costs)> {
        self.vehicles
            .iter()
            .flat_map(|vehicle| {
                vehicle
                    .costs
                    .other
                    .iter()
                    .filter(|(_, costs)| !costs.is_empty())
                    .map(|(currency, costs)| (vehicle.name.as_str(), *currency, *costs))
            })
            .collect()
    }
}

/// One fill-up's cost, for Fuel trends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillCost {
    /// When.
    pub at: UnixMillis,
    /// What it cost, in minor units.
    pub cost_minor: i64,
    /// How much fuel, in milliliters.
    pub volume_ml: i64,
}

impl FillCost {
    /// Its price per `unit` (gallon or liter), in major units.
    #[must_use]
    pub fn price(&self, currency: CurrencyCode, unit: VolumeUnit) -> Option<f64> {
        crate::quantity::unit_price_value(self.cost_minor, self.volume_ml, currency, unit)
    }
}

/// One month's fuel spend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthSpend {
    /// The year.
    pub year: i32,
    /// The month, 1 to 12.
    pub month: u8,
    /// What its fill-ups cost, in minor units (the household's currency).
    pub cost_minor: i64,
    /// How much fuel, in milliliters.
    pub volume_ml: i64,
    /// How many fill-ups.
    pub fills: u32,
}

/// A vehicle's fuel trends over a period (Reports → Fuel trends, #092).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FuelTrends {
    /// Each fill-up with a cost in the household's currency, oldest first.
    pub fills: Vec<FillCost>,
    /// Fill-ups paid in another currency: not in the price line or the spend (never
    /// converted).
    pub other_currency: u32,
    /// Every month from the period's first to its last, empty ones included, oldest first.
    pub months: Vec<MonthSpend>,
}

impl FuelTrends {
    /// The average price per `unit` over the fills: their cost over their fuel.
    #[must_use]
    pub fn average_price(&self, currency: CurrencyCode, unit: VolumeUnit) -> Option<f64> {
        let (cost, volume) = self.fills.iter().fold((0, 0), |(cost, volume), fill| {
            (cost + fill.cost_minor, volume + fill.volume_ml)
        });
        crate::quantity::unit_price_value(cost, volume, currency, unit)
    }
}

/// The local year and month of `at`, in `zone` (UTC if the zone can't place it).
fn year_month(at: UnixMillis, zone: &TimeZone) -> (i32, u8) {
    crate::dates::utc_to_local(at, zone)
        .ok()
        .and_then(|(date, _)| Some((date.get(..4)?.parse().ok()?, date.get(5..7)?.parse().ok()?)))
        .unwrap_or((local_year(at, zone), 1))
}

/// The month after `(year, month)`.
const fn next_month((year, month): (i32, u8)) -> (i32, u8) {
    if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

/// A vehicle's fuel trends from its `events`, for fill-ups from `from` (all of them if `None`)
/// to `to`, with months in `zone` and `home` as the household's currency. An event that has
/// been corrected is left out, and its correction counts.
#[must_use]
pub fn fuel_trends(
    events: &[EventView],
    from: Option<UnixMillis>,
    to: UnixMillis,
    zone: &TimeZone,
    home: CurrencyCode,
) -> FuelTrends {
    let mut fuel_ups: Vec<(UnixMillis, &crate::event::FuelDetails)> = events
        .iter()
        .filter(|view| view.corrected_by.is_none())
        .filter(|view| from.is_none_or(|from| view.event.dates.start >= from))
        .filter(|view| view.event.dates.start <= to)
        .filter_map(|view| {
            view.event
                .fuel
                .as_ref()
                .map(|fuel| (view.event.dates.start, fuel))
        })
        .collect();
    fuel_ups.sort_by_key(|(at, _)| *at);
    let mut trends = FuelTrends::default();
    for (at, fuel) in &fuel_ups {
        let Some(cost_minor) = fuel.cost_minor else {
            continue;
        };
        if fuel.currency == home {
            trends.fills.push(FillCost {
                at: *at,
                cost_minor,
                volume_ml: fuel.volume_ml,
            });
        } else {
            trends.other_currency += 1;
        }
    }
    let Some(first) = from.or_else(|| fuel_ups.first().map(|(at, _)| *at)) else {
        return trends;
    };
    let last = year_month(to, zone);
    let mut month = year_month(first, zone);
    while month <= last {
        let in_month = trends
            .fills
            .iter()
            .filter(|fill| year_month(fill.at, zone) == month);
        let (cost_minor, volume_ml, fills) =
            in_month.fold((0, 0, 0), |(cost, volume, count), fill| {
                (cost + fill.cost_minor, volume + fill.volume_ml, count + 1)
            });
        trends.months.push(MonthSpend {
            year: month.0,
            month: month.1,
            cost_minor,
            volume_ml,
            fills,
        });
        month = next_month(month);
    }
    trends
}

/// The records in a vehicle's service history from its `events`, oldest first: maintenance,
/// repairs, and its lifecycle (acquired, sent out, returned, disposed), with fuel-ups only if
/// `fuel`; never readings alone. Only those from `from` to `to` (inclusive), when given. An
/// event that has been corrected is left out, and its correction is listed instead.
#[must_use]
pub fn service_history(
    events: &[EventView],
    from: Option<UnixMillis>,
    to: Option<UnixMillis>,
    fuel: bool,
) -> Vec<&EventView> {
    let mut listed: Vec<&EventView> = events
        .iter()
        .filter(|view| view.corrected_by.is_none())
        .filter(|view| match view.event.kind {
            EventKind::Reading => false,
            EventKind::Fuel => fuel,
            EventKind::Maintenance
            | EventKind::Repair
            | EventKind::Acquired
            | EventKind::SentOut
            | EventKind::Returned
            | EventKind::Disposed => true,
        })
        .filter(|view| from.is_none_or(|from| view.event.dates.start >= from))
        .filter(|view| to.is_none_or(|to| view.event.dates.start <= to))
        .collect();
    listed.sort_by_key(|view| view.event.dates.start);
    listed
}

/// The running costs of `listed` records: in `home` by category, and each other currency on
/// its own.
#[must_use]
pub fn history_totals(
    listed: &[&EventView],
    home: CurrencyCode,
) -> (Costs, Vec<(CurrencyCode, Costs)>) {
    let mut totals = Costs::default();
    let mut other: Vec<(CurrencyCode, Costs)> = Vec::new();
    for view in listed {
        let Some((category, minor, currency)) = running_cost(&view.event) else {
            continue;
        };
        if currency == home {
            totals.add(category, minor);
        } else if let Some((_, costs)) = other.iter_mut().find(|(code, _)| *code == currency) {
            costs.add(category, minor);
        } else {
            let mut costs = Costs::default();
            costs.add(category, minor);
            other.push((currency, costs));
        }
    }
    (totals, other)
}

/// An event's running cost, if it has one: what for, how much, and in what (for the service
/// history's lines).
#[must_use]
pub fn event_cost(event: &Event) -> Option<(CostCategory, i64, CurrencyCode)> {
    running_cost(event)
}

/// `minor` over `distance` (stored: meters, or seconds), per mile or kilometer as `unit` says,
/// or per hour for an hour meter; rounded to the minor unit. `None` without a distance.
#[must_use]
pub fn cost_per(
    minor: i64,
    distance: Option<i64>,
    dimension: MeterDimension,
    unit: DistanceUnit,
) -> Option<i64> {
    let distance = distance.filter(|distance| *distance > 0)?;
    let per_stored = match dimension {
        MeterDimension::Distance => match unit {
            DistanceUnit::Miles => 1_609.344,
            DistanceUnit::Kilometers => 1_000.0,
        },
        MeterDimension::Duration => 3_600.0,
        MeterDimension::Percentage => return None,
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "money in minor units and distances, far below 2^52"
    )]
    let each = minor as f64 * per_stored / distance as f64;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounded to a whole minor unit; at most the cost itself times a mile"
    )]
    Some(each.round() as i64)
}

#[cfg(test)]
mod tests;
