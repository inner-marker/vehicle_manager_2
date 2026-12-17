//! Importing past fuel-ups from a spreadsheet (phaseplan-6.md 8b, #095): which column holds
//! what, matched from the headings, and each row read as a fuel-up or a problem.
//!
//! The person's file can come from anywhere (this app's own Fuel-ups CSV, another app's export,
//! a hand-kept sheet), so the headings are matched by their usual words and the cells read as
//! people type them ([`crate::sheet_utils`]). A row that can't be read becomes a
//! [`RowProblem`] naming the column and why, to be fixed by hand or left out; nothing is
//! guessed. Where the fuel-up was is kept as the text the file gave ([`PlaceText`]); the server
//! matches it to a place (8c).
//!
//! # Examples
//!
//! ```
//! use domain::fuel_import::{ColumnKind, Reader, suggest_columns};
//! use domain::preferences::{CurrencyCode, Preferences, VolumeUnit};
//! use domain::sheet_utils::DateOrder;
//!
//! let headings = ["Date".to_owned(), "Gallons".to_owned(), "Total".to_owned()];
//! let columns = suggest_columns(&headings, &[], &[]);
//! assert_eq!(columns[1], ColumnKind::Fuel { unit: Some(VolumeUnit::UsGallons) });
//! assert_eq!(columns[2], ColumnKind::Cost);
//!
//! let units = Preferences::default();
//! let reader = Reader {
//!     columns: &columns,
//!     meters: &[],
//!     fields: &[],
//!     units: &units,
//!     order: DateOrder::MonthDayYear,
//!     currency: CurrencyCode::USD,
//!     full_by_default: true,
//! };
//! let row = ["3/14/2025", "10.5", "$41.20"].map(str::to_owned);
//! let fill = reader.read(&row).unwrap();
//! assert_eq!(fill.fuel.cost_minor, Some(4120));
//! ```

use serde::{Deserialize, Serialize};

use crate::asset::AssetId;
use crate::csv_utils::{Cell, Csv, unguarded};
use crate::custom_field::{CustomField, CustomFieldId, FieldKind};
use crate::dates::{DateError, EventDates, local_to_utc, utc_to_local};
use crate::event::{
    Event, EventInput, EventLocation, EventSource, FieldValue, FuelDetails, Reading,
};
use crate::event_form::{NO, YES, parse_field};
use crate::fuel::fuel_meter;
use crate::i18n::{MessageId, messages};
use crate::location::{Coordinates, TimeZone};
use crate::meter::{EventKind, Meter, MeterDimension, MeterId, MeterUnit};
use crate::notes::Notes;
use crate::preferences::{CurrencyCode, DistanceUnit, Preferences, VolumeUnit};
use crate::quantity::{
    QuantityError, currency_decimals, parse_distance, parse_reading, parse_volume, volume_value,
};
use crate::sheet_utils::{
    DateOrder, Decimal, excel_date, number, possible_orders, read_date, read_time, yes_no,
};

/// What a column holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ColumnKind {
    /// Nothing to import (and the app works it out itself, such as economy).
    Ignore,
    /// The date.
    Date,
    /// The time of day.
    Time,
    /// The date and the time together.
    DateTime,
    /// The time zone's name (`America/New_York`).
    Zone,
    /// A meter's reading; a distance in `unit` (the person's if not given).
    Reading {
        /// Which meter.
        meter: MeterId,
        /// The distance unit the column is in.
        unit: Option<DistanceUnit>,
    },
    /// How much fuel, in `unit` (the person's if not given).
    Fuel {
        /// The volume unit.
        unit: Option<VolumeUnit>,
    },
    /// What it cost in all.
    Cost,
    /// The price per `unit` of fuel (the cost is worked out when there's no Cost column).
    Price {
        /// The volume unit.
        unit: Option<VolumeUnit>,
    },
    /// The currency's code.
    Currency,
    /// The tank was filled to full.
    FullTank,
    /// An earlier fill-up wasn't logged.
    MissedPrevious,
    /// Share of highway driving, %.
    Highway,
    /// Share spent towing, %.
    Towing,
    /// Share spent hauling, %.
    Hauling,
    /// Notes.
    Notes,
    /// A business or place name ("Joe's Gas").
    PlaceName,
    /// The city or town.
    City,
    /// The state or province.
    Region,
    /// The country.
    Country,
    /// The city and state in one ("Asheville, NC").
    CityRegion,
    /// The latitude, in decimal degrees.
    Latitude,
    /// The longitude, in decimal degrees.
    Longitude,
    /// A custom field's value.
    Field {
        /// Which field.
        field: CustomFieldId,
    },
}

