//! Reports → a vehicle (Phase 6 milestone 5; decision #092; sketch part 2A).
//!
//! - **The top, for every vehicle report:** back to Household costs, the vehicle picker (every
//!   vehicle the person can see, archived ones too), and the three reports' chips.
//! - **Costs:** a column per year (oldest on the left), its parts stacked fuel, maintenance &
//!   repairs, send-outs with a 2px gap between, a legend, the value axis in round steps of the
//!   person's currency, each column's total on top, and this year marked "so far"; then
//!   **Ownership** (bought, running costs since, sold, the distance over every reading, and the
//!   running cost per mile; the purchase price isn't in it); then the table by year (with
//!   distance, per mile, and records), and other currencies each on their own line.
//!
//! Worked out on the device from the vehicle's events (`domain::report::vehicle_costs`), as
//! the vehicle's own tabs are, offline too on a desktop with its copy.

use dioxus::prelude::*;
use domain::api::{AssetSummary, AssetsOutcome, EventsOutcome};
use domain::asset::AssetId;
use domain::dates::CalendarDate;
use domain::i18n::{MessageArg, messages};
use domain::lifecycle::Money;
use domain::location::TimeZone;
use domain::preferences::{CurrencyCode, DistanceUnit, Preferences};
use domain::quantity::{currency_decimals, show_money};
use domain::report::{CostCategory, VehicleCosts, YearCosts, local_year, vehicle_costs};
use domain::time::UnixMillis;

use super::{
    CATEGORIES, Report, amount, category_class, category_name, distance_text, per_heading, per_text,
};
use crate::data;
use crate::ui::chart::{Plot, YAxis, nice_ticks};
use crate::ui::routes::Route;
use crate::ui::units::use_units;
use crate::ui::{tr, tr_with};

/// The columns' drawing area.
const PLOT: Plot = Plot {
    width: 600.0,
    height: 240.0,
    left: 52.0,
    top: 28.0,
    bottom: 28.0,
};

/// The widest a column gets.
const MOST_WIDTH: f64 = 72.0;

/// One year's column: where it sits, its parts (bottom up), and its total's place.
#[derive(Debug, Clone, PartialEq)]
struct Column {
    /// The year.
    year: i32,
    /// Its left edge.
    x: f64,
    /// Its width.
    width: f64,
    /// Each category's part with an amount: its top and height.
    parts: Vec<(CostCategory, f64, f64)>,
    /// The year's total, in minor units.
    total: i64,
    /// The column's top (where its total's label goes above).
    top: f64,
}

/// `minor` in its currency's major units, for the scale.
#[expect(
    clippy::cast_precision_loss,
    reason = "money in minor units, far below 2^52"
)]
fn major(minor: i64, currency: CurrencyCode) -> f64 {
    minor as f64 / 10_f64.powi(i32::from(currency_decimals(currency)))
}

/// A count as a float, for positions.
fn as_f64(value: usize) -> f64 {
    f64::from(u32::try_from(value).unwrap_or(u32::MAX))
}

/// The columns for `years` (newest first, as the report lists them), oldest on the left, with
/// the value axis's ticks and range (from zero, in major units).
fn columns(years: &[YearCosts], currency: CurrencyCode) -> (Vec<Column>, Vec<f64>, (f64, f64)) {
    let most = years
        .iter()
        .map(|year| major(year.home.total().max(0), currency))
        .fold(0.0, f64::max);
    let (ticks, range) = nice_ticks(0.0, most.max(1.0), 4);
    let band = (PLOT.width - PLOT.left - 8.0) / as_f64(years.len().max(1));
    let width = (band * 0.6).min(MOST_WIDTH);
    let columns = years
        .iter()
        .rev()
        .enumerate()
        .map(|(index, year)| {
            let x = PLOT.left + band * (as_f64(index) + 0.5) - width / 2.0;
            let mut base = 0.0;
            let mut parts = Vec::new();
            for category in CATEGORIES {
                let value = major(amount(&year.home, category).max(0), currency);
                if value <= 0.0 {
                    continue;
                }
                let bottom = PLOT.y_at(base, range);
                base += value;
                let top = PLOT.y_at(base, range);
                // A 2px gap below each part but the first.
                let gap = if parts.is_empty() { 0.0 } else { 2.0 };
                parts.push((category, top, (bottom - top - gap).max(0.5)));
            }
            Column {
                year: year.year,
                x,
                width,
                parts,
                total: year.home.total(),
                top: PLOT.y_at(base, range),
            }
        })
        .collect();
    (columns, ticks, range)
}

/// A date as the person reads it, where `zone` says.
fn day(at: UnixMillis, zone: &TimeZone, units: &Preferences) -> String {
    domain::dates::utc_to_local(at, zone)
        .ok()
        .and_then(|(date, _)| CalendarDate::parse(&date).ok())
        .map(|date| super::super::documents::date_text(&date, units))
        .unwrap_or_default()
}

