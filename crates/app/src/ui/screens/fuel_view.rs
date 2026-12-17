//! Fuel economy on screen (Phase 5 milestone 5; decision #085; sketch
//! `docs/ui-sketches/p5m5-fuel-options.svg`, 1A, 2A, 3A, 4A, 5A).
//!
//! - **1A, the tiles:** the last 5 stretches, the last 12 months, and all time, each with how
//!   many stretches it covers.
//! - **2A, the chart:** drawn as SVG with the shared pieces (`crate::ui::chart`; no chart
//!   library, #080; redrawn in Phase 6, #092). A dot per stretch joined by a 2px line in the
//!   accent colour (one series, so no legend), a shaded slot for each dropped stretch, the
//!   value axis with round steps and its unit, months along the bottom, the all-time average as
//!   a labelled hairline, and the latest and best stretches labelled. Hovering a dot shows its
//!   figure; tapping one shows its details under the chart. A table view lists every stretch.
//! - **3A, the breakdowns:** small bars from zero on a track, a group each (highway, towing,
//!   hauling, towed vehicles), with each band's figure and how many stretches at the bar's end.
//! - **4A:** each fuel-up in the Fuel tab's list says how it counted ([`fill_line`]).
//! - **5A:** the Overview's Fuel panel line ([`overview_line`]).
//!
//! Figures are in each person's economy unit; a lower figure is worse in mpg and km/L, better
//! in L/100 km, and the chart simply plots the person's unit.

use dioxus::prelude::*;
use domain::api::{FuelOutcome, FuelView};
use domain::asset::AssetId;
use domain::event::EventId;
use domain::fuel::{Average, DropReason, FillPart, Stretch};
use domain::help::Info;
use domain::i18n::{MessageArg, MessageId, messages};
use domain::location::TimeZone;
use domain::preferences::{EconomyUnit, Preferences};
use domain::quantity::{economy_value, show_distance, show_economy, show_volume};

use crate::data;
use crate::ui::chart::{MonthAxis, Plot, RefLine, YAxis, label_above, month_labels, nice_ticks};
use crate::ui::units::use_units;
use crate::ui::{tr, tr_with};

/// Loads a vehicle's fuel economy.
pub(super) fn use_fuel(asset: AssetId) -> Resource<Option<FuelView>> {
    use_fuel_if(asset, true)
}

/// Loads a vehicle's fuel economy if `wanted` (the hook always runs; nothing is fetched
/// otherwise).
pub(super) fn use_fuel_if(asset: AssetId, wanted: bool) -> Resource<Option<FuelView>> {
    use_resource(move || async move {
        if !wanted {
            return None;
        }
        match data::vehicle_fuel(asset).await {
            Ok(FuelOutcome::Fuel { view }) => Some(*view),
            _ => None,
        }
    })
}

/// A count as a Fluent number.
fn count(value: usize) -> MessageArg {
    MessageArg::from(i64::try_from(value).unwrap_or(i64::MAX))
}

/// A figure in the person's unit as a number, for the chart's scale.
pub(super) fn plotted(meters_per_liter: i64, units: &Preferences) -> f64 {
    economy_value(meters_per_liter, units.economy)
        .replace(',', "")
        .parse()
        .unwrap_or(0.0)
}

/// A local date, as the person writes dates.
pub(super) fn day(at: domain::time::UnixMillis, zone: &TimeZone, units: &Preferences) -> String {
    domain::dates::utc_to_local(at, zone)
        .ok()
        .and_then(|(date, _)| domain::dates::CalendarDate::parse(&date).ok())
        .map(|date| super::documents::date_text(&date, units))
        .unwrap_or_default()
}

/// Why a stretch doesn't count, in words.
const fn drop_reason(reason: DropReason) -> MessageId {
    match reason {
        DropReason::MissedFillUp => messages::FUEL_DROPPED_MISSED,
        DropReason::MissingReading => messages::FUEL_DROPPED_READING,
        DropReason::NoDistance => messages::FUEL_DROPPED_DISTANCE,
    }
}