impl ColumnKind {
    /// Whether a file may have more than one column of this kind.
    const fn repeats(self) -> bool {
        matches!(self, Self::Ignore)
    }
}

/// A heading as compared: lowercase, its words separated by single spaces.
fn words(heading: &str) -> String {
    heading
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '%')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `heading` (as [`words`]) is one of `names` or starts with one followed by a space.
fn named(heading: &str, names: &[&str]) -> bool {
    names.iter().any(|name| {
        heading == *name
            || heading
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with(' '))
    })
}

/// Whether one of `heading`'s words is one of `names`.
fn has_word(heading: &str, names: &[&str]) -> bool {
    heading.split(' ').any(|word| names.contains(&word))
}

/// The distance unit a heading names, if any.
fn distance_unit(heading: &str) -> Option<DistanceUnit> {
    if has_word(heading, &["mi", "miles", "mile", "mileage"]) {
        Some(DistanceUnit::Miles)
    } else if has_word(heading, &["km", "kilometers", "kilometres", "kms"]) {
        Some(DistanceUnit::Kilometers)
    } else {
        None
    }
}

/// The volume unit a heading names, if any.
fn volume_unit(heading: &str) -> Option<VolumeUnit> {
    if has_word(heading, &["uk", "imp", "imperial"]) {
        Some(VolumeUnit::ImperialGallons)
    } else if has_word(heading, &["gal", "gallon", "gallons", "us"]) {
        Some(VolumeUnit::UsGallons)
    } else if has_word(heading, &["l", "liter", "liters", "litre", "litres", "ltr"]) {
        Some(VolumeUnit::Liters)
    } else {
        None
    }
}

/// The usual headings for each kind (a heading may go on with more words, such as a unit),
/// in order where one starts another ("date time" before "date").
const USUAL_WORDS: [(&[&str], ColumnKind); 22] = [
    (
        &[
            "economy",
            "fuel economy",
            "mpg",
            "miles per gallon",
            "l 100 km",
            "km l",
        ],
        ColumnKind::Ignore,
    ),
    (
        &["date and time", "date time", "datetime", "timestamp"],
        ColumnKind::DateTime,
    ),
    (&["date", "day", "fill date"], ColumnKind::Date),
    (&["time zone", "timezone", "zone", "tz"], ColumnKind::Zone),
    (&["time"], ColumnKind::Time),
    (
        &["price", "unit price", "ppg", "cost per"],
        ColumnKind::Price { unit: None },
    ),
    (
        &[
            "fuel", "gallons", "gal", "liters", "litres", "l", "volume", "quantity", "qty",
        ],
        ColumnKind::Fuel { unit: None },
    ),
    (&["cost", "total", "amount paid", "paid"], ColumnKind::Cost),
    (&["currency"], ColumnKind::Currency),
    (&["full tank", "full", "filled"], ColumnKind::FullTank),
    (&["missed"], ColumnKind::MissedPrevious),
    (&["highway"], ColumnKind::Highway),
    (&["towing"], ColumnKind::Towing),
    (&["hauling"], ColumnKind::Hauling),
    (
        &["notes", "note", "comments", "comment", "memo"],
        ColumnKind::Notes,
    ),
    (
        &["station", "place", "brand", "vendor", "where"],
        ColumnKind::PlaceName,
    ),
    (
        &["city state", "city and state", "location"],
        ColumnKind::CityRegion,
    ),
    (&["city", "town"], ColumnKind::City),
    (&["state", "province", "region"], ColumnKind::Region),
    (&["country"], ColumnKind::Country),
    (&["latitude", "lat"], ColumnKind::Latitude),
    (&["longitude", "lon", "lng", "long"], ColumnKind::Longitude),
];

/// The usual headings of an odometer's column.
const ODOMETER_WORDS: [&str; 8] = [
    "odometer",
    "odo",
    "mileage",
    "miles",
    "kilometers",
    "kilometres",
    "km",
    "mi",
];

/// The usual headings of an hour meter's column.
const HOUR_METER_WORDS: [&str; 4] = ["hour meter", "hours", "engine hours", "hobbs"];

