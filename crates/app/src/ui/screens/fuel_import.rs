//! **⬆ Import fuel-ups…** on a vehicle's Fuel tab (phaseplan-6.md 8e, decision #095; sketch
//! `docs/ui-sketches/p6m8-fuel-import-options.svg`, 1A, 2, 3A, and 4). A Maintainer on the
//! vehicle, in Maintainer mode or above, and online only (the server reads the file).
//!
//! ① **The file:** a CSV or an Excel workbook (`.xlsx`), sent to the server and read
//! (`server::fuel_import`); a workbook with several sheets gets a sheet chooser.
//! ② **The columns** (sketch part 2): each column's heading, its first values, what it's
//! imported as (suggested from its heading), and its unit; then, for every row, the order the
//! dates are written in (asked only when the dates could be read more than one way), the
//! currency, full tank, the time for rows with only a date, and the place for rows with none.
//! ③ **The check** (3A): how many are ready and the dates they span, the places matched, and
//! each row that won't go in with why; **Fix…** opens a row's values to correct, and checks
//! again. **Import N fuel-ups** writes them all at once.
//! ④ **Done** (part 4): how many, and **⬇ The rows not imported (.csv)**: the file's own
//! columns plus why, made here so it's in the person's language
//! (`domain::fuel_import::not_imported_csv`).

use dioxus::prelude::*;
use domain::api::{
    AssetView, FixedRow, FuelImportCheck, FuelImportFile, FuelImportOutcome, FuelImportSettings,
    PlacesOutcome,
};
use domain::custom_field::{CustomField, CustomFieldId, FieldKind};
use domain::event::EventLocation;
use domain::fuel_import::{ColumnKind, RowTrouble, missing_columns, not_imported_csv};
use domain::help::Info;
use domain::i18n::{MessageArg, MessageId, messages};
use domain::location::{LocationSource, Place, SavedPlace, SavedPlaceId, TimeZone};
use domain::meter::{Meter, MeterDimension, MeterId};
use domain::preferences::{CurrencyCode, DistanceUnit, Preferences, VolumeUnit};
use domain::sheet_utils::DateOrder;

use crate::data;
use crate::ui::units::use_units;
use crate::ui::{tr, tr_with};

/// A count as a Fluent number.
fn count(value: usize) -> MessageArg {
    MessageArg::from(i64::try_from(value).unwrap_or(i64::MAX))
}

// --- What each column is ----------------------------------------------------------------------

/// The kinds a column can be that need nothing more, with their select values and names, in
/// the list's order (meters come after the time zone, custom fields last).
const KINDS: [(&str, ColumnKind, MessageId); 22] = [
    (
        "ignore",
        ColumnKind::Ignore,
        messages::FUEL_IMPORT_KIND_IGNORE,
    ),
    ("date", ColumnKind::Date, messages::FUEL_IMPORT_KIND_DATE),
    ("time", ColumnKind::Time, messages::FUEL_IMPORT_KIND_TIME),
    (
        "date-time",
        ColumnKind::DateTime,
        messages::FUEL_IMPORT_KIND_DATE_TIME,
    ),
    ("zone", ColumnKind::Zone, messages::FUEL_IMPORT_KIND_ZONE),
    (
        "fuel",
        ColumnKind::Fuel { unit: None },
        messages::FUEL_IMPORT_KIND_FUEL,
    ),
    ("cost", ColumnKind::Cost, messages::FUEL_IMPORT_KIND_COST),
    (
        "price",
        ColumnKind::Price { unit: None },
        messages::FUEL_IMPORT_KIND_PRICE,
    ),
    (
        "currency",
        ColumnKind::Currency,
        messages::FUEL_IMPORT_KIND_CURRENCY,
    ),
    (
        "full",
        ColumnKind::FullTank,
        messages::FUEL_IMPORT_KIND_FULL,
    ),
    (
        "missed",
        ColumnKind::MissedPrevious,
        messages::FUEL_IMPORT_KIND_MISSED,
    ),
    (
        "highway",
        ColumnKind::Highway,
        messages::FUEL_IMPORT_KIND_HIGHWAY,
    ),
    (
        "towing",
        ColumnKind::Towing,
        messages::FUEL_IMPORT_KIND_TOWING,
    ),
    (
        "hauling",
        ColumnKind::Hauling,
        messages::FUEL_IMPORT_KIND_HAULING,
    ),
    ("notes", ColumnKind::Notes, messages::FUEL_IMPORT_KIND_NOTES),
    (
        "place-name",
        ColumnKind::PlaceName,
        messages::FUEL_IMPORT_KIND_PLACE_NAME,
    ),
    ("city", ColumnKind::City, messages::FUEL_IMPORT_KIND_CITY),
    (
        "region",
        ColumnKind::Region,
        messages::FUEL_IMPORT_KIND_REGION,
    ),
    (
        "country",
        ColumnKind::Country,
        messages::FUEL_IMPORT_KIND_COUNTRY,
    ),
    (
        "city-region",
        ColumnKind::CityRegion,
        messages::FUEL_IMPORT_KIND_CITY_REGION,
    ),
    (
        "latitude",
        ColumnKind::Latitude,
        messages::FUEL_IMPORT_KIND_LATITUDE,
    ),
    (
        "longitude",
        ColumnKind::Longitude,
        messages::FUEL_IMPORT_KIND_LONGITUDE,
    ),
];

/// Where meters go in the list: after the date, time, and zone.
const METERS_AT: usize = 5;

/// A column's kind as its select's value (a unit isn't part of it).
fn kind_value(kind: ColumnKind) -> String {
    if let ColumnKind::Reading { meter, .. } = kind {
        return format!("meter:{meter}");
    }
    if let ColumnKind::Field { field } = kind {
        return format!("field:{field}");
    }
    let plain = without_unit(kind);
    KINDS
        .iter()
        .find(|(_, each, _)| *each == plain)
        .map_or_else(|| "ignore".to_owned(), |(value, _, _)| (*value).to_owned())
}