/// A stretch in one line: "24.9 mpg over 309 mi · car said 25.4", or why it doesn't count.
pub(super) fn stretch_line(stretch: &Stretch, units: &Preferences) -> String {
    let Some(economy) = stretch.economy() else {
        return tr(drop_reason(
            stretch.dropped.unwrap_or(DropReason::NoDistance),
        ));
    };
    let mut line = tr_with(
        messages::FUEL_STRETCH,
        &[
            (
                "economy",
                MessageArg::from(show_economy(economy, units.economy).as_str()),
            ),
            (
                "distance",
                MessageArg::from(show_distance(stretch.distance_m, units.distance).as_str()),
            ),
        ],
    );
    if let Some(reported) = stretch.reported {
        line.push_str(" · ");
        line.push_str(&tr_with(
            messages::FUEL_CAR_SAID,
            &[(
                "economy",
                MessageArg::from(economy_value(reported, units.economy).as_str()),
            )],
        ));
    }
    line
}

/// How fuel-up `event` counted (4A), for the Fuel tab's list.
pub(super) fn fill_line(event: EventId, view: &FuelView, units: &Preferences) -> Option<String> {
    let (_, part) = view.summary.parts.iter().find(|(id, _)| *id == event)?;
    Some(match part {
        FillPart::BeforeFirstFull => tr(messages::FUEL_PART_BEFORE),
        FillPart::Starts => tr(messages::FUEL_PART_STARTS),
        FillPart::Partial { stretch: None } => tr(messages::FUEL_PART_WAITING),
        FillPart::Partial {
            stretch: Some(index),
        } => {
            let stretch = view.summary.stretches.get(*index)?;
            match stretch.dropped {
                Some(reason) => tr(drop_reason(reason)),
                None => tr(messages::FUEL_PART_ADDED),
            }
        }
        FillPart::Ends { stretch } => stretch_line(view.summary.stretches.get(*stretch)?, units),
    })
}

/// The Overview's line (5A): "24.9 mpg latest · last 5: 24.6", or nothing yet.
pub(super) fn overview_line(view: &FuelView, units: &Preferences) -> Option<String> {
    let latest = view
        .summary
        .stretches
        .iter()
        .rev()
        .find_map(Stretch::economy)?;
    let last = view
        .summary
        .averages
        .last
        .map_or_else(String::new, |average| {
            economy_value(average.economy, units.economy)
        });
    Some(tr_with(
        messages::FUEL_OVERVIEW,
        &[
            (
                "latest",
                MessageArg::from(show_economy(latest, units.economy).as_str()),
            ),
            ("last", MessageArg::from(last.as_str())),
        ],
    ))
}

/// The top of the Fuel tab: the tiles, the chart (or its table), and the breakdowns.
#[component]
pub(super) fn FuelEconomy(asset: AssetId) -> Element {
    let units = use_units();
    let loaded = use_fuel(asset);
    let zone = super::squawks::use_device_zone();
    let Some(Some(view)) = loaded() else {
        return rsx! {};
    };
    if view.summary.stretches.is_empty() {
        return rsx! { p { class: "muted-note", {tr(messages::FUEL_NONE_YET)} } };
    }
    rsx! {
        section { class: "fuel-economy",
            Tiles { averages: view.summary.averages, units: units() }
            StretchChart { stretches: view.summary.stretches.clone(), all: view.summary.averages.all, units: units(), zone: zone() }
            Breakdowns { view, units: units() }
        }
    }
}

/// 1A: three tiles.
#[component]
fn Tiles(averages: domain::fuel::Averages, units: Preferences) -> Element {
    let tiles = [
        (messages::FUEL_LAST_FIVE, averages.last),
        (messages::FUEL_YEAR, averages.year),
        (messages::FUEL_ALL_TIME, averages.all),
    ];
    rsx! {
        div { class: "fuel-tiles",
            for (label, average) in tiles {
                div { key: "{label.as_str()}", class: "fuel-tile",
                    span { class: "fuel-tile-label", {tr(label)} }
                    span { class: "fuel-tile-value",
                        {average.map_or_else(|| "–".to_owned(), |average| show_economy(average.economy, units.economy))}
                    }
                    span { class: "fuel-tile-sub",
                        {tr_with(messages::FUEL_STRETCHES, &[("count", count(average.map_or(0, |average| average.stretches)))])}
                    }
                }
            }
        }
    }
}