/// The column kind a heading suggests, from the usual words (this app's own Fuel-ups CSV's
/// headings among them); `None` when it suggests nothing.
fn kind_from_words(
    heading: &str,
    odometer: Option<MeterId>,
    hour_meter: Option<MeterId>,
) -> Option<ColumnKind> {
    let (_, usual) = USUAL_WORDS
        .iter()
        .find(|(names, _)| named(heading, names))
        .copied()
        .unzip();
    let kind = if let Some(ColumnKind::Price { .. }) = usual {
        ColumnKind::Price {
            unit: volume_unit(heading),
        }
    } else if let Some(ColumnKind::Fuel { .. }) = usual {
        ColumnKind::Fuel {
            unit: volume_unit(heading),
        }
    } else if let Some(kind) = usual {
        kind
    } else if named(heading, &ODOMETER_WORDS) {
        ColumnKind::Reading {
            meter: odometer?,
            unit: distance_unit(heading),
        }
    } else if named(heading, &HOUR_METER_WORDS) {
        ColumnKind::Reading {
            meter: hour_meter?,
            unit: None,
        }
    } else {
        return None;
    };
    Some(kind)
}

/// What each of a file's columns most likely holds, from its `headings`: a meter's or a
/// custom field's own name first, then the usual words. Each kind is suggested once (the first
/// column wins); the rest, and anything unknown, are [`ColumnKind::Ignore`].
#[must_use]
pub fn suggest_columns(
    headings: &[String],
    meters: &[(MeterId, Meter)],
    fields: &[(CustomFieldId, CustomField)],
) -> Vec<ColumnKind> {
    let odometer = fuel_meter(meters).or_else(|| {
        meters
            .iter()
            .find(|(_, meter)| {
                meter.dimension == MeterDimension::Distance && meter.formula.is_none()
            })
            .map(|(id, _)| *id)
    });
    let hour_meter = meters
        .iter()
        .find(|(_, meter)| meter.dimension == MeterDimension::Duration && meter.formula.is_none())
        .map(|(id, _)| *id);
    let mut taken: Vec<ColumnKind> = Vec::new();
    headings
        .iter()
        .map(|heading| {
            let heading = words(heading);
            let own_meter = meters
                .iter()
                .find(|(_, meter)| meter.formula.is_none() && words(meter.name.as_str()) == heading)
                .map(|(id, meter)| ColumnKind::Reading {
                    meter: *id,
                    unit: match meter.unit {
                        MeterUnit::Kilometers => Some(DistanceUnit::Kilometers),
                        MeterUnit::Miles => Some(DistanceUnit::Miles),
                        MeterUnit::Hours | MeterUnit::Percent => None,
                    },
                });
            let own_field = fields
                .iter()
                .find(|(_, field)| {
                    field.enabled
                        && !matches!(field.kind, FieldKind::Calculated { .. })
                        && words(field.label.as_str()) == heading
                })
                .map(|(id, _)| ColumnKind::Field { field: *id });
            let kind = own_meter
                .or(own_field)
                .or_else(|| kind_from_words(&heading, odometer, hour_meter))
                .unwrap_or(ColumnKind::Ignore);
            if !kind.repeats() && taken.iter().any(|other| same_kind(*other, kind)) {
                return ColumnKind::Ignore;
            }
            taken.push(kind);
            kind
        })
        .collect()
}

/// Whether two columns hold the same thing (a meter's readings, whatever their unit).
fn same_kind(a: ColumnKind, b: ColumnKind) -> bool {
    match (a, b) {
        (ColumnKind::Reading { meter: x, .. }, ColumnKind::Reading { meter: y, .. }) => x == y,
        (ColumnKind::Fuel { .. }, ColumnKind::Fuel { .. })
        | (ColumnKind::Price { .. }, ColumnKind::Price { .. }) => true,
        _ => a == b,
    }
}

/// What's missing from a choice of `columns` before rows can be read: a date and an amount of
/// fuel are needed, and a column may hold each thing once.
#[must_use]
pub fn missing_columns(columns: &[ColumnKind]) -> Vec<MessageId> {
    let mut missing = Vec::new();
    if !columns
        .iter()
        .any(|kind| matches!(kind, ColumnKind::Date | ColumnKind::DateTime))
    {
        missing.push(messages::FUEL_IMPORT_NEED_DATE);
    }
    if !columns
        .iter()
        .any(|kind| matches!(kind, ColumnKind::Fuel { .. }))
    {
        missing.push(messages::FUEL_IMPORT_NEED_FUEL);
    }
    let twice = columns.iter().enumerate().any(|(at, kind)| {
        !kind.repeats() && columns[..at].iter().any(|other| same_kind(*other, *kind))
    });
    if twice {
        missing.push(messages::FUEL_IMPORT_TWICE);
    }
    missing
}