/// `kind` with its unit left as the person's.
fn without_unit(kind: ColumnKind) -> ColumnKind {
    if let ColumnKind::Fuel { .. } = kind {
        ColumnKind::Fuel { unit: None }
    } else if let ColumnKind::Price { .. } = kind {
        ColumnKind::Price { unit: None }
    } else if let ColumnKind::Reading { meter, .. } = kind {
        ColumnKind::Reading { meter, unit: None }
    } else {
        kind
    }
}

/// The kind a select's value is; a meter's or field's unit starts as the person's.
fn kind_from(value: &str) -> Option<ColumnKind> {
    if let Some(id) = value.strip_prefix("meter:") {
        return id
            .parse()
            .ok()
            .map(|meter| ColumnKind::Reading { meter, unit: None });
    }
    if let Some(id) = value.strip_prefix("field:") {
        return id.parse().ok().map(|field| ColumnKind::Field { field });
    }
    KINDS
        .iter()
        .find(|(each, _, _)| *each == value)
        .map(|(_, kind, _)| *kind)
}

/// Every kind a column of this vehicle can be: each value and its name.
fn kind_options(
    meters: &[(MeterId, Meter)],
    fields: &[(CustomFieldId, CustomField)],
) -> Vec<(String, String)> {
    let named = |(value, _, name): &(&str, ColumnKind, MessageId)| ((*value).to_owned(), tr(*name));
    let mut options: Vec<(String, String)> = KINDS[..METERS_AT].iter().map(named).collect();
    options.extend(
        meters
            .iter()
            .filter(|(_, meter)| meter.formula.is_none())
            .map(|(id, meter)| (format!("meter:{id}"), meter.name.as_str().to_owned())),
    );
    options.extend(KINDS[METERS_AT..].iter().map(named));
    options.extend(
        fields
            .iter()
            .filter(|(_, field)| {
                field.enabled && !matches!(field.kind, FieldKind::Calculated { .. })
            })
            .map(|(id, field)| (format!("field:{id}"), field.label.as_str().to_owned())),
    );
    options
}

/// The units a column of `kind` can be in, as select values and names (the person's own
/// first, as the empty value); none for a column without one.
fn unit_options(kind: ColumnKind, meters: &[(MeterId, Meter)]) -> Vec<(&'static str, MessageId)> {
    let distance = if let ColumnKind::Reading { meter, .. } = kind {
        meters
            .iter()
            .any(|(id, each)| *id == meter && each.dimension == MeterDimension::Distance)
    } else {
        false
    };
    let volume = matches!(kind, ColumnKind::Fuel { .. } | ColumnKind::Price { .. });
    let mut options = Vec::new();
    if distance || volume {
        options.push(("", messages::FUEL_IMPORT_UNIT_MINE));
    }
    if distance {
        options.extend([
            ("mi", messages::UNIT_ABBR_MI),
            ("km", messages::UNIT_ABBR_KM),
        ]);
    }
    if volume {
        options.extend([
            ("gal", messages::UNIT_ABBR_GAL),
            ("gal-uk", messages::UNIT_ABBR_GAL_UK),
            ("l", messages::UNIT_ABBR_L),
        ]);
    }
    options
}

/// A column's unit as its select's value.
fn unit_value(kind: ColumnKind) -> &'static str {
    let volume = |unit: Option<VolumeUnit>| match unit {
        Some(VolumeUnit::UsGallons) => "gal",
        Some(VolumeUnit::ImperialGallons) => "gal-uk",
        Some(VolumeUnit::Liters) => "l",
        None => "",
    };
    if let ColumnKind::Fuel { unit } | ColumnKind::Price { unit } = kind {
        return volume(unit);
    }
    if let ColumnKind::Reading { unit, .. } = kind {
        return match unit {
            Some(DistanceUnit::Miles) => "mi",
            Some(DistanceUnit::Kilometers) => "km",
            None => "",
        };
    }
    ""
}

/// `kind` in the unit a select's `value` is.
fn with_unit(kind: ColumnKind, value: &str) -> ColumnKind {
    let volume = match value {
        "gal" => Some(VolumeUnit::UsGallons),
        "gal-uk" => Some(VolumeUnit::ImperialGallons),
        "l" => Some(VolumeUnit::Liters),
        _ => None,
    };
    let distance = match value {
        "mi" => Some(DistanceUnit::Miles),
        "km" => Some(DistanceUnit::Kilometers),
        _ => None,
    };
    if let ColumnKind::Fuel { .. } = kind {
        ColumnKind::Fuel { unit: volume }
    } else if let ColumnKind::Price { .. } = kind {
        ColumnKind::Price { unit: volume }
    } else if let ColumnKind::Reading { meter, .. } = kind {
        ColumnKind::Reading {
            meter,
            unit: distance,
        }
    } else {
        kind
    }
}

// --- The settings for every row -----------------------------------------------------------------

/// A date order's select value and name.
const ORDERS: [(&str, DateOrder, MessageId); 3] = [
    (
        "mdy",
        DateOrder::MonthDayYear,
        messages::FUEL_IMPORT_ORDER_MDY,
    ),
    (
        "dmy",
        DateOrder::DayMonthYear,
        messages::FUEL_IMPORT_ORDER_DMY,
    ),
    (
        "ymd",
        DateOrder::YearMonthDay,
        messages::FUEL_IMPORT_ORDER_YMD,
    ),
];

/// A date order's select value.
fn order_value(order: DateOrder) -> &'static str {
    ORDERS
        .iter()
        .find(|(_, each, _)| *each == order)
        .map_or("mdy", |(value, _, _)| value)
}