/// The chart's size, in its own units (it scales to the width it's given).
const PLOT: Plot = Plot {
    width: 600.0,
    height: 214.0,
    left: 44.0,
    top: 24.0,
    bottom: 24.0,
};

/// The value axis's ticks and range: round steps around the counted figures, with a little
/// room, never below zero.
pub(super) fn scale(values: &[f64]) -> (Vec<f64>, (f64, f64)) {
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !low.is_finite() || !high.is_finite() {
        return nice_ticks(0.0, 1.0, 4);
    }
    let pad = ((high - low) * 0.15).max(0.5);
    nice_ticks((low - pad).max(0.0), high + pad, 4)
}

/// The best stretch: the highest figure, or the lowest in L/100 km.
pub(super) fn best_index(values: &[Option<f64>], lower_is_better: bool) -> Option<usize> {
    let better = |a: f64, b: f64| if lower_is_better { a < b } else { a > b };
    values
        .iter()
        .enumerate()
        .filter_map(|(index, value)| value.map(|value| (index, value)))
        .fold(
            None,
            |best: Option<(usize, f64)>, (index, value)| match best {
                Some((_, top)) if !better(value, top) => best,
                _ => Some((index, value)),
            },
        )
        .map(|(index, _)| index)
}

/// The line's pieces: runs of counted stretches, broken at each dropped one.
pub(super) fn runs(points: &[Option<(f64, f64)>]) -> Vec<Vec<(f64, f64)>> {
    let mut runs = vec![Vec::new()];
    for point in points {
        match point {
            Some(point) => runs
                .last_mut()
                .map_or((), |run: &mut Vec<_>| run.push(*point)),
            None => runs.push(Vec::new()),
        }
    }
    runs.into_iter().filter(|run| run.len() > 1).collect()
}

/// 2A: the chart, a stretch's details when one is tapped, and the table view.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn StretchChart(
    stretches: Vec<Stretch>,
    all: Option<Average>,
    units: Preferences,
    zone: TimeZone,
) -> Element {
    let mut table = use_signal(|| false);
    let mut chosen = use_signal(|| None::<usize>);
    let values: Vec<Option<f64>> = stretches
        .iter()
        .map(|stretch| stretch.economy().map(|economy| plotted(economy, &units)))
        .collect();
    let (ticks, range) = scale(&values.iter().flatten().copied().collect::<Vec<_>>());
    let total = stretches.len();
    let points: Vec<Option<(f64, f64)>> = values
        .iter()
        .enumerate()
        .map(|(index, value)| value.map(|value| (PLOT.x_at(index, total), PLOT.y_at(value, range))))
        .collect();
    let times: Vec<_> = stretches.iter().map(|stretch| stretch.ended_at).collect();
    let months: Vec<(f64, u8)> = month_labels(&times, &zone, 6)
        .into_iter()
        .map(|(index, month)| (PLOT.x_at(index, total), month))
        .collect();
    let best = best_index(&values, units.economy == EconomyUnit::LitersPer100Km);
    let detail = chosen()
        .and_then(|index| stretches.get(index))
        .map(|stretch| {
            format!(
                "{} · {}",
                day(stretch.ended_at, &zone, &units),
                stretch_line(stretch, &units)
            )
        });
    rsx! {
        div { class: "fuel-chart-head",
            div { class: "with-info",
                h3 { class: "section-heading", {tr(messages::FUEL_CHART).to_uppercase()} }
                super::InfoButton { info: Info::FuelTab }
            }
            button { class: "link-button", r#type: "button", onclick: move |_| table.set(!table()),
                {tr(if table() { messages::FUEL_SHOW_CHART } else { messages::FUEL_SHOW_TABLE })}
            }
        }
        if table() {
            StretchTable { stretches, units, zone }
        } else {
            ChartSvg { points, values, ticks, range, months, best, all: all.map(|average| plotted(average.economy, &units)), units, on_pick: move |index| chosen.set(Some(index)) }
            if let Some(text) = detail {
                p { class: "fuel-chart-detail", role: "status", {text} }
            } else {
                p { class: "muted-note", {tr(messages::FUEL_CHART_HINT)} }
            }
        }
    }
}