/// The date orders every date in `rows` reads in (see [`possible_orders`]), narrowed to one
/// when each of them gives every date the same day, so there's nothing to ask: dates written
/// out year first (as a workbook's arrive), days that are their own month (`3/3/2025`), or no
/// dates but Excel's numbers.
#[must_use]
pub fn date_orders(rows: &[Vec<String>], columns: &[ColumnKind]) -> Vec<DateOrder> {
    let Some(at) = columns
        .iter()
        .position(|kind| matches!(kind, ColumnKind::Date | ColumnKind::DateTime))
    else {
        return DateOrder::ALL.to_vec();
    };
    let values: Vec<&str> = rows
        .iter()
        .filter_map(|row| row.get(at).map(String::as_str))
        .filter(|value| !excel_serial(value))
        .collect();
    let orders = possible_orders(&values);
    if orders.len() > 1 && read_alike(&values, &orders) {
        // Year first when it's one of them: that's how such dates are written.
        let one = if orders.contains(&DateOrder::YearMonthDay) {
            DateOrder::YearMonthDay
        } else {
            orders.first().copied().unwrap_or(DateOrder::YearMonthDay)
        };
        return vec![one];
    }
    orders
}

/// Whether every one of `orders` reads each of `values` as the same date.
fn read_alike(values: &[&str], orders: &[DateOrder]) -> bool {
    values.iter().all(|value| {
        let mut dates = orders
            .iter()
            .map(|order| read_date(value, *order).map(|(date, _)| date));
        let first = dates.next().flatten();
        dates.all(|date| date == first)
    })
}

/// Where a fuel-up was, as the file gave it (matched to a place by the server).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceText {
    /// A business or place name.
    pub name: Option<String>,
    /// The city or town.
    pub city: Option<String>,
    /// The state or province.
    pub region: Option<String>,
    /// The country.
    pub country: Option<String>,
    /// The city and state in one ("Asheville, NC").
    pub city_region: Option<String>,
    /// The coordinates.
    pub coordinates: Option<Coordinates>,
}

/// What to search the place data for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceParts {
    /// The city or town.
    pub city: String,
    /// The state or province (name or postal code).
    pub region: Option<String>,
    /// The country (code or name).
    pub country: Option<String>,
}

impl PlaceText {
    /// The city, state or province, and country to search for: the City, State, and Country
    /// columns', else the "City, ST" column's, split at its commas ("Asheville, NC";
    /// "Asheville, NC, USA"; with more, the city is all but the last two). `None` without a
    /// city.
    #[must_use]
    pub fn parts(&self) -> Option<PlaceParts> {
        let given = |text: &Option<String>| {
            text.as_deref()
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        let mut split: Vec<String> = self
            .city_region
            .as_deref()
            .unwrap_or("")
            .split(',')
            .map(|part| part.trim().to_owned())
            .collect();
        let (from_city, from_region, from_country) = match split.len() {
            0 | 1 => (split.pop(), None, None),
            2 => {
                let region = split.pop();
                (split.pop(), region, None)
            }
            _ => {
                let country = split.pop();
                let region = split.pop();
                (Some(split.join(", ")), region, country)
            }
        };
        let some = |text: Option<String>| text.filter(|text| !text.is_empty());
        Some(PlaceParts {
            city: given(&self.city).or_else(|| some(from_city))?,
            region: given(&self.region).or_else(|| some(from_region)),
            country: given(&self.country).or_else(|| some(from_country)),
        })
    }
}

/// A row read as a fuel-up: everything but where (matched later) and who.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuelRow {
    /// The local date.
    pub date: jiff::civil::Date,
    /// The local time, if the file gave one.
    pub time: Option<jiff::civil::Time>,
    /// The time zone, if the file gave one.
    pub zone: Option<TimeZone>,
    /// The meter readings.
    pub readings: Vec<Reading>,
    /// The fuel-up's details (no vehicles towed, no economy: the app works it out).
    pub fuel: FuelDetails,
    /// Custom field values.
    pub fields: Vec<FieldValue>,
    /// Notes.
    pub notes: Notes,
    /// Where, as written.
    pub place: PlaceText,
}

/// Why a row wasn't read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowProblem {
    /// The column at fault, if it's one.
    pub column: Option<usize>,
    /// What's wrong.
    pub problem: MessageId,
}

impl RowProblem {
    const fn at(column: usize, problem: MessageId) -> Self {
        Self {
            column: Some(column),
            problem,
        }
    }
}

/// Whether a date cell is an Excel date number rather than written out (1955 onwards).
fn excel_serial(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && text.chars().all(|c| c.is_ascii_digit() || c == '.')
        && text
            .split('.')
            .next()
            .and_then(|whole| whole.parse::<u32>().ok())
            .is_some_and(|days| days > 20_000)
}