/// Bought or sold: "12 Jun 2019 · $18,500", without the price if it isn't recorded; "—" if it
/// wasn't.
fn when_and_price(
    event: Option<(UnixMillis, Option<Money>)>,
    zone: &TimeZone,
    units: &Preferences,
) -> String {
    event.map_or_else(
        || "—".to_owned(),
        |(at, price)| {
            let date = day(at, zone, units);
            price.map_or_else(
                || date.clone(),
                |price| {
                    format!(
                        "{date} · {}",
                        show_money(price.minor, price.currency, units.currency)
                    )
                },
            )
        },
    )
}

/// A vehicle's reports: the top, and the chosen one.
#[component]
pub(super) fn VehicleReports(asset: AssetId, report: Report) -> Element {
    let units = use_units();
    let vehicles = use_resource(move || async move {
        match data::get_garage().await {
            Ok(AssetsOutcome::Garage { view }) => view.assets,
            _ => Vec::new(),
        }
    });
    let list = vehicles.read().clone().unwrap_or_default();
    rsx! {
        section { class: "report",
            div { class: "report-head",
                Link { class: "link-button", to: Route::Reports {}, {tr(messages::REPORTS_BACK)} }
                VehiclePicker { asset, report, vehicles: list }
            }
            div { class: "filter-chips", role: "group",
                for each in Report::ALL {
                    Link {
                        key: "{each.slug()}",
                        class: if each == report { "chip-filter on" } else { "chip-filter" },
                        "aria-current": if each == report { "page" } else { "false" },
                        to: Route::VehicleReport { asset_id: asset.to_string(), report: each.slug().to_owned() },
                        {each.name()}
                    }
                }
            }
            match report {
                Report::Costs => rsx! { CostsReport { asset, units: units() } },
                Report::FuelTrends => rsx! { super::fuel::FuelTrendsReport { asset, units: units() } },
                Report::History => rsx! {
                    p { class: "placeholder", {tr(messages::PLACEHOLDER_COMING_SOON)} }
                },
            }
        }
    }
}

/// The vehicle picker: choosing one opens the same report for it.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn VehiclePicker(asset: AssetId, report: Report, vehicles: Vec<AssetSummary>) -> Element {
    let navigator = use_navigator();
    rsx! {
        select {
            class: "report-picker",
            "aria-label": tr(messages::REPORTS_VEHICLE),
            onchange: move |event| {
                if let Ok(chosen) = event.value().parse::<AssetId>() {
                    navigator.push(Route::VehicleReport { asset_id: chosen.to_string(), report: report.slug().to_owned() });
                }
            },
            for vehicle in vehicles {
                option {
                    key: "{vehicle.id}",
                    value: "{vehicle.id}",
                    selected: vehicle.id == asset,
                    {vehicle.asset.name.as_str().to_owned()}
                }
            }
        }
    }
}

/// 2A: the columns by year, Ownership, and the table.
#[component]
fn CostsReport(asset: AssetId, units: Preferences) -> Element {
    let costs = use_resource(move || async move {
        let zone = crate::ui::device_zone().await;
        let meters = match data::vehicle_page(asset).await {
            Ok(AssetsOutcome::Asset { view }) => view.meters,
            _ => return None,
        };
        match data::vehicle_events(asset).await {
            Ok(EventsOutcome::Events { events }) => Some((
                vehicle_costs(&events, &meters, units.currency),
                local_year(
                    domain::time::Clock::now(&crate::logging::SystemClock),
                    &zone,
                ),
                zone,
            )),
            _ => None,
        }
    });
    let loaded = costs.read().clone();
    match loaded {
        None => rsx! {},
        Some(None) => rsx! {
            p { class: "form-error", role: "alert", {tr(messages::REPORTS_UNAVAILABLE)} }
        },
        Some(Some((costs, this_year, zone))) => {
            if costs.years.is_empty() {
                rsx! { p { class: "placeholder", {tr(messages::REPORTS_NO_COSTS)} } }
            } else {
                rsx! {
                    YearColumns { years: costs.years.clone(), currency: units.currency, this_year }
                    OwnershipPanel { costs: costs.clone(), units, zone }
                    YearTable { costs, units, this_year }
                }
            }
        }
    }
}

/// A year's label: "2026", or "2026 (so far)" for this one.
fn year_label(year: i32, this_year: i32) -> String {
    if year == this_year {
        tr_with(
            messages::REPORTS_SO_FAR,
            &[("year", MessageArg::from(year.to_string().as_str()))],
        )
    } else {
        year.to_string()
    }
}