/// Where the rows with no place, or none found, were.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum PlaceChoice {
    /// Nowhere: they're left out.
    #[default]
    None,
    /// One of the person's saved places.
    Saved(SavedPlaceId),
    /// A town typed: city, state or province, and country code.
    Typed(String, String, String),
}

/// The place choice as its select's value.
fn place_value(choice: &PlaceChoice) -> String {
    match choice {
        PlaceChoice::None => "none".to_owned(),
        PlaceChoice::Saved(id) => id.to_string(),
        PlaceChoice::Typed(..) => "typed".to_owned(),
    }
}

/// The place for rows without one, as the event's location; `None` if there's none, or a
/// typed one isn't complete.
fn chosen_location(
    choice: &PlaceChoice,
    saved: &[(SavedPlaceId, SavedPlace)],
) -> Option<EventLocation> {
    let location = |place: Place, source: LocationSource| EventLocation {
        place: Some(place),
        coordinates: None,
        accuracy_m: None,
        fix_time: None,
        source,
        place_name: None,
        saved_place: None,
        geocoder_version: None,
        missing_reason: None,
    };
    match choice {
        PlaceChoice::None => None,
        PlaceChoice::Saved(id) => {
            let (_, place) = saved.iter().find(|(each, _)| each == id)?;
            Some(EventLocation {
                coordinates: Some(place.coordinates),
                place_name: Some(place.name.clone()),
                saved_place: Some(*id),
                ..location(place.place.clone(), LocationSource::SavedPlace)
            })
        }
        PlaceChoice::Typed(city, region, country) => Place::parse(city, region, country)
            .ok()
            .map(|place| location(place, LocationSource::Manual)),
    }
}

/// What's chosen in step ② (and the rows fixed in step ③).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choices {
    /// What each column is.
    columns: Vec<ColumnKind>,
    /// The order the dates are written in.
    order: DateOrder,
    /// The currency when a row doesn't say.
    currency: CurrencyCode,
    /// Full tank unless a column says.
    full: bool,
    /// The time for rows with only a date (`12:00`).
    time: String,
    /// The place for rows with none.
    place: PlaceChoice,
    /// The rows fixed by hand.
    fixed: Vec<FixedRow>,
}

impl Choices {
    /// As suggested for `file`, in `currency`.
    fn suggested(file: &FuelImportFile, currency: CurrencyCode) -> Self {
        Self {
            columns: file.columns.iter().map(|column| column.suggested).collect(),
            order: file
                .date_orders
                .first()
                .copied()
                .unwrap_or(DateOrder::MonthDayYear),
            currency,
            full: true,
            time: "12:00".to_owned(),
            place: PlaceChoice::None,
            fixed: Vec::new(),
        }
    }

    /// The settings to send for vehicle `asset`'s `file`, in `zone` when a place has none.
    fn settings(
        &self,
        file: &FuelImportFile,
        asset: domain::asset::AssetId,
        place: Option<EventLocation>,
        zone: TimeZone,
    ) -> FuelImportSettings {
        FuelImportSettings {
            asset,
            sheet: file.sheet,
            columns: self.columns.clone(),
            order: self.order,
            currency: self.currency,
            full_by_default: self.full,
            minutes: minutes(&self.time),
            zone,
            place,
            fixed: self.fixed.clone(),
        }
    }
}

/// `HH:MM` as minutes after midnight; noon if it isn't a time.
fn minutes(time: &str) -> u16 {
    time.split_once(':')
        .and_then(|(hour, minute)| {
            Some((
                hour.trim().parse::<u16>().ok()?,
                minute.trim().parse::<u16>().ok()?,
            ))
        })
        .filter(|(hour, minute)| *hour < 24 && *minute < 60)
        .map_or(720, |(hour, minute)| hour * 60 + minute)
}

/// `fixed` with row `row`'s values as `values` (replacing an earlier fix).
fn with_fix(fixed: &[FixedRow], row: usize, values: Vec<String>) -> Vec<FixedRow> {
    let mut fixed: Vec<FixedRow> = fixed
        .iter()
        .filter(|each| each.row != row)
        .cloned()
        .collect();
    fixed.push(FixedRow { row, values });
    fixed.sort_by_key(|each| each.row);
    fixed
}

// --- The check and what wasn't imported --------------------------------------------------------

/// A line of the rows that won't go in: one row (it can be fixed), or a run of rows already
/// here.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TroubleLine {
    /// One row.
    One(RowTrouble),
    /// Rows `first` to `last`, each already here.
    AlreadyHere { first: usize, last: usize },
}

/// The rows that won't go in, a run of rows already here in one line.
fn trouble_lines(troubles: &[RowTrouble]) -> Vec<TroubleLine> {
    let mut lines: Vec<TroubleLine> = Vec::new();
    for trouble in troubles {
        let here = trouble.problem == messages::FUEL_IMPORT_ALREADY_HERE;
        if here
            && let Some(TroubleLine::AlreadyHere { last, .. }) = lines.last_mut()
            && *last + 1 == trouble.row
        {
            *last = trouble.row;
            continue;
        }
        lines.push(if here {
            TroubleLine::AlreadyHere {
                first: trouble.row,
                last: trouble.row,
            }
        } else {
            TroubleLine::One(trouble.clone())
        });
    }
    lines
}

/// Why `trouble` won't go in: its column's heading first, if it's one.
fn why(trouble: &RowTrouble, headings: &[String]) -> String {
    let column = trouble
        .column
        .and_then(|at| headings.get(at))
        .filter(|heading| !heading.is_empty());
    match column {
        Some(heading) => format!(
            "{} {}",
            tr_with(
                messages::FUEL_IMPORT_IN_COLUMN,
                &[("column", MessageArg::from(heading.as_str()))]
            ),
            tr(trouble.problem)
        ),
        None => tr(trouble.problem),
    }
}