/// `value` as plain decimal text, rounded to `places`.
fn rounded_text(value: Decimal, places: u32) -> Option<String> {
    Some(
        Decimal {
            digits: value.rounded(places)?,
            scale: places,
        }
        .text(),
    )
}

/// How a file's rows are read: the chosen columns, the vehicle's meters and fields, and the
/// import's settings.
#[derive(Debug, Clone, Copy)]
pub struct Reader<'a> {
    /// What each column holds.
    pub columns: &'a [ColumnKind],
    /// The vehicle's meters.
    pub meters: &'a [(MeterId, Meter)],
    /// The vehicle's custom fields.
    pub fields: &'a [(CustomFieldId, CustomField)],
    /// The person's units (for custom fields' quantities and unitless columns).
    pub units: &'a Preferences,
    /// The order the dates are written in.
    pub order: DateOrder,
    /// The currency when there's no Currency column (or it's empty).
    pub currency: CurrencyCode,
    /// Whether a fill-up is full when there's no Full tank column (or it's empty).
    pub full_by_default: bool,
}

impl Reader<'_> {
    /// A row (its cells in column order) as a fuel-up.
    ///
    /// # Errors
    ///
    /// The first problem found: a missing date or amount of fuel, or a cell that can't be read.
    pub fn read(&self, row: &[String]) -> Result<FuelRow, RowProblem> {
        let cell = |at: usize| row.get(at).map_or("", |text| text.trim());
        let find = |wanted: fn(&ColumnKind) -> bool| {
            self.columns
                .iter()
                .position(wanted)
                .filter(|at| !cell(*at).is_empty())
        };

        let (date, mut time) = self.date(row)?;
        if let Some(at) = find(|kind| matches!(kind, ColumnKind::Time)) {
            time = Some(
                read_clock(cell(at)).ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_TIME))?,
            );
        }
        let zone = match find(|kind| matches!(kind, ColumnKind::Zone)) {
            Some(at) => Some(
                TimeZone::parse(cell(at))
                    .ok()
                    .filter(crate::dates::is_known_zone)
                    .ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_ZONE))?,
            ),
            None => None,
        };
        let currency = match find(|kind| matches!(kind, ColumnKind::Currency)) {
            Some(at) => CurrencyCode::parse(cell(at))
                .map_err(|_| RowProblem::at(at, messages::FUEL_IMPORT_BAD_CURRENCY))?,
            None => self.currency,
        };
        let (volume_ml, fuel_typed) = self.fuel(row)?;
        let cost_minor = self.cost(row, currency, volume_ml, fuel_typed)?;
        let flag = |wanted: fn(&ColumnKind) -> bool, otherwise: bool| match find(wanted) {
            Some(at) => yes_no(cell(at))
                .map(|yes| yes.unwrap_or(otherwise))
                .map_err(|_| RowProblem::at(at, messages::FUEL_IMPORT_BAD_YES_NO)),
            None => Ok(otherwise),
        };
        let percent = |wanted: fn(&ColumnKind) -> bool| match find(wanted) {
            Some(at) => number(cell(at))
                .and_then(|value| value.rounded(0))
                .and_then(|value| u8::try_from(value).ok())
                .filter(|value| *value <= 100)
                .ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_PERCENT)),
            None => Ok(0),
        };
        let fuel = FuelDetails {
            volume_ml,
            cost_minor,
            currency,
            filled_full: flag(
                |kind| matches!(kind, ColumnKind::FullTank),
                self.full_by_default,
            )?,
            missed_previous: flag(|kind| matches!(kind, ColumnKind::MissedPrevious), false)?,
            highway_pct: percent(|kind| matches!(kind, ColumnKind::Highway))?,
            towing_pct: percent(|kind| matches!(kind, ColumnKind::Towing))?,
            hauling_pct: percent(|kind| matches!(kind, ColumnKind::Hauling))?,
            towed: Vec::new(),
            reported_economy: None,
        };
        let notes = match find(|kind| matches!(kind, ColumnKind::Notes)) {
            Some(at) => Notes::parse(unguarded(cell(at)))
                .map_err(|error| RowProblem::at(at, error.message()))?,
            None => Notes::default(),
        };
        Ok(FuelRow {
            date,
            time,
            zone,
            readings: self.readings(row)?,
            fuel,
            fields: self.custom_fields(row)?,
            notes,
            place: self.place(row)?,
        })
    }

    /// The row's date, and its time if the date column gave one.
    fn date(
        &self,
        row: &[String],
    ) -> Result<(jiff::civil::Date, Option<jiff::civil::Time>), RowProblem> {
        let Some(at) = self
            .columns
            .iter()
            .position(|kind| matches!(kind, ColumnKind::Date | ColumnKind::DateTime))
        else {
            return Err(RowProblem {
                column: None,
                problem: messages::FUEL_IMPORT_NO_DATE,
            });
        };
        let text = row.get(at).map_or("", |text| text.trim());
        if text.is_empty() {
            return Err(RowProblem::at(at, messages::FUEL_IMPORT_NO_DATE));
        }
        let read = if excel_serial(text) {
            excel_date(text).and_then(|written| read_date(&written, DateOrder::YearMonthDay))
        } else {
            read_date(text, self.order)
        };
        read.ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_DATE))
    }

    /// The amount of fuel in milliliters, and as written with its unit (for the cost).
    fn fuel(&self, row: &[String]) -> Result<(i64, Option<(Decimal, VolumeUnit)>), RowProblem> {
        let column = self.columns.iter().enumerate().find_map(|(at, kind)| {
            if let ColumnKind::Fuel { unit } = kind {
                Some((at, unit.unwrap_or(self.units.volume)))
            } else {
                None
            }
        });
        let Some((at, unit)) = column else {
            return Err(RowProblem {
                column: None,
                problem: messages::FUEL_IMPORT_NO_FUEL,
            });
        };
        let text = row.get(at).map_or("", |text| text.trim());
        if text.is_empty() {
            return Err(RowProblem::at(at, messages::FUEL_IMPORT_NO_FUEL));
        }
        let value = number(text)
            .filter(|value| value.is_positive())
            .ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_NUMBER))?;
        let milliliters = rounded_text(value, 3)
            .ok_or(QuantityError::TooLarge)
            .and_then(|plain| parse_volume(&plain, unit))
            .map_err(|error| RowProblem::at(at, error.message()))?;
        if milliliters <= 0 {
            return Err(RowProblem::at(at, messages::FUEL_IMPORT_NO_FUEL));
        }
        Ok((milliliters, Some((value, unit))))
    }

    /// What it cost in minor units: the Cost column, else the price times the amount.
    fn cost(
        &self,
        row: &[String],
        currency: CurrencyCode,
        volume_ml: i64,
        fuel_typed: Option<(Decimal, VolumeUnit)>,
    ) -> Result<Option<i64>, RowProblem> {
        let places = u32::from(currency_decimals(currency));
        let amount = |at: usize| -> Result<Option<Decimal>, RowProblem> {
            let text = row.get(at).map_or("", |text| text.trim());
            if text.is_empty() {
                return Ok(None);
            }
            number(text)
                .filter(|value| value.digits >= 0)
                .map(Some)
                .ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_NUMBER))
        };
        let minor = |at: usize, value: Decimal| {
            value
                .rounded(places)
                .and_then(|minor| i64::try_from(minor).ok())
                .ok_or(RowProblem::at(at, messages::QUANTITY_TOO_LARGE))
        };
        if let Some(at) = self
            .columns
            .iter()
            .position(|kind| *kind == ColumnKind::Cost)
            && let Some(cost) = amount(at)?
        {
            return minor(at, cost).map(Some);
        }
        let price = self.columns.iter().enumerate().find_map(|(at, kind)| {
            if let ColumnKind::Price { unit } = kind {
                Some((at, unit.unwrap_or(self.units.volume)))
            } else {
                None
            }
        });
        let Some((at, unit)) = price else {
            return Ok(None);
        };
        let Some(price) = amount(at)? else {
            return Ok(None);
        };
        // The amount in the price's unit: as written when the units agree, else converted.
        let fuel = match fuel_typed {
            Some((typed, typed_unit)) if typed_unit == unit => Some(typed),
            _ => number(&volume_value(volume_ml, unit)),
        };
        let total = fuel
            .and_then(|fuel| price.times(fuel))
            .ok_or(RowProblem::at(at, messages::QUANTITY_TOO_LARGE))?;
        minor(at, total).map(Some)
    }

    /// The meter readings.
    fn readings(&self, row: &[String]) -> Result<Vec<Reading>, RowProblem> {
        let mut readings = Vec::new();
        for (at, kind) in self.columns.iter().enumerate() {
            let ColumnKind::Reading { meter: id, unit } = kind else {
                continue;
            };
            let text = row.get(at).map_or("", |text| text.trim());
            if text.is_empty() {
                continue;
            }
            let Some((_, meter)) = self.meters.iter().find(|(other, _)| other == id) else {
                continue;
            };
            let value = number(text)
                .filter(|value| value.digits >= 0)
                .ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_NUMBER))?;
            let raw = match meter.dimension {
                MeterDimension::Distance => rounded_text(value, 1)
                    .ok_or(QuantityError::TooLarge)
                    .and_then(|plain| parse_distance(&plain, unit.unwrap_or(self.units.distance))),
                MeterDimension::Duration | MeterDimension::Percentage => {
                    rounded_text(value, u32::from(meter.precision))
                        .ok_or(QuantityError::TooLarge)
                        .and_then(|plain| parse_reading(&plain, meter.unit, meter.precision))
                }
            }
            .map_err(|error| RowProblem::at(at, error.message()))?;
            readings.push(Reading {
                meter: *id,
                value: raw,
                reset: false,
            });
        }
        Ok(readings)
    }

    /// The custom fields' values.
    fn custom_fields(&self, row: &[String]) -> Result<Vec<FieldValue>, RowProblem> {
        let mut values = Vec::new();
        for (at, kind) in self.columns.iter().enumerate() {
            let ColumnKind::Field { field: id } = kind else {
                continue;
            };
            let text = row.get(at).map_or("", |text| text.trim());
            let Some((_, field)) = self.fields.iter().find(|(other, _)| other == id) else {
                continue;
            };
            if text.is_empty() {
                continue;
            }
            let typed = match &field.kind {
                FieldKind::YesNo => match yes_no(text) {
                    Ok(Some(true)) => YES.to_owned(),
                    Ok(Some(false)) => NO.to_owned(),
                    Ok(None) => continue,
                    Err(_) => return Err(RowProblem::at(at, messages::FUEL_IMPORT_BAD_YES_NO)),
                },
                FieldKind::Date => read_date(text, self.order)
                    .map(|(date, _)| date.to_string())
                    .ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_DATE))?,
                FieldKind::Number { .. }
                | FieldKind::Distance
                | FieldKind::Volume
                | FieldKind::FuelEconomy
                | FieldKind::Pressure
                | FieldKind::TreadDepth => number(text)
                    .map(Decimal::text)
                    .ok_or(RowProblem::at(at, messages::FUEL_IMPORT_BAD_NUMBER))?,
                FieldKind::Text
                | FieldKind::Choice { .. }
                | FieldKind::Duration
                | FieldKind::Calculated { .. } => text.to_owned(),
            };
            if let Some(data) = parse_field(&field.kind, &typed, self.units)
                .map_err(|problem| RowProblem::at(at, problem))?
            {
                values.push(FieldValue { field: *id, data });
            }
        }
        Ok(values)
    }

    /// Where, as written.
    fn place(&self, row: &[String]) -> Result<PlaceText, RowProblem> {
        let text = |wanted: ColumnKind| {
            self.columns
                .iter()
                .position(|kind| *kind == wanted)
                .map(|at| row.get(at).map_or("", |text| text.trim()))
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        let latitude = self
            .columns
            .iter()
            .position(|kind| *kind == ColumnKind::Latitude);
        let longitude = self
            .columns
            .iter()
            .position(|kind| *kind == ColumnKind::Longitude);
        let lat_text = text(ColumnKind::Latitude);
        let lon_text = text(ColumnKind::Longitude);
        let coordinates = match (&lat_text, &lon_text) {
            (Some(lat), Some(lon)) => Some(Coordinates::parse(lat, lon).map_err(|_| {
                RowProblem::at(latitude.unwrap_or(0), messages::FUEL_IMPORT_BAD_COORDINATES)
            })?),
            (Some(_), None) | (None, Some(_)) => {
                let at = if lat_text.is_some() {
                    longitude
                } else {
                    latitude
                };
                return Err(RowProblem {
                    column: at,
                    problem: messages::FUEL_IMPORT_BAD_COORDINATES,
                });
            }
            (None, None) => None,
        };
        Ok(PlaceText {
            name: text(ColumnKind::PlaceName).map(|name| unguarded(&name).to_owned()),
            city: text(ColumnKind::City),
            region: text(ColumnKind::Region),
            country: text(ColumnKind::Country),
            city_region: text(ColumnKind::CityRegion),
            coordinates,
        })
    }
}

