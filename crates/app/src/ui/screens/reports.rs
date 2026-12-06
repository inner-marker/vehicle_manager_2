//! Reports (Phase 6 milestone 5; decision #092; sketch `docs/ui-sketches/p6m5-reports-options.svg`).
//!
//! - **Household costs** (1A, where Reports opens): the year's chips, and a row per vehicle the
//!   person can see with its running costs (fuel, maintenance & repairs, send-outs), total,
//!   distance, and cost per mile (per km, or per hour for an hour meter); then All vehicles.
//!   Costs in another currency are each on their own line under the table, never converted.
//! - **Chart** (1B, on a toggle remembered on this device): a stacked bar per vehicle, from
//!   zero on a track, its parts in the three categories' colours (with a legend), separated by
//!   a 2px gap, and the vehicle's total at the bar's end; hovering a part shows its amount.
//!
//! Distance and per mile show "—" when there aren't two readings to compare, rather than a
//! guess (`domain::report`).

use dioxus::prelude::*;
use domain::api::ReportOutcome;
use domain::asset::AssetId;
use domain::i18n::{MessageArg, messages};
use domain::meter::MeterDimension;
use domain::preferences::{CurrencyCode, DistanceUnit, Preferences};
use domain::quantity::{show_distance, show_money};
use domain::report::{CostCategory, Costs, HouseholdCosts, cost_per};

use crate::data;
use crate::ui::device_memory::{recall, remember};
use crate::ui::routes::Route;
use crate::ui::units::use_units;
use crate::ui::{tr, tr_with};

/// Where this device remembers whether Household costs shows the table or the chart.
const VIEW_KEY: &str = "reports.costs.view";

/// How Household costs is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CostsView {
    /// The table (1A), the default.
    Table,
    /// The stacked bars (1B).
    Chart,
}

impl CostsView {
    /// Its name, as remembered.
    const fn key(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Chart => "chart",
        }
    }

    /// The view remembered as `key`: the table unless it was the chart.
    fn from_key(key: Option<&str>) -> Self {
        if key == Some(Self::Chart.key()) {
            Self::Chart
        } else {
            Self::Table
        }
    }
}

/// The three categories, in the order they're stacked and listed.
const CATEGORIES: [CostCategory; 3] = [
    CostCategory::Fuel,
    CostCategory::Work,
    CostCategory::SendOut,
];

/// A category's amount in `costs`.
const fn amount(costs: &Costs, category: CostCategory) -> i64 {
    match category {
        CostCategory::Fuel => costs.fuel,
        CostCategory::Work => costs.work,
        CostCategory::SendOut => costs.send_outs,
    }
}

/// A category's name.
fn category_name(category: CostCategory) -> String {
    tr(match category {
        CostCategory::Fuel => messages::REPORTS_FUEL,
        CostCategory::Work => messages::REPORTS_WORK,
        CostCategory::SendOut => messages::REPORTS_SEND_OUTS,
    })
}

/// A category's class, for its colour.
const fn category_class(category: CostCategory) -> &'static str {
    match category {
        CostCategory::Fuel => "cost-fuel",
        CostCategory::Work => "cost-work",
        CostCategory::SendOut => "cost-send-outs",
    }
}

/// A count as a float, for widths.
#[expect(
    clippy::cast_precision_loss,
    reason = "money in minor units, far below 2^52"
)]
const fn as_f64(value: i64) -> f64 {
    value as f64
}

/// Each category's share of the widest bar (`most`), in percent, in [`CATEGORIES`] order.
fn widths(costs: &Costs, most: i64) -> [f64; 3] {
    CATEGORIES.map(|category| {
        if most <= 0 {
            0.0
        } else {
            as_f64(amount(costs, category).max(0)) * 100.0 / as_f64(most)
        }
    })
}

/// A year's distance as the person reads it: "11,240 mi", "212 h", or "—".
fn distance_text(
    distance: Option<i64>,
    dimension: Option<MeterDimension>,
    unit: DistanceUnit,
) -> String {
    match (distance, dimension) {
        (Some(meters), Some(MeterDimension::Distance)) => show_distance(meters, unit),
        (Some(seconds), Some(MeterDimension::Duration)) => tr_with(
            messages::REPORTS_HOURS,
            &[(
                "value",
                MessageArg::from((seconds / 3_600).to_string().as_str()),
            )],
        ),
        _ => "—".to_owned(),
    }
}