/// A line's text.
fn line_text(line: &TroubleLine, headings: &[String]) -> String {
    match line {
        TroubleLine::One(trouble) => tr_with(
            messages::FUEL_IMPORT_ROW,
            &[
                ("row", count(trouble.row)),
                ("why", MessageArg::from(why(trouble, headings).as_str())),
            ],
        ),
        TroubleLine::AlreadyHere { first, last } if first == last => tr_with(
            messages::FUEL_IMPORT_ROW,
            &[
                ("row", count(*first)),
                (
                    "why",
                    MessageArg::from(tr(messages::FUEL_IMPORT_ALREADY_HERE).as_str()),
                ),
            ],
        ),
        TroubleLine::AlreadyHere { first, last } => tr_with(
            messages::FUEL_IMPORT_ROWS,
            &[
                ("first", count(*first)),
                ("last", count(*last)),
                (
                    "why",
                    MessageArg::from(tr(messages::FUEL_IMPORT_ALREADY_HERE).as_str()),
                ),
            ],
        ),
    }
}

/// The rows not imported, as a file: its name and its text.
fn not_imported_file(
    vehicle: &str,
    headings: &[String],
    troubles: &[RowTrouble],
) -> (String, String) {
    let name = tr_with(
        messages::FUEL_IMPORT_FILE_NAME,
        &[("vehicle", MessageArg::from(vehicle))],
    );
    let text = not_imported_csv(
        headings,
        troubles,
        &tr(messages::FUEL_IMPORT_WHY_HEADING),
        |trouble| why(trouble, headings),
    );
    (format!("{name}.csv"), text)
}

/// What to say about an answer that isn't the next step.
fn outcome_message(outcome: &FuelImportOutcome) -> MessageId {
    match outcome {
        FuelImportOutcome::Refused { problem } => problem.message(),
        FuelImportOutcome::NotAllowed => messages::FUEL_IMPORT_NOT_ALLOWED,
        FuelImportOutcome::NotFound => messages::FUEL_IMPORT_NO_SUCH_VEHICLE,
        FuelImportOutcome::File { .. }
        | FuelImportOutcome::Checked { .. }
        | FuelImportOutcome::Imported { .. }
        | FuelImportOutcome::Unavailable => messages::IMPORT_UNAVAILABLE,
    }
}

/// A `2024-03-14` date as the person writes dates.
fn date_shown(date: &str, units: &Preferences) -> String {
    domain::dates::CalendarDate::parse(date).map_or_else(
        |_| date.to_owned(),
        |date| super::documents::date_text(&date, units),
    )
}

/// Whether the person sees **⬆ Import fuel-ups…**: a Maintainer on the vehicle (`allowed`, what
/// they may do on it), in Maintainer mode or above, while it `takes_new_records`.
pub(super) fn may_import(
    allowed: domain::access::Permissions,
    mode: domain::access::ActiveMode,
    takes_new_records: bool,
) -> bool {
    takes_new_records && allowed.allows(mode, domain::access::AssetAction::ManageEvents)
}

// --- The screens ---------------------------------------------------------------------------------

/// Where the import is.
#[derive(Debug, Clone, PartialEq)]
enum Stage {
    /// Choosing the file.
    Picking,
    /// Sending and reading it.
    Reading,
    /// Step ②: the columns.
    Columns(Box<FuelImportFile>),
    /// Checking the rows.
    Checking(Box<FuelImportFile>),
    /// Step ③: what importing would do.
    Checked(Box<FuelImportFile>, Box<FuelImportCheck>),
    /// Writing them.
    Importing(Box<FuelImportFile>, Box<FuelImportCheck>),
    /// Step ④: done.
    Done {
        imported: usize,
        headings: Vec<String>,
        not_imported: Vec<RowTrouble>,
    },
}

/// The Fuel tab's **⬆ Import fuel-ups…** (`may_import`: a Maintainer on the vehicle, in
/// Maintainer mode or above; off while offline), and the steps once it's pressed.
/// `on_imported` runs when fuel-ups went in and the steps are closed.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(super) fn FuelImport(
    view: AssetView,
    may_import: bool,
    on_imported: EventHandler<()>,
) -> Element {
    let mut open = use_signal(|| false);
    if !may_import {
        return rsx! {};
    }
    let offline = crate::ui::offline::is_offline_now();
    rsx! {
        if open() {
            section { class: "backup-section fuel-import",
                h2 { class: "section-heading", {tr(messages::FUEL_IMPORT_HEADING)} }
                Steps {
                    view,
                    on_close: move |imported: bool| {
                        open.set(false);
                        if imported {
                            on_imported.call(());
                        }
                    },
                }
            }
        } else {
            div { class: "form-buttons fuel-import-start",
                button {
                    class: "secondary-button needs-server",
                    r#type: "button",
                    disabled: offline,
                    title: crate::ui::offline::needs_server_note(),
                    onclick: move |_| open.set(true),
                    {tr(messages::FUEL_IMPORT_BUTTON)}
                }
            }
        }
    }
}

