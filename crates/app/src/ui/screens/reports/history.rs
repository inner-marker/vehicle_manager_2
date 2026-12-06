//! Reports → a vehicle → Service history (Phase 6 milestone 5; decision #092; sketch part 4A).
//!
//! - **The period:** all time, a year, or custom dates (local, on this device).
//! - **Include:** costs, parts, fuel-ups, and notes, each a tick (fuel-ups start off).
//! - **The page:** the vehicle's details at the top, then each record oldest first (its date
//!   and kind, the odometer or hour meter's reading, a job's tasks with their parts and notes,
//!   a fuel-up's fuel, its cost), then the totals (records, and running costs by category in
//!   the person's currency, other currencies each on a line).
//! - **Print:** the browser's print dialog (`window.print()`), which prints it or saves a PDF;
//!   on the desktop, the window's own print dialog, offline too. The print styles
//!   (`main.css`, `@media print`) leave out the app's chrome and the report's controls, print
//!   black on white, keep each record on one page where it fits, and leave page numbers to
//!   the browser.

use dioxus::prelude::*;
use domain::api::{AssetView, AssetsOutcome, EventView, EventsOutcome};
use domain::asset::AssetId;
use domain::event::Event;
use domain::i18n::{MessageArg, messages};
use domain::lifecycle::LifecycleDetails;
use domain::location::TimeZone;
use domain::meter::{Meter, MeterId};
use domain::preferences::Preferences;
use domain::quantity::{quantity_value, show_money, show_reading, show_volume};
use domain::report::{distance_meter, event_cost, history_totals, local_year, service_history};
use domain::time::UnixMillis;

use super::super::fuel_view::day;
use super::{CATEGORIES, amount, category_name};
use crate::data;
use crate::ui::{tr, tr_with};

/// The period the history covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Period {
    /// Every record (the default).
    All,
    /// One year (local, on this device).
    Year(i32),
    /// From one date to another, as typed.
    Custom,
}

/// What the history includes besides each record's date, kind, and reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent ticks on the page, each on or off"
)]
struct Include {
    /// Each record's cost, and the totals' costs.
    costs: bool,
    /// A job's parts.
    parts: bool,
    /// Fuel-ups.
    fuel: bool,
    /// Notes (a record's, a task's, a repair's complaint and cause).
    notes: bool,
}

impl Default for Include {
    fn default() -> Self {
        Self {
            costs: true,
            parts: true,
            fuel: false,
            notes: true,
        }
    }
}

/// The span `period` covers in `zone`: from the start of its first day to the end of its last;
/// `None` at an end that's open (or a custom date not typed yet).
fn span(
    period: Period,
    from: &str,
    to: &str,
    zone: &TimeZone,
) -> (Option<UnixMillis>, Option<UnixMillis>) {
    let start = |date: &str| domain::dates::local_to_utc(date, "00:00", zone).ok();
    let end = |date: &str| {
        domain::dates::local_to_utc(date, "23:59", zone)
            .ok()
            .map(|at| UnixMillis::from_millis(at.as_millis() + 59_999))
    };
    match period {
        Period::All => (None, None),
        Period::Year(year) => (
            start(&format!("{year:04}-01-01")),
            end(&format!("{year:04}-12-31")),
        ),
        Period::Custom => (start(from), end(to)),
    }
}

/// The years with records, newest first, for the year picker.
fn years(events: &[EventView]) -> Vec<i32> {
    let mut years: Vec<i32> = events
        .iter()
        .map(|view| local_year(view.event.dates.start, &view.event.dates.zone))
        .collect();
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();
    years
}

/// Prints the page: the window's own print dialog on the desktop, the browser's elsewhere.
fn print() {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        let webview = &dioxus::desktop::window().webview;
        #[cfg(target_os = "macos")]
        let printed = {
            use dioxus::desktop::wry::WebViewExtMacOS;
            // Half an inch all round, in points.
            let margins = dioxus::desktop::wry::PrintMargin {
                top: 36.0,
                right: 36.0,
                bottom: 36.0,
                left: 36.0,
            };
            webview.print_with_options(&dioxus::desktop::wry::PrintOptions { margins })
        };
        #[cfg(not(target_os = "macos"))]
        let printed = webview.print();
        if let Err(error) = printed {
            tracing::warn!(target: domain::log_area::UI, %error, "service history: can't print");
        }
    }
    #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
    {
        let _ = document::eval("window.print();");
    }
}