/// A time cell: written out, or an Excel time (a fraction of a day).
fn read_clock(text: &str) -> Option<jiff::civil::Time> {
    read_time(text).or_else(|| {
        let written = excel_date(text)?;
        let (_, clock) = written.split_once(' ').unwrap_or((&written, "00:00"));
        read_time(clock)
    })
}

// --- Importing the rows (phaseplan-6.md 8d) -------------------------------------------------

/// The most a file to import may be: 20 MB.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

/// The most rows a file may have (under its headings).
pub const MAX_ROWS: usize = 20_000;

/// How many of each column's first values are shown beside its heading.
pub const SAMPLE_VALUES: usize = 3;

/// A row that won't go in: where it is in the file, its values (as the file has them, or as
/// fixed by hand), and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowTrouble {
    /// Its row in the sheet, counting the headings as row 1 (so the first fuel-up is row 2).
    pub row: usize,
    /// Its cells, in column order.
    pub values: Vec<String>,
    /// The column at fault, if it's one.
    pub column: Option<usize>,
    /// Why it won't go in.
    pub problem: MessageId,
}

impl FuelRow {
    /// The fuel-up, as vehicle `asset`'s imported event at `location`: on the row's date, at
    /// its time (else `minutes` after midnight; noon if that's past the day's end), in its zone
    /// (else `zone`, the place's).
    ///
    /// # Errors
    ///
    /// The date's message, if the date and time don't exist in the zone or are out of range.
    pub fn into_input(
        self,
        asset: AssetId,
        location: EventLocation,
        zone: TimeZone,
        minutes: u16,
    ) -> Result<EventInput, MessageId> {
        let zone = self.zone.unwrap_or(zone);
        let time = self.time.unwrap_or_else(|| {
            let hour = i8::try_from(minutes / 60).unwrap_or(12);
            let minute = i8::try_from(minutes % 60).unwrap_or(0);
            jiff::civil::Time::new(hour, minute, 0, 0)
                .unwrap_or_else(|_| jiff::civil::Time::constant(12, 0, 0, 0))
        });
        let start = local_to_utc(
            &self.date.to_string(),
            &format!("{:02}:{:02}", time.hour(), time.minute()),
            &zone,
        )
        .map_err(DateError::message)?;
        let dates = EventDates::new(start, None, zone).map_err(DateError::message)?;
        Ok(EventInput {
            asset,
            kind: EventKind::Fuel,
            dates,
            location,
            readings: self.readings,
            skipped: Vec::new(),
            fields: self.fields,
            notes: self.notes,
            source: EventSource::Import,
            performed_by: None,
            fuel: Some(self.fuel),
            work: None,
            lifecycle: None,
            reading_override: None,
        })
    }
}