/// A point's label ("20.4 best"), above it unless that would sit on the average's label.
#[component]
fn PointLabel(x: f64, y: f64, text: String, average_y: Option<f64>) -> Element {
    let y = if label_above(y, average_y, &PLOT) {
        y - 10.0
    } else {
        y + 18.0
    };
    rsx! {
        text { class: "chart-label", x: "{x}", y: "{y}", text_anchor: "middle", {text} }
    }
}

/// The SVG itself: the axes, gaps, the average, the line, the dots, and the best and last
/// labelled.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ChartSvg(
    points: Vec<Option<(f64, f64)>>,
    values: Vec<Option<f64>>,
    ticks: Vec<f64>,
    range: (f64, f64),
    months: Vec<(f64, u8)>,
    best: Option<usize>,
    all: Option<f64>,
    units: Preferences,
    on_pick: EventHandler<usize>,
) -> Element {
    let total = points.len();
    let line_runs = runs(&points);
    let latest = points
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, point)| point.map(|point| (index, point)));
    let average_y = all.map(|average| PLOT.y_at(average, range));
    let figure = |index: usize| {
        values
            .get(index)
            .copied()
            .flatten()
            .map(|value| format!("{value:.1}"))
            .unwrap_or_default()
    };
    let labels: Vec<(f64, f64, String)> = latest
        .map(|(index, (x, y))| {
            (
                x,
                y,
                tr_with(
                    messages::FUEL_CHART_LAST,
                    &[("value", MessageArg::from(figure(index).as_str()))],
                ),
            )
        })
        .into_iter()
        .chain(
            best.filter(|index| Some(*index) != latest.map(|(last, _)| last))
                .and_then(|index| {
                    points
                        .get(index)
                        .copied()
                        .flatten()
                        .map(|(x, y)| (index, x, y))
                })
                .map(|(index, x, y)| {
                    (
                        x,
                        y,
                        tr_with(
                            messages::FUEL_CHART_BEST,
                            &[("value", MessageArg::from(figure(index).as_str()))],
                        ),
                    )
                }),
        )
        .collect();
    rsx! {
        svg {
            class: "fuel-chart chart",
            view_box: "0 0 {PLOT.width} {PLOT.height}",
            role: "img",
            "aria-label": tr(messages::FUEL_CHART),
            YAxis { plot: PLOT, ticks, range, unit: crate::ui::units::economy_abbr(units.economy) }
            MonthAxis { plot: PLOT, labels: months }
            for (index, point) in points.iter().enumerate() {
                if point.is_none() {
                    rect { key: "g{index}", class: "chart-gap", x: "{PLOT.x_at(index, total) - 6.0}", y: "{PLOT.top}", width: "12", height: "{PLOT.floor() - PLOT.top}",
                        title { {tr(messages::FUEL_CHART_GAP)} }
                    }
                }
            }
            if let (Some(average), Some(y)) = (all, average_y) {
                RefLine { plot: PLOT, y, label: tr_with(messages::FUEL_AVERAGE_LINE, &[("value", MessageArg::from(format!("{average:.1}").as_str()))]) }
            }
            for (number, run) in line_runs.iter().enumerate() {
                polyline { key: "r{number}", class: "chart-line", points: run.iter().map(|(x, y)| format!("{x},{y}")).collect::<Vec<_>>().join(" ") }
            }
            for (index, point) in points.iter().enumerate() {
                if let Some((x, y)) = point {
                    circle { key: "d{index}", class: "chart-dot", cx: "{x}", cy: "{y}", r: "5", onclick: move |_| on_pick.call(index),
                        title { {values.get(index).copied().flatten().map(|value| format!("{value:.1} {}", crate::ui::units::economy_abbr(units.economy))).unwrap_or_default()} }
                    }
                }
            }
            for (x, y, text) in labels {
                PointLabel { key: "l{x}", x, y, text, average_y }
            }
        }
    }
}