/// The columns by year, with the legend.
#[component]
fn YearColumns(years: Vec<YearCosts>, currency: CurrencyCode, this_year: i32) -> Element {
    let (columns, ticks, range) = columns(&years, currency);
    let money = move |minor: i64| show_money(minor, currency, currency);
    rsx! {
        div { class: "report-legend", "aria-hidden": "true",
            for category in CATEGORIES {
                span { key: "{category_class(category)}", class: "report-key",
                    span { class: "report-swatch {category_class(category)}" }
                    {category_name(category)}
                }
            }
        }
        svg {
            class: "report-columns chart",
            view_box: "0 0 {PLOT.width} {PLOT.height}",
            role: "img",
            "aria-label": tr(messages::REPORTS_COLUMNS_LABEL),
            YAxis { plot: PLOT, ticks, range, unit: currency.symbol(currency) }
            for column in columns {
                g { key: "{column.year}",
                    for (category, top, height) in column.parts.clone() {
                        rect {
                            key: "{category_class(category)}",
                            class: "{category_class(category)}",
                            x: "{column.x}",
                            y: "{top}",
                            width: "{column.width}",
                            height: "{height}",
                            title {
                                {format!("{} {}: {}", column.year, category_name(category), money(years.iter().find(|year| year.year == column.year).map_or(0, |year| amount(&year.home, category))))}
                            }
                        }
                    }
                    text { class: "chart-label", x: "{column.x + column.width / 2.0}", y: "{column.top - 6.0}", text_anchor: "middle", {money(column.total)} }
                    text { class: "chart-axis", x: "{column.x + column.width / 2.0}", y: "{PLOT.height - 8.0}", text_anchor: "middle", {year_label(column.year, this_year)} }
                }
            }
        }
    }
}

/// Ownership: what owning the vehicle cost, apart from the purchase.
#[component]
fn OwnershipPanel(costs: VehicleCosts, units: Preferences, zone: TimeZone) -> Element {
    let currency = units.currency;
    let ownership = &costs.ownership;
    let per_label = match costs.dimension {
        Some(domain::meter::MeterDimension::Duration) => tr(messages::REPORTS_OWN_PER_HOUR),
        _ => match units.distance {
            DistanceUnit::Miles => tr(messages::REPORTS_OWN_PER_MILE),
            DistanceUnit::Kilometers => tr(messages::REPORTS_OWN_PER_KM),
        },
    };
    let rows = [
        (
            tr(messages::REPORTS_BOUGHT),
            when_and_price(ownership.bought, &zone, &units),
        ),
        (
            tr(messages::REPORTS_RUNNING_SINCE),
            show_money(ownership.running.total(), currency, currency),
        ),
        (
            tr(messages::REPORTS_SOLD),
            when_and_price(ownership.sold, &zone, &units),
        ),
        (
            tr(messages::REPORTS_DISTANCE_ALL),
            distance_text(ownership.distance, costs.dimension, units.distance),
        ),
        (
            per_label,
            per_text(
                ownership.running.total(),
                ownership.distance,
                costs.dimension,
                currency,
                units.distance,
            ),
        ),
    ];
    rsx! {
        div { class: "report-ownership",
            h3 { class: "section-heading", {tr(messages::REPORTS_OWNERSHIP).to_uppercase()} }
            dl { class: "report-facts",
                for (label, value) in rows {
                    div { key: "{label}",
                        dt { {label} }
                        dd { {value} }
                    }
                }
            }
            p { class: "muted-note", {tr(messages::REPORTS_PURCHASE_APART)} }
        }
    }
}

/// The table by year, newest first, then other currencies each on a line.
#[component]
fn YearTable(costs: VehicleCosts, units: Preferences, this_year: i32) -> Element {
    let currency = units.currency;
    let money = move |minor: i64| show_money(minor, currency, currency);
    let others: Vec<(i32, CurrencyCode, i64)> = costs
        .years
        .iter()
        .flat_map(|year| {
            year.other
                .iter()
                .filter(|(_, other)| !other.is_empty())
                .map(|(code, other)| (year.year, *code, other.total()))
        })
        .collect();
    rsx! {
        div { class: "report-scroll",
            table { class: "report-table",
                thead {
                    tr {
                        th { scope: "col", {tr(messages::REPORTS_YEAR)} }
                        for category in CATEGORIES {
                            th { key: "{category_class(category)}", scope: "col", class: "number", {category_name(category)} }
                        }
                        th { scope: "col", class: "number", {tr(messages::REPORTS_TOTAL)} }
                        th { scope: "col", class: "number", {tr(messages::REPORTS_DISTANCE)} }
                        th { scope: "col", class: "number", {per_heading(units.distance)} }
                        th { scope: "col", class: "number", {tr(messages::REPORTS_RECORDS)} }
                    }
                }
                tbody {
                    for year in costs.years.iter() {
                        tr { key: "{year.year}",
                            th { scope: "row", {year_label(year.year, this_year)} }
                            for category in CATEGORIES {
                                td { key: "{category_class(category)}", class: "number", {money(amount(&year.home, category))} }
                            }
                            td { class: "number report-total", {money(year.home.total())} }
                            td { class: "number", {distance_text(year.distance, costs.dimension, units.distance)} }
                            td { class: "number", {per_text(year.home.total(), year.distance, costs.dimension, currency, units.distance)} }
                            td { class: "number", "{year.records}" }
                        }
                    }
                }
            }
        }
        for (year, code, total) in others {
            p { key: "{year}{code}", class: "muted-note",
                {tr_with(messages::REPORTS_OTHER_YEAR, &[
                    ("currency", MessageArg::from(code.as_str())),
                    ("year", MessageArg::from(year.to_string().as_str())),
                    ("amount", MessageArg::from(show_money(total, code, currency).as_str())),
                ])}
            }
        }
    }
}

#[cfg(test)]
mod tests;