/// `minor` per mile (or km, or hour) over `distance` on a meter of `dimension`, or "—" without
/// a distance.
fn per_text(
    minor: i64,
    distance: Option<i64>,
    dimension: Option<MeterDimension>,
    currency: CurrencyCode,
    unit: DistanceUnit,
) -> String {
    let Some(dimension) = dimension else {
        return "—".to_owned();
    };
    match cost_per(minor, distance, dimension, unit) {
        Some(each) if dimension == MeterDimension::Duration => tr_with(
            messages::REPORTS_PER_HOUR,
            &[(
                "value",
                MessageArg::from(show_money(each, currency, currency).as_str()),
            )],
        ),
        Some(each) => show_money(each, currency, currency),
        None => "—".to_owned(),
    }
}

/// The heading for a cost per distance: "Per mile" or "Per km".
fn per_heading(unit: DistanceUnit) -> String {
    tr(match unit {
        DistanceUnit::Miles => messages::REPORTS_PER_MILE,
        DistanceUnit::Kilometers => messages::REPORTS_PER_KM,
    })
}

/// A vehicle's report at `/reports/:asset_id/:report`: its Costs (5e), Fuel trends (5f), or
/// Service history (5g).
#[component]
pub(crate) fn VehicleReport(asset_id: String, report: String) -> Element {
    match (asset_id.parse::<AssetId>(), Report::from_slug(&report)) {
        (Ok(asset), Some(report)) => rsx! { costs::VehicleReports { asset, report } },
        _ => rsx! { p { class: "placeholder", {tr(messages::VEHICLE_NOT_FOUND)} } },
    }
}

/// A vehicle's reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Report {
    /// Its costs by year and over its ownership.
    Costs,
    /// Its fuel prices, spend, and economy by year.
    FuelTrends,
    /// Its service history, to print.
    History,
}

impl Report {
    /// Every report, in the chips' order.
    const ALL: [Self; 3] = [Self::Costs, Self::FuelTrends, Self::History];

    /// Its address's last part.
    const fn slug(self) -> &'static str {
        match self {
            Self::Costs => "costs",
            Self::FuelTrends => "fuel",
            Self::History => "history",
        }
    }

    /// The report at `slug`.
    fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|each| each.slug() == slug)
    }

    /// Its name.
    fn name(self) -> String {
        tr(match self {
            Self::Costs => messages::REPORTS_COSTS_TAB,
            Self::FuelTrends => messages::REPORTS_FUEL_TRENDS,
            Self::History => messages::REPORTS_HISTORY,
        })
    }
}

/// The Reports screen: Household costs.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn Reports() -> Element {
    let units = use_units();
    let mut year = use_signal(|| None::<i32>);
    let mut view = use_signal(|| CostsView::Table);
    use_effect(move || {
        spawn(async move {
            view.set(CostsView::from_key(recall(VIEW_KEY).await.as_deref()));
        });
    });
    let report = use_resource(move || async move { data::household_costs(year()).await });
    let mut show = move |chosen: CostsView| {
        view.set(chosen);
        remember(VIEW_KEY, chosen.key());
    };
    let body = match &*report.read() {
        None => rsx! {},
        Some(Ok(ReportOutcome::Costs { report })) => {
            let report = (**report).clone();
            rsx! {
                div { class: "report-head",
                    div { class: "filter-chips", role: "group", "aria-label": tr(messages::REPORTS_YEARS),
                        for each in report.years.clone() {
                            button {
                                key: "{each}",
                                class: if each == report.year { "chip-filter on" } else { "chip-filter" },
                                "aria-pressed": each == report.year,
                                onclick: move |_| year.set(Some(each)),
                                "{each}"
                            }
                        }
                    }
                    div { class: "filter-chips", role: "group",
                        for (choice, label) in [(CostsView::Table, messages::REPORTS_SHOW_TABLE), (CostsView::Chart, messages::REPORTS_SHOW_CHART)] {
                            button {
                                key: "{choice.key()}",
                                class: if view() == choice { "chip-filter on" } else { "chip-filter" },
                                "aria-pressed": view() == choice,
                                onclick: move |_| show(choice),
                                {tr(label)}
                            }
                        }
                    }
                }
                if report.vehicles.is_empty() {
                    p { class: "placeholder", {tr(messages::REPORTS_NONE)} }
                } else if view() == CostsView::Chart {
                    CostsChart { report: report.clone() }
                } else {
                    CostsTable { report: report.clone(), units: units() }
                }
                for (index, (vehicle, currency, costs)) in report.other().into_iter().enumerate() {
                    p { key: "o{index}", class: "muted-note",
                        {tr_with(messages::REPORTS_OTHER, &[
                            ("currency", MessageArg::from(currency.as_str())),
                            ("vehicle", MessageArg::from(vehicle)),
                            ("amount", MessageArg::from(show_money(costs.total(), currency, report.currency).as_str())),
                        ])}
                    }
                }
                p { class: "muted-note", {tr(messages::REPORTS_PRICES_APART)} }
            }
        }
        Some(_) => rsx! {
            p { class: "form-error", role: "alert", {tr(messages::REPORTS_UNAVAILABLE)} }
        },
    };
    rsx! {
        section { class: "report",
            h2 { class: "section-heading", {tr(messages::REPORTS_COSTS).to_uppercase()} }
            {body}
        }
    }
}