/// The chart as a table: every stretch, newest first.
#[component]
fn StretchTable(stretches: Vec<Stretch>, units: Preferences, zone: TimeZone) -> Element {
    rsx! {
        table { class: "fuel-table",
            thead {
                tr {
                    th { {tr(messages::FUEL_TABLE_ENDED)} }
                    th { {tr(messages::FUEL_TABLE_FUEL)} }
                    th { {tr(messages::FUEL_TABLE_FIGURE)} }
                }
            }
            tbody {
                for (index, stretch) in stretches.iter().enumerate().rev() {
                    tr { key: "{index}",
                        td { {day(stretch.ended_at, &zone, &units)} }
                        td { {show_volume(stretch.fuel_ml, units.volume)} }
                        td { {stretch_line(stretch, &units)} }
                    }
                }
            }
        }
    }
}

/// 3A: each condition's bands, and the towed vehicles, as small bars from zero.
#[component]
fn Breakdowns(view: FuelView, units: Preferences) -> Element {
    let bands = &view.summary.breakdowns;
    let groups: Vec<(MessageId, Vec<BandRow>)> = vec![
        (
            messages::FUEL_HIGHWAY,
            labelled(
                &[
                    messages::FUEL_BAND_CITY,
                    messages::FUEL_BAND_MIXED,
                    messages::FUEL_BAND_HIGHWAY,
                ],
                &bands.highway,
            ),
        ),
        (
            messages::FUEL_TOWING,
            labelled(
                &[
                    messages::FUEL_BAND_NONE,
                    messages::FUEL_BAND_SOME,
                    messages::FUEL_BAND_MOSTLY,
                ],
                &bands.towing,
            ),
        ),
        (
            messages::FUEL_HAULING,
            labelled(
                &[
                    messages::FUEL_BAND_NONE,
                    messages::FUEL_BAND_SOME,
                    messages::FUEL_BAND_MOSTLY,
                ],
                &bands.hauling,
            ),
        ),
        (messages::FUEL_TOWED, towed_rows(&view)),
    ];
    let longest = groups
        .iter()
        .flat_map(|(_, rows)| rows.iter().filter_map(|(_, average)| *average))
        .map(|average| plotted(average.economy, &units))
        .fold(0.0_f64, f64::max);
    rsx! {
        div { class: "fuel-breakdowns",
            for (heading, rows) in groups {
                if rows.iter().any(|(_, average)| average.is_some()) {
                    div { key: "{heading.as_str()}", class: "fuel-group",
                        h4 { class: "section-heading", {tr(heading).to_uppercase()} }
                        for (label, average) in rows {
                            div { key: "{label}", class: "fuel-band",
                                span { class: "fuel-band-label", {label} }
                                BandBar { average, longest, units }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A band's name and average (`None`: no stretches in it).
type BandRow = (String, Option<Average>);

/// One band's bar and figure ("not enough yet" without one).
#[component]
fn BandBar(average: Option<Average>, longest: f64, units: Preferences) -> Element {
    let Some(average) = average else {
        return rsx! { span { class: "muted-note", {tr(messages::FUEL_NOT_ENOUGH)} } };
    };
    let share = plotted(average.economy, &units) / longest.max(f64::EPSILON) * 100.0;
    rsx! {
        span { class: "fuel-band-track",
            span { class: "fuel-band-bar", style: "width: {share:.0}%" }
        }
        span { class: "fuel-band-value",
            {format!("{} · {}", show_economy(average.economy, units.economy), tr_with(messages::FUEL_STRETCHES, &[("count", count(average.stretches))]))}
        }
    }
}

/// A condition's three bands with their names.
fn labelled(names: &[MessageId; 3], bands: &[Option<Average>; 3]) -> Vec<BandRow> {
    names
        .iter()
        .zip(bands)
        .map(|(name, band)| (tr(*name), *band))
        .collect()
}

/// The towed vehicles' rows: "Not towing", then each by name ("Another vehicle" if unseen).
fn towed_rows(view: &FuelView) -> Vec<BandRow> {
    view.summary
        .breakdowns
        .towed
        .iter()
        .map(|(vehicle, average)| {
            let name = match vehicle {
                None => tr(messages::FUEL_NOT_TOWING),
                Some(id) => view
                    .towed_names
                    .iter()
                    .find_map(|(named, name)| (named == id).then(|| name.clone()))
                    .unwrap_or_else(|| tr(messages::FUEL_ANOTHER_VEHICLE)),
            };
            (name, Some(*average))
        })
        .collect()
}

#[cfg(test)]
mod tests;