/// The four steps.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn Steps(view: AssetView, on_close: EventHandler<bool>) -> Element {
    let asset = view.id;
    let units = use_units();
    let zone = super::squawks::use_device_zone();
    let mut stage = use_signal(|| Stage::Picking);
    let mut problem = use_signal(|| None::<MessageId>);
    let mut choices = use_signal(|| None::<Choices>);
    let saved = use_resource(|| async {
        match data::get_places().await {
            Ok(PlacesOutcome::Places { places }) => places,
            _ => Vec::new(),
        }
    });
    let saved_places = move || saved().unwrap_or_default();

    // A sheet read: step ②, or back where it was with why not.
    let mut take_file = move |outcome: FuelImportOutcome, otherwise: Stage| {
        let FuelImportOutcome::File { file } = outcome else {
            problem.set(Some(outcome_message(&outcome)));
            stage.set(otherwise);
            return;
        };
        choices.set(Some(Choices::suggested(&file, units().currency)));
        problem.set(None);
        stage.set(Stage::Columns(file));
    };
    let mut picked = move |files: Vec<dioxus::html::FileData>| {
        let Some(file) = files.into_iter().next() else {
            return;
        };
        problem.set(None);
        stage.set(Stage::Reading);
        spawn(async move {
            let answer = match file.read_bytes().await {
                Ok(bytes) => data::upload_fuel_ups(asset, bytes.to_vec()).await,
                Err(error) => Err(error.to_string()),
            };
            match answer {
                Ok(outcome) => take_file(outcome, Stage::Picking),
                Err(error) => {
                    tracing::warn!(target: domain::log_area::UI, error, "couldn't send fuel-ups to import");
                    problem.set(Some(messages::IMPORT_UNAVAILABLE));
                    stage.set(Stage::Picking);
                }
            }
        });
    };
    let mut pick_sheet = move |file: Box<FuelImportFile>, sheet: usize| {
        stage.set(Stage::Reading);
        spawn(async move {
            if let Ok(outcome) = data::read_fuel_import(file.upload.clone(), asset, sheet).await {
                take_file(outcome, Stage::Columns(file));
            } else {
                problem.set(Some(messages::IMPORT_UNAVAILABLE));
                stage.set(Stage::Columns(file));
            }
        });
    };
    let mut run_check = move |file: Box<FuelImportFile>| {
        let Some(chosen) = choices() else { return };
        let settings = chosen.settings(
            &file,
            asset,
            chosen_location(&chosen.place, &saved_places()),
            zone(),
        );
        problem.set(None);
        stage.set(Stage::Checking(file.clone()));
        spawn(async move {
            match data::check_fuel_import(file.upload.clone(), settings).await {
                Ok(FuelImportOutcome::Checked { check }) => stage.set(Stage::Checked(file, check)),
                Ok(other) => {
                    problem.set(Some(outcome_message(&other)));
                    stage.set(Stage::Columns(file));
                }
                Err(_) => {
                    problem.set(Some(messages::IMPORT_UNAVAILABLE));
                    stage.set(Stage::Columns(file));
                }
            }
        });
    };
    let mut run_import = move |file: Box<FuelImportFile>, check: Box<FuelImportCheck>| {
        let Some(chosen) = choices() else { return };
        let settings = chosen.settings(
            &file,
            asset,
            chosen_location(&chosen.place, &saved_places()),
            zone(),
        );
        problem.set(None);
        stage.set(Stage::Importing(file.clone(), check.clone()));
        spawn(async move {
            match data::import_fuel_ups(file.upload.clone(), settings).await {
                Ok(FuelImportOutcome::Imported {
                    imported,
                    headings,
                    not_imported,
                }) => {
                    stage.set(Stage::Done {
                        imported,
                        headings,
                        not_imported,
                    });
                }
                Ok(other) => {
                    problem.set(Some(outcome_message(&other)));
                    stage.set(Stage::Checked(file, check));
                }
                Err(_) => {
                    problem.set(Some(messages::IMPORT_UNAVAILABLE));
                    stage.set(Stage::Checked(file, check));
                }
            }
        });
    };

    let step = match stage() {
        Stage::Picking | Stage::Reading => 1,
        Stage::Columns(_) | Stage::Checking(_) => 2,
        Stage::Checked(..) | Stage::Importing(..) => 3,
        Stage::Done { .. } => 4,
    };
    let body = match stage() {
        Stage::Picking | Stage::Reading => {
            let busy = stage() == Stage::Reading;
            rsx! {
                div { class: "with-info",
                    p { class: "muted-note", {tr(messages::FUEL_IMPORT_INTRO)} }
                    super::InfoButton { info: Info::FuelImport }
                }
                label { class: "sheet-choice",
                    input {
                        r#type: "file",
                        accept: ".csv,.xlsx,text/csv,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                        disabled: busy,
                        onchange: move |event| picked(event.files()),
                    }
                    span { class: "sheet-choice-label", {tr(messages::FUEL_IMPORT_PICK)} }
                    span { class: "sheet-choice-hint", {tr(messages::FUEL_IMPORT_PICK_HINT)} }
                }
                if busy {
                    p { class: "muted-note", role: "status", {tr(messages::FUEL_IMPORT_READING)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", disabled: busy, onclick: move |_| on_close.call(false), {tr(messages::ACTION_CANCEL)} }
                }
            }
        }
        Stage::Columns(file) | Stage::Checking(file) => {
            let busy = matches!(stage(), Stage::Checking(_));
            let next = file.clone();
            let sheets = file.clone();
            rsx! {
                ColumnsStep {
                    file,
                    view,
                    choices,
                    saved: saved_places(),
                    busy,
                    on_sheet: move |sheet: usize| pick_sheet(sheets.clone(), sheet),
                }
                if busy {
                    p { class: "muted-note", role: "status", {tr(messages::FUEL_IMPORT_CHECKING)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", disabled: busy, onclick: move |_| on_close.call(false), {tr(messages::ACTION_CANCEL)} }
                    button {
                        class: "primary-button",
                        r#type: "button",
                        disabled: busy || choices().is_none_or(|chosen| !missing_columns(&chosen.columns).is_empty()),
                        onclick: move |_| run_check(next.clone()),
                        {tr(messages::IMPORT_NEXT)}
                    }
                }
            }
        }
        Stage::Checked(file, check) | Stage::Importing(file, check) => {
            let busy = matches!(stage(), Stage::Importing(..));
            let back = file.clone();
            let again = file.clone();
            let go = (file.clone(), check.clone());
            let ready = check.ready;
            rsx! {
                CheckStep {
                    file,
                    check,
                    choices,
                    busy,
                    on_fixed: move |()| run_check(again.clone()),
                }
                if busy {
                    p { class: "muted-note", role: "status", {tr(messages::FUEL_IMPORT_IMPORTING)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", disabled: busy, onclick: move |_| stage.set(Stage::Columns(back.clone())), {tr(messages::IMPORT_BACK)} }
                    button {
                        class: "primary-button",
                        r#type: "button",
                        disabled: busy || ready == 0,
                        onclick: move |_| run_import(go.0.clone(), go.1.clone()),
                        {tr_with(messages::FUEL_IMPORT_ACTION, &[("count", count(ready))])}
                    }
                }
            }
        }
        Stage::Done {
            imported,
            headings,
            not_imported,
        } => rsx! {
            DoneStep {
                vehicle: view.asset.name.as_str().to_owned(),
                imported,
                headings,
                not_imported,
                on_close: move |()| on_close.call(imported > 0),
            }
        },
    };
    rsx! {
        if step < 4 {
            p { class: "muted-note", {tr_with(messages::FUEL_IMPORT_STEP, &[("step", MessageArg::from(i64::from(step)))])} }
        }
        {body}
        if let Some(message) = problem() {
            p { class: "form-error", role: "alert", {tr(message)} }
        }
    }
}

/// Step ②: what each column is, and the settings for every row.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ColumnsStep(
    file: Box<FuelImportFile>,
    view: AssetView,
    choices: Signal<Option<Choices>>,
    saved: Vec<(SavedPlaceId, SavedPlace)>,
    busy: bool,
    on_sheet: EventHandler<usize>,
) -> Element {
    let units = use_units();
    let Some(chosen) = choices() else {
        return rsx! {};
    };
    let mut change = move |update: &dyn Fn(&mut Choices)| {
        choices.with_mut(|chosen| {
            if let Some(chosen) = chosen {
                update(chosen);
            }
        });
    };
    let options = kind_options(&view.meters, &view.fields);
    let missing = missing_columns(&chosen.columns);
    let orders_found = file.date_orders.clone();
    rsx! {
        if file.sheets.len() > 1 {
            label { class: "field",
                span { class: "field-label", {tr(messages::FUEL_IMPORT_SHEET)} }
                select {
                    class: "field-input",
                    disabled: busy,
                    onchange: move |event| {
                        if let Ok(sheet) = event.value().parse::<usize>() {
                            on_sheet.call(sheet);
                        }
                    },
                    for (at, name) in file.sheets.iter().enumerate() {
                        option { key: "{at}", value: "{at}", selected: at == file.sheet, {name.clone()} }
                    }
                }
            }
        }
        p { class: "muted-note", {tr_with(messages::FUEL_IMPORT_ROWS_IN_FILE, &[("count", count(file.rows))])} }
        div { class: "log-table-scroll",
            table { class: "report-table fuel-import-columns",
                thead {
                    tr {
                        th { {tr(messages::FUEL_IMPORT_COLUMN)} }
                        th { {tr(messages::FUEL_IMPORT_FIRST_VALUES)} }
                        th { {tr(messages::FUEL_IMPORT_AS)} }
                        th { {tr(messages::FUEL_IMPORT_UNIT)} }
                    }
                }
                tbody {
                    for (at, column) in file.columns.iter().enumerate() {
                        ColumnRow {
                            key: "{at}",
                            at,
                            heading: column.heading.clone(),
                            samples: column.samples.join(", "),
                            kind: chosen.columns.get(at).copied().unwrap_or(ColumnKind::Ignore),
                            options: options.clone(),
                            meters: view.meters.clone(),
                            choices,
                        }
                    }
                }
            }
        }
        for message in missing {
            p { key: "{message.as_str()}", class: "form-error", role: "alert", {tr(message)} }
        }
        h3 { class: "section-heading", {tr(messages::FUEL_IMPORT_EVERY_ROW)} }
        label { class: "field",
            span { class: "field-label", {tr(messages::FUEL_IMPORT_DATES)} }
            select {
                class: "field-input",
                onchange: move |event| {
                    let value = event.value();
                    if let Some((_, order, _)) = ORDERS.iter().find(|(each, _, _)| *each == value) {
                        let order = *order;
                        change(&move |chosen: &mut Choices| chosen.order = order);
                    }
                },
                for (value, _, name) in ORDERS {
                    option { key: "{value}", value, selected: order_value(chosen.order) == value, {tr(name)} }
                }
            }
            if orders_found.len() == 1 {
                span { class: "muted-note", {tr(messages::FUEL_IMPORT_ORDER_FOUND)} }
            } else if orders_found.len() > 1 {
                span { class: "muted-note", {tr(messages::FUEL_IMPORT_ORDER_ASK)} }
            }
        }
        label { class: "field",
            span { class: "field-label", {tr(messages::FUEL_IMPORT_CURRENCY)} }
            select {
                class: "field-input",
                onchange: move |event| {
                    if let Ok(currency) = CurrencyCode::parse(&event.value()) {
                        change(&move |chosen: &mut Choices| chosen.currency = currency);
                    }
                },
                for code in CurrencyCode::menu(units().currency, chosen.currency) {
                    option { key: "{code.as_str()}", value: code.as_str(), selected: code == chosen.currency, {code.as_str().to_owned()} }
                }
            }
        }
        label { class: "check",
            input {
                r#type: "checkbox",
                checked: chosen.full,
                onchange: move |event: FormEvent| {
                    let full = event.checked();
                    change(&move |chosen: &mut Choices| chosen.full = full);
                },
            }
            span { {tr(messages::FUEL_IMPORT_FULL)} }
        }
        label { class: "field",
            span { class: "field-label", {tr(messages::FUEL_IMPORT_TIME)} }
            input {
                class: "field-input",
                r#type: "time",
                value: chosen.time,
                oninput: move |event| {
                    let time = event.value();
                    change(&move |chosen: &mut Choices| chosen.time.clone_from(&time));
                },
            }
            span { class: "muted-note", {tr(messages::FUEL_IMPORT_TIME_NOTE)} }
        }
        PlaceForRows { choices, saved }
    }
}

/// One column's row in step ②: its heading, first values, what it is, and its unit.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ColumnRow(
    at: usize,
    heading: String,
    samples: String,
    kind: ColumnKind,
    options: Vec<(String, String)>,
    meters: Vec<(MeterId, Meter)>,
    choices: Signal<Option<Choices>>,
) -> Element {
    let mut set = move |kind: ColumnKind| {
        choices.with_mut(|chosen| {
            if let Some(column) = chosen
                .as_mut()
                .and_then(|chosen| chosen.columns.get_mut(at))
            {
                *column = kind;
            }
        });
    };
    let units = unit_options(kind, &meters);
    let current = kind_value(kind);
    rsx! {
        tr {
            th { scope: "row", {heading} }
            td { class: "muted-note", {samples} }
            td {
                select {
                    class: "field-input",
                    onchange: move |event| {
                        if let Some(picked) = kind_from(&event.value()) {
                            set(picked);
                        }
                    },
                    for (value, name) in options {
                        option { key: "{value}", selected: value == current, value: "{value}", {name} }
                    }
                }
            }
            td {
                if !units.is_empty() {
                    select {
                        class: "field-input",
                        onchange: move |event| set(with_unit(kind, &event.value())),
                        for (value, name) in units {
                            option { key: "{value}", value, selected: unit_value(kind) == value, {tr(name)} }
                        }
                    }
                }
            }
        }
    }
}

/// The place for rows with none, or none found: none, a saved place, or a town typed.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn PlaceForRows(
    choices: Signal<Option<Choices>>,
    saved: Vec<(SavedPlaceId, SavedPlace)>,
) -> Element {
    let Some(chosen) = choices() else {
        return rsx! {};
    };
    let mut set = move |place: PlaceChoice| {
        choices.with_mut(|chosen| {
            if let Some(chosen) = chosen {
                chosen.place = place;
            }
        });
    };
    let current = place_value(&chosen.place);
    let typed = match &chosen.place {
        PlaceChoice::Typed(city, region, country) => {
            Some((city.clone(), region.clone(), country.clone()))
        }
        PlaceChoice::None | PlaceChoice::Saved(_) => None,
    };
    let saved_ids: Vec<SavedPlaceId> = saved.iter().map(|(id, _)| *id).collect();
    rsx! {
        label { class: "field",
            span { class: "field-label", {tr(messages::FUEL_IMPORT_PLACE)} }
            select {
                class: "field-input",
                onchange: move |event| {
                    let value = event.value();
                    let picked = match value.as_str() {
                        "none" => PlaceChoice::None,
                        "typed" => PlaceChoice::Typed(String::new(), String::new(), String::new()),
                        id => id
                            .parse::<SavedPlaceId>()
                            .ok()
                            .filter(|id| saved_ids.contains(id))
                            .map_or(PlaceChoice::None, PlaceChoice::Saved),
                    };
                    set(picked);
                },
                option { value: "none", selected: current == "none", {tr(messages::FUEL_IMPORT_PLACE_NONE)} }
                for (id, place) in saved.iter() {
                    option {
                        key: "{id}",
                        value: "{id}",
                        selected: current == id.to_string(),
                        {format!("{} · {}", place.name.as_str(), crate::ui::location::place_text(&place.place))}
                    }
                }
                option { value: "typed", selected: current == "typed", {tr(messages::FUEL_IMPORT_PLACE_TYPED)} }
            }
        }
        if let Some((city, region, country)) = typed {
            div { class: "field-row",
                label { class: "field",
                    span { class: "field-label", {tr(messages::PLACE_CITY)} }
                    input {
                        class: "field-input",
                        autocomplete: "off",
                        value: city.clone(),
                        oninput: {
                            let (region, country) = (region.clone(), country.clone());
                            move |event: FormEvent| set(PlaceChoice::Typed(event.value(), region.clone(), country.clone()))
                        },
                    }
                }
                label { class: "field",
                    span { class: "field-label", {tr(messages::PLACE_REGION)} }
                    input {
                        class: "field-input",
                        autocomplete: "off",
                        value: region.clone(),
                        oninput: {
                            let (city, country) = (city.clone(), country.clone());
                            move |event: FormEvent| set(PlaceChoice::Typed(city.clone(), event.value(), country.clone()))
                        },
                    }
                }
                label { class: "field",
                    span { class: "field-label", {tr(messages::PLACE_COUNTRY_CODE)} }
                    input {
                        class: "field-input mono",
                        autocomplete: "off",
                        maxlength: "2",
                        value: country,
                        oninput: move |event: FormEvent| set(PlaceChoice::Typed(city.clone(), region.clone(), event.value())),
                    }
                }
            }
        }
    }
}

/// Step ③: how many are ready, the places matched, and each row that won't go in, with
/// **Fix…**.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn CheckStep(
    file: Box<FuelImportFile>,
    check: Box<FuelImportCheck>,
    choices: Signal<Option<Choices>>,
    busy: bool,
    on_fixed: EventHandler<()>,
) -> Element {
    let units = use_units();
    let mut fixing = use_signal(|| None::<(usize, Vec<String>)>);
    let headings: Vec<String> = file
        .columns
        .iter()
        .map(|column| column.heading.clone())
        .collect();
    let found = check
        .places
        .iter()
        .filter(|place| place.place.is_some())
        .count();
    let fixed = choices().map_or(0, |chosen| chosen.fixed.len());
    let lines = trouble_lines(&check.troubles);
    rsx! {
        p { class: "dialog-text", role: "status",
            {tr_with(messages::FUEL_IMPORT_READY, &[("count", count(check.ready))])}
        }
        if let Some((first, last)) = check.span.clone() {
            p { class: "muted-note",
                {tr_with(messages::FUEL_IMPORT_SPAN, &[
                    ("first", MessageArg::from(date_shown(&first, &units()).as_str())),
                    ("last", MessageArg::from(date_shown(&last, &units()).as_str())),
                ])}
            }
        }
        if !check.places.is_empty() {
            details { class: "fuel-import-places",
                summary {
                    {tr_with(messages::FUEL_IMPORT_PLACES_FOUND, &[("found", count(found)), ("count", count(check.places.len()))])}
                }
                ul {
                    for place in check.places.iter() {
                        li { key: "{place.text}",
                            {tr_with(messages::FUEL_IMPORT_PLACE_ROWS, &[
                                ("text", MessageArg::from(place.text.as_str())),
                                ("place", MessageArg::from(place.place.as_ref().map_or_else(|| tr(messages::FUEL_IMPORT_PLACE_MISSING), crate::ui::location::place_text).as_str())),
                                ("count", count(place.rows)),
                            ])}
                        }
                    }
                }
            }
        }
        for message in check.missing.iter() {
            p { key: "{message.as_str()}", class: "form-error", role: "alert", {tr(*message)} }
        }
        if fixed > 0 {
            p { class: "muted-note", {tr_with(messages::FUEL_IMPORT_FIXED, &[("count", count(fixed))])} }
        }
        if !check.troubles.is_empty() {
            p { class: "dialog-text", {tr_with(messages::FUEL_IMPORT_WONT, &[("count", count(check.troubles.len()))])} }
            ul { class: "fuel-import-troubles",
                for (at, line) in lines.iter().enumerate() {
                    li { key: "{at}",
                        span { {line_text(line, &headings)} }
                        if let TroubleLine::One(trouble) = line {
                            {
                                let row = trouble.row;
                                let values = trouble.values.clone();
                                rsx! {
                                    button {
                                        class: "link-button",
                                        r#type: "button",
                                        disabled: busy,
                                        onclick: move |_| fixing.set(Some((row, values.clone()))),
                                        {tr(messages::FUEL_IMPORT_FIX)}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some((row, values)) = fixing() {
            FixRow {
                row,
                values,
                headings,
                on_cancel: move |()| fixing.set(None),
                on_save: move |values: Vec<String>| {
                    fixing.set(None);
                    choices.with_mut(|chosen| {
                        if let Some(chosen) = chosen {
                            chosen.fixed = with_fix(&chosen.fixed, row, values);
                        }
                    });
                    on_fixed.call(());
                },
            }
        }
    }
}

/// A row's values to correct by hand, under the file's headings.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn FixRow(
    row: usize,
    values: Vec<String>,
    headings: Vec<String>,
    on_cancel: EventHandler<()>,
    on_save: EventHandler<Vec<String>>,
) -> Element {
    let mut edited = use_signal(|| {
        let mut values = values.clone();
        values.resize(headings.len(), String::new());
        values
    });
    rsx! {
        div { class: "fuel-import-fix",
            h3 { class: "section-heading", {tr_with(messages::FUEL_IMPORT_FIX_HEADING, &[("row", count(row))])} }
            for (at, heading) in headings.iter().enumerate() {
                label { key: "{at}", class: "field",
                    span { class: "field-label", {heading.clone()} }
                    input {
                        class: "field-input",
                        autocomplete: "off",
                        value: edited().get(at).cloned().unwrap_or_default(),
                        oninput: move |event: FormEvent| {
                            let value = event.value();
                            edited.with_mut(|values| {
                                if let Some(cell) = values.get_mut(at) {
                                    *cell = value;
                                }
                            });
                        },
                    }
                }
            }
            div { class: "form-buttons",
                button { class: "secondary-button", r#type: "button", onclick: move |_| on_cancel.call(()), {tr(messages::ACTION_CANCEL)} }
                button { class: "primary-button", r#type: "button", onclick: move |_| on_save.call(edited()), {tr(messages::FUEL_IMPORT_CHECK_AGAIN)} }
            }
        }
    }
}

/// Step ④: how many went in, and the rows not imported to save.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn DoneStep(
    vehicle: String,
    imported: usize,
    headings: Vec<String>,
    not_imported: Vec<RowTrouble>,
    on_close: EventHandler<()>,
) -> Element {
    let mut saved = use_signal(|| None::<MessageId>);
    let left = not_imported.len();
    let save = move |_| {
        let (name, text) = not_imported_file(&vehicle, &headings, &not_imported);
        spawn(async move {
            let result = crate::save_file::save(&name, "text/csv", text.as_bytes()).await;
            saved.set(match result {
                crate::save_file::Saved::Saved => Some(messages::FUEL_IMPORT_SAVED),
                crate::save_file::Saved::Cancelled => None,
                crate::save_file::Saved::Failed(error) => {
                    tracing::warn!(target: domain::log_area::UI, error, "couldn't save the rows not imported");
                    Some(messages::FUEL_IMPORT_SAVE_FAILED)
                }
            });
        });
    };
    rsx! {
        p { class: "dialog-text", role: "status", {tr_with(messages::FUEL_IMPORT_DONE, &[("count", count(imported))])} }
        if imported > 0 {
            p { class: "muted-note", {tr(messages::FUEL_IMPORT_DONE_NOTE)} }
        }
        if left > 0 {
            div { class: "form-buttons",
                button { class: "secondary-button", r#type: "button", onclick: save, {tr_with(messages::FUEL_IMPORT_DOWNLOAD, &[("count", count(left))])} }
            }
            p { class: "muted-note", {tr(messages::FUEL_IMPORT_DOWNLOAD_NOTE)} }
            if let Some(message) = saved() {
                p { class: "muted-note", role: "status", {tr(message)} }
            }
        }
        div { class: "form-buttons",
            button { class: "primary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::FUEL_IMPORT_OPEN_FUEL)} }
        }
    }
}

#[cfg(test)]
mod tests;