/// 1A: a row per vehicle, then All vehicles.
#[component]
fn CostsTable(report: HouseholdCosts, units: Preferences) -> Element {
    let currency = report.currency;
    let money = move |minor: i64| show_money(minor, currency, currency);
    let total = report.total();
    let per_heading = per_heading(units.distance);
    rsx! {
        div { class: "report-scroll",
            table { class: "report-table",
                thead {
                    tr {
                        th { scope: "col", {tr(messages::REPORTS_VEHICLE)} }
                        for category in CATEGORIES {
                            th { key: "{category_class(category)}", scope: "col", class: "number", {category_name(category)} }
                        }
                        th { scope: "col", class: "number", {tr(messages::REPORTS_TOTAL)} }
                        th { scope: "col", class: "number", {tr(messages::REPORTS_DISTANCE)} }
                        th { scope: "col", class: "number", {per_heading} }
                    }
                }
                tbody {
                    for vehicle in report.vehicles.iter() {
                        tr { key: "{vehicle.asset}",
                            th { scope: "row",
                                Link { to: Route::VehicleReport { asset_id: vehicle.asset.to_string(), report: Report::Costs.slug().to_owned() }, {vehicle.name.clone()} }
                                if vehicle.archived {
                                    span { class: "report-archived", " · {tr(messages::REPORTS_ARCHIVED)}" }
                                }
                            }
                            for category in CATEGORIES {
                                td { key: "{category_class(category)}", class: "number", {money(amount(&vehicle.costs.home, category))} }
                            }
                            td { class: "number report-total", {money(vehicle.costs.home.total())} }
                            td { class: "number", {distance_text(vehicle.costs.distance, vehicle.dimension, units.distance)} }
                            td { class: "number", {per_text(vehicle.costs.home.total(), vehicle.costs.distance, vehicle.dimension, currency, units.distance)} }
                        }
                    }
                }
                tfoot {
                    tr {
                        th { scope: "row", {tr(messages::REPORTS_ALL)} }
                        for category in CATEGORIES {
                            td { key: "{category_class(category)}", class: "number", {money(amount(&total, category))} }
                        }
                        td { class: "number report-total", {money(total.total())} }
                        td {}
                        td {}
                    }
                }
            }
        }
    }
}

/// 1B: a stacked bar per vehicle with its total at the end, and the legend.
#[component]
fn CostsChart(report: HouseholdCosts) -> Element {
    let currency = report.currency;
    let money = move |minor: i64| show_money(minor, currency, currency);
    let most = report
        .vehicles
        .iter()
        .map(|vehicle| vehicle.costs.home.total())
        .max()
        .unwrap_or(0);
    rsx! {
        div { class: "report-legend", "aria-hidden": "true",
            for category in CATEGORIES {
                span { key: "{category_class(category)}", class: "report-key",
                    span { class: "report-swatch {category_class(category)}" }
                    {category_name(category)}
                }
            }
        }
        div { class: "report-bars", role: "img", "aria-label": tr(messages::REPORTS_CHART_LABEL),
            for vehicle in report.vehicles.iter() {
                div { key: "{vehicle.asset}", class: "report-bar-row",
                    span { class: "report-bar-label", {vehicle.name.clone()} }
                    span { class: "report-bar-track",
                        for (category, width) in CATEGORIES.into_iter().zip(widths(&vehicle.costs.home, most)) {
                            if width > 0.0 {
                                span {
                                    key: "{category_class(category)}",
                                    class: "report-bar-part {category_class(category)}",
                                    style: "width: {width:.2}%",
                                    title: tr_with(messages::REPORTS_SEGMENT, &[
                                        ("category", MessageArg::from(category_name(category).as_str())),
                                        ("amount", MessageArg::from(money(amount(&vehicle.costs.home, category)).as_str())),
                                    ]),
                                }
                            }
                        }
                    }
                    span { class: "report-bar-value", {money(vehicle.costs.home.total())} }
                }
            }
        }
    }
}

mod costs;
mod fuel;
mod history;

#[cfg(test)]
mod tests;