/// Whether `input` is already among `events` (a vehicle's): a fuel-up on the same local day
/// with the same `odometer` reading, or, when either has no reading, the same amount of fuel.
#[must_use]
pub fn already_here(input: &EventInput, events: &[Event], odometer: Option<MeterId>) -> bool {
    let day = |dates: &EventDates| {
        utc_to_local(dates.start, &dates.zone)
            .ok()
            .map(|(day, _)| day)
    };
    let reading = |readings: &[Reading]| {
        odometer.and_then(|meter| {
            readings
                .iter()
                .find(|reading| reading.meter == meter)
                .map(|reading| reading.value)
        })
    };
    let Some(input_day) = day(&input.dates) else {
        return false;
    };
    let input_reading = reading(&input.readings);
    let input_volume = input.fuel.as_ref().map(|fuel| fuel.volume_ml);
    events.iter().any(|event| {
        event.kind == EventKind::Fuel
            && day(&event.dates).as_ref() == Some(&input_day)
            && match (input_reading, reading(&event.readings)) {
                (Some(mine), Some(theirs)) => mine == theirs,
                _ => input_volume == event.fuel.as_ref().map(|fuel| fuel.volume_ml),
            }
    })
}

/// The rows not imported, as a CSV to fix and import again: the file's own `headings`, then
/// `why_heading`, and each row's values with `why` it wasn't imported.
#[must_use]
pub fn not_imported_csv(
    headings: &[String],
    troubles: &[RowTrouble],
    why_heading: &str,
    why: impl Fn(&RowTrouble) -> String,
) -> String {
    let mut csv = Csv::new();
    let mut top = headings.to_vec();
    top.push(why_heading.to_owned());
    csv.headings(&top);
    for trouble in troubles {
        let mut cells: Vec<Cell> = (0..headings.len())
            .map(|at| {
                let value = trouble.values.get(at).map_or("", String::as_str);
                if value.is_empty() {
                    Cell::Empty
                } else {
                    Cell::text(unguarded(value))
                }
            })
            .collect();
        cells.push(Cell::text(why(trouble)));
        csv.row(&cells);
    }
    csv.as_str().to_owned()
}

#[cfg(test)]
mod tests;