/// The service history for a vehicle.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(super) fn HistoryReport(asset: AssetId, units: Preferences) -> Element {
    let mut period = use_signal(|| Period::All);
    let mut from = use_signal(String::new);
    let mut to = use_signal(String::new);
    let mut include = use_signal(Include::default);
    let loaded = use_resource(move || async move {
        let zone = crate::ui::device_zone().await;
        let Ok(AssetsOutcome::Asset { view }) = data::vehicle_page(asset).await else {
            return None;
        };
        let Ok(EventsOutcome::Events { events }) = data::vehicle_events(asset).await else {
            return None;
        };
        Some((*view, events, zone))
    });
    let guard = loaded.read();
    let Some(found) = &*guard else {
        return rsx! {};
    };
    let Some((vehicle, events, zone)) = found else {
        return rsx! {
            p { class: "form-error", role: "alert", {tr(messages::REPORTS_UNAVAILABLE)} }
        };
    };
    let (start, end) = span(period(), &from(), &to(), zone);
    let chosen = include();
    let listed = service_history(events, start, end, chosen.fuel);
    let (totals, other) = history_totals(&listed, units.currency);
    let reading_meter = distance_meter(&vehicle.meters)
        .and_then(|(id, _)| vehicle.meters.iter().find(|(each, _)| *each == id).cloned());
    let year_choices = years(events);
    let tick = |label, on: bool, set: fn(&mut Include, bool)| {
        rsx! {
            label { class: "report-tick",
                input { r#type: "checkbox", checked: on, onchange: move |event| set(&mut include.write(), event.checked()) }
                {tr(label)}
            }
        }
    };
    let money = |minor: i64| show_money(minor, units.currency, units.currency);
    rsx! {
        div { class: "report-controls no-print",
            div { class: "filter-chips", role: "group",
                button {
                    class: if period() == Period::All { "chip-filter on" } else { "chip-filter" },
                    "aria-pressed": period() == Period::All,
                    onclick: move |_| period.set(Period::All),
                    {tr(messages::REPORTS_PERIOD_ALL)}
                }
                select {
                    class: "report-picker",
                    "aria-label": tr(messages::REPORTS_YEAR),
                    onchange: move |event| {
                        if let Ok(year) = event.value().parse() {
                            period.set(Period::Year(year));
                        }
                    },
                    option { value: "", selected: !matches!(period(), Period::Year(_)), {tr(messages::REPORTS_A_YEAR)} }
                    for year in year_choices {
                        option { key: "{year}", value: "{year}", selected: period() == Period::Year(year), "{year}" }
                    }
                }
                button {
                    class: if period() == Period::Custom { "chip-filter on" } else { "chip-filter" },
                    "aria-pressed": period() == Period::Custom,
                    onclick: move |_| period.set(Period::Custom),
                    {tr(messages::REPORTS_CUSTOM_DATES)}
                }
            }
            if period() == Period::Custom {
                div { class: "report-dates",
                    label { {tr(messages::REPORTS_FROM)}
                        input { class: "field-input", r#type: "date", value: from(), oninput: move |event| from.set(event.value()) }
                    }
                    label { {tr(messages::REPORTS_TO)}
                        input { class: "field-input", r#type: "date", value: to(), oninput: move |event| to.set(event.value()) }
                    }
                }
            }
            div { class: "report-ticks", role: "group", "aria-label": tr(messages::REPORTS_INCLUDE),
                span { class: "muted-note", {tr(messages::REPORTS_INCLUDE)} }
                {tick(messages::REPORTS_COSTS_TICK, chosen.costs, |include, on| include.costs = on)}
                {tick(messages::REPORTS_PARTS_TICK, chosen.parts, |include, on| include.parts = on)}
                {tick(messages::REPORTS_FUEL_TICK, chosen.fuel, |include, on| include.fuel = on)}
                {tick(messages::REPORTS_NOTES_TICK, chosen.notes, |include, on| include.notes = on)}
                button { class: "primary-button", r#type: "button", onclick: move |_| print(), {tr(messages::REPORTS_PRINT)} }
            }
        }
        article { class: "report-history",
            VehicleHeading { vehicle: vehicle.clone() }
            if listed.is_empty() {
                p { class: "placeholder", {tr(messages::REPORTS_NO_HISTORY)} }
            }
            for view in listed.iter() {
                HistoryEntry { key: "{view.id}", event: view.event.clone(), reading_meter: reading_meter.clone(), include: chosen, units }
            }
            section { class: "history-totals",
                h3 { class: "section-heading", {tr(messages::REPORTS_TOTALS).to_uppercase()} }
                p { {tr_with(messages::REPORTS_RECORD_COUNT, &[("count", MessageArg::from(i64::try_from(listed.len()).unwrap_or(i64::MAX)))])} }
                if chosen.costs {
                    dl { class: "report-facts",
                        for category in CATEGORIES {
                            div { key: "{category_name(category)}",
                                dt { {category_name(category)} }
                                dd { {money(amount(&totals, category))} }
                            }
                        }
                        div {
                            dt { {tr(messages::REPORTS_TOTAL)} }
                            dd { {money(totals.total())} }
                        }
                    }
                    for (code, costs) in other {
                        p { key: "{code}", class: "muted-note",
                            {tr_with(messages::REPORTS_OTHER_TOTAL, &[
                                ("currency", MessageArg::from(code.as_str())),
                                ("amount", MessageArg::from(show_money(costs.total(), code, units.currency).as_str())),
                            ])}
                        }
                    }
                }
            }
        }
    }
}

/// The vehicle's details at the top of the page.
#[component]
fn VehicleHeading(vehicle: AssetView) -> Element {
    let asset = &vehicle.asset;
    let described = [
        asset.year.map(|year| year.to_string()),
        asset.make.clone(),
        asset.model.clone(),
        asset.colour.clone(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    let identifiers: Vec<String> = vehicle
        .plate
        .iter()
        .cloned()
        .chain(
            asset
                .identifiers
                .iter()
                .map(|identifier| identifier.value.clone()),
        )
        .collect();
    rsx! {
        header { class: "history-vehicle",
            h2 { {tr_with(messages::REPORTS_HISTORY_OF, &[("vehicle", MessageArg::from(asset.name.as_str()))])} }
            if !described.is_empty() {
                p { {described} }
            }
            if !identifiers.is_empty() {
                p { class: "muted-note", {identifiers.join(" · ")} }
            }
        }
    }
}

/// A record's notes, if the history includes them: a repair's complaint and cause, then the
/// record's own (a task's notes go under the task).
fn notes_of(event: &Event, include: Include) -> Vec<String> {
    if !include.notes {
        return Vec::new();
    }
    let mut notes: Vec<String> = Vec::new();
    if let Some(work) = &event.work {
        notes.extend(
            [&work.complaint, &work.cause]
                .into_iter()
                .flatten()
                .filter(|note| !note.is_empty())
                .map(|note| note.as_str().to_owned()),
        );
    }
    if !event.notes.is_empty() {
        notes.push(event.notes.as_str().to_owned());
    }
    notes
}

/// One record in the history.
#[component]
fn HistoryEntry(
    event: Event,
    reading_meter: Option<(MeterId, Meter)>,
    include: Include,
    units: Preferences,
) -> Element {
    let date = day(event.dates.start, &event.dates.zone, &units);
    let reading = reading_meter.and_then(|(id, meter)| {
        event
            .reading(id)
            .map(|raw| show_reading(raw, meter.unit, meter.precision))
    });
    let head = [Some(date), Some(tr(event.kind.label())), reading]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let cost = include
        .costs
        .then(|| event_cost(&event))
        .flatten()
        .map(|(_, minor, currency)| show_money(minor, currency, units.currency));
    let returned_note = match &event.lifecycle {
        Some(LifecycleDetails::Returned(_)) => Some(tr(messages::REPORTS_SEND_OUTS)),
        _ => None,
    };
    let notes = notes_of(&event, include);
    rsx! {
        section { class: "history-entry",
            h3 { class: "history-head", {head} }
            if let Some(work) = &event.work {
                ul { class: "history-tasks",
                    for (index, task) in work.tasks.iter().enumerate() {
                        li { key: "{index}",
                            {task.title.as_str().to_owned()}
                            if include.parts && !task.parts.is_empty() {
                                ul { class: "history-parts",
                                    for (number, part) in task.parts.iter().enumerate() {
                                        li { key: "{number}",
                                            {[Some(part.description.clone()), part.part_number.clone(), Some(format!("× {}", quantity_value(part.quantity_milli)))].into_iter().flatten().collect::<Vec<_>>().join(" · ")}
                                        }
                                    }
                                }
                            }
                            if include.notes && !task.notes.is_empty() {
                                p { class: "history-note", {task.notes.as_str().to_owned()} }
                            }
                        }
                    }
                }
            }
            if let Some(fuel) = &event.fuel {
                p { {show_volume(fuel.volume_ml, units.volume)} }
            }
            if let Some(cost) = cost {
                p { class: "history-cost",
                    {returned_note.map_or_else(|| cost.clone(), |what| format!("{what}: {cost}"))}
                }
            }
            for (index, note) in notes.into_iter().enumerate() {
                p { key: "n{index}", class: "history-note", {note} }
            }
        }
    }
}

#[cfg(test)]
mod tests;
