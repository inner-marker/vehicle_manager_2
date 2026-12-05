//! Reports → a vehicle → Fuel trends (Phase 6 milestone 5; decision #092; sketch part 3).
//!
//! Over **12 months**, **2 years**, or **all time**, three charts, never one with two scales:
//! - **Price per gallon** (or liter, as the person's volume unit says): a dot per fill-up joined
//!   by a line, the average price over the period labelled on a reference line, and the last
//!   one labelled. Only fill-ups in the person's currency: one in another currency is left out
//!   (never converted), and a note says how many.
//! - **Spend by month:** a column per month, empty months included, each with its spend,
//!   volume, and fill-ups on hover; a table view lists them.
//! - **Economy by year:** a bar per year with its average and how many stretches.
//!
//! Worked out on the device from the vehicle's events and its fuel economy, offline too on a
//! desktop with its copy.

use dioxus::prelude::*;
use domain::api::{EventsOutcome, FuelOutcome};
use domain::asset::AssetId;
use domain::fuel::{Average, by_year};
use domain::i18n::{MessageArg, messages};
use domain::location::TimeZone;
use domain::preferences::{CurrencyCode, Preferences};
use domain::quantity::{currency_decimals, show_economy, show_money, show_volume};
use domain::report::{FuelTrends, MonthSpend, fuel_trends};
use domain::time::{Clock, UnixMillis};

use super::super::fuel_view::{day, plotted};
use crate::data;
use crate::ui::chart::{
    MonthAxis, Plot, RefLine, YAxis, label_above, month_labels, month_name, nice_ticks,
};
use crate::ui::units::{economy_abbr, volume_abbr};
use crate::ui::{tr, tr_with};

/// The price chart's drawing area.
const PRICE_PLOT: Plot = Plot {
    width: 600.0,
    height: 220.0,
    left: 52.0,
    top: 28.0,
    bottom: 24.0,
};

/// The spend chart's drawing area.
const SPEND_PLOT: Plot = Plot {
    width: 600.0,
    height: 200.0,
    left: 52.0,
    top: 24.0,
    bottom: 24.0,
};

/// A day, in milliseconds.
const DAY: i64 = 24 * 60 * 60 * 1_000;

/// The period the trends cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Period {
    /// The last 12 months (the default).
    Year,
    /// The last 2 years.
    TwoYears,
    /// Every fill-up.
    All,
}

impl Period {
    /// Every period, in the chips' order.
    const ALL: [Self; 3] = [Self::Year, Self::TwoYears, Self::All];

    /// Its name.
    fn name(self) -> String {
        tr(match self {
            Self::Year => messages::REPORTS_PERIOD_YEAR,
            Self::TwoYears => messages::REPORTS_PERIOD_TWO_YEARS,
            Self::All => messages::REPORTS_PERIOD_ALL,
        })
    }

    /// When it starts, if it doesn't go back to the first fill-up, from `now`.
    const fn start(self, now: UnixMillis) -> Option<UnixMillis> {
        match self {
            Self::Year => Some(UnixMillis::from_millis(now.as_millis() - 365 * DAY)),
            Self::TwoYears => Some(UnixMillis::from_millis(now.as_millis() - 730 * DAY)),
            Self::All => None,
        }
    }
}

/// `minor` in its currency's major units, for a scale.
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

/// A count as a Fluent number.
fn count(value: usize) -> MessageArg {
    MessageArg::from(i64::try_from(value).unwrap_or(i64::MAX))
}

/// A month's column: its left edge, width, top, and height.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MonthColumn {
    x: f64,
    width: f64,
    top: f64,
    height: f64,
}

/// The spend chart's columns, a slot per month (oldest on the left), with the axis's ticks and
/// range from zero.
fn spend_columns(
    months: &[MonthSpend],
    currency: CurrencyCode,
) -> (Vec<MonthColumn>, Vec<f64>, (f64, f64)) {
    let most = months
        .iter()
        .map(|month| major(month.cost_minor, currency))
        .fold(0.0, f64::max);
    let (ticks, range) = nice_ticks(0.0, most.max(1.0), 4);
    let band = (SPEND_PLOT.width - SPEND_PLOT.left - 8.0) / as_f64(months.len().max(1));
    let width = (band * 0.7).clamp(1.0, 40.0);
    let columns = months
        .iter()
        .enumerate()
        .map(|(index, month)| {
            let top = SPEND_PLOT.y_at(major(month.cost_minor, currency), range);
            MonthColumn {
                x: SPEND_PLOT.left + band * (as_f64(index) + 0.5) - width / 2.0,
                width,
                top,
                height: SPEND_PLOT.floor() - top,
            }
        })
        .collect();
    (columns, ticks, range)
}

/// Which months get their name under the spend chart: about six, evenly, always the first.
fn labelled_months(total: usize) -> usize {
    total.div_ceil(6).max(1)
}

/// A month as "Jan 2026".
fn month_text(month: &MonthSpend) -> String {
    format!("{} {}", tr(month_name(month.month)), month.year)
}

/// Fuel trends for a vehicle.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(super) fn FuelTrendsReport(asset: AssetId, units: Preferences) -> Element {
    let mut period = use_signal(|| Period::Year);
    let loaded = use_resource(move || async move {
        let zone = crate::ui::device_zone().await;
        let Ok(EventsOutcome::Events { events }) = data::vehicle_events(asset).await else {
            return None;
        };
        let years = match data::vehicle_fuel(asset).await {
            Ok(FuelOutcome::Fuel { view }) => by_year(&view.summary.stretches, &zone),
            _ => Vec::new(),
        };
        Some((events, years, zone))
    });
    let chips = rsx! {
        div { class: "filter-chips", role: "group",
            for each in Period::ALL {
                button {
                    key: "{each.name()}",
                    class: if period() == each { "chip-filter on" } else { "chip-filter" },
                    "aria-pressed": period() == each,
                    onclick: move |_| period.set(each),
                    {each.name()}
                }
            }
        }
    };
    let body = match &*loaded.read() {
        None => rsx! {},
        Some(None) => rsx! {
            p { class: "form-error", role: "alert", {tr(messages::REPORTS_UNAVAILABLE)} }
        },
        Some(Some((events, years, zone))) => {
            let now = crate::logging::SystemClock.now();
            let trends = fuel_trends(events, period().start(now), now, zone, units.currency);
            rsx! {
                PriceChart { trends: trends.clone(), units, zone: zone.clone() }
                SpendChart { trends, units }
                EconomyYears { years: years.clone(), units }
            }
        }
    };
    rsx! {
        {chips}
        {body}
    }
}

/// The price per gallon (or liter) at each fill-up, with the average and the last labelled.
#[component]
fn PriceChart(trends: FuelTrends, units: Preferences, zone: TimeZone) -> Element {
    let currency = units.currency;
    let unit = format!(
        "{}/{}",
        currency.symbol(currency),
        volume_abbr(units.volume)
    );
    let prices: Vec<(UnixMillis, f64)> = trends
        .fills
        .iter()
        .filter_map(|fill| {
            fill.price(currency, units.volume)
                .map(|price| (fill.at, price))
        })
        .collect();
    let places = usize::from(currency_decimals(currency)) + 1;
    let other = trends.other_currency;
    let note = (other > 0).then(|| {
        tr_with(
            messages::REPORTS_FUEL_OTHER,
            &[("count", count(usize::try_from(other).unwrap_or(usize::MAX)))],
        )
    });
    let heading = tr_with(
        messages::REPORTS_PRICE,
        &[("unit", MessageArg::from(volume_abbr(units.volume).as_str()))],
    );
    if prices.is_empty() {
        return rsx! {
            h3 { class: "section-heading", {heading.to_uppercase()} }
            p { class: "placeholder", {tr(messages::REPORTS_NO_FILLS)} }
            if let Some(note) = note {
                p { class: "muted-note", {note} }
            }
        };
    }
    let low = prices
        .iter()
        .map(|(_, price)| *price)
        .fold(f64::INFINITY, f64::min);
    let high = prices
        .iter()
        .map(|(_, price)| *price)
        .fold(f64::NEG_INFINITY, f64::max);
    let (ticks, range) = nice_ticks(low, high, 4);
    let total = prices.len();
    let points: Vec<(f64, f64)> = prices
        .iter()
        .enumerate()
        .map(|(index, (_, price))| {
            (
                PRICE_PLOT.x_at(index, total),
                PRICE_PLOT.y_at(*price, range),
            )
        })
        .collect();
    let times: Vec<UnixMillis> = prices.iter().map(|(at, _)| *at).collect();
    let months: Vec<(f64, u8)> = month_labels(&times, &zone, 6)
        .into_iter()
        .map(|(index, month)| (PRICE_PLOT.x_at(index, total), month))
        .collect();
    let average = trends.average_price(currency, units.volume);
    let average_y = average.map(|value| PRICE_PLOT.y_at(value, range));
    let last = prices.last().map(|(_, price)| *price).unwrap_or_default();
    let (last_x, last_y) = points.last().copied().unwrap_or_default();
    let last_label_y = if label_above(last_y, average_y, &PRICE_PLOT) {
        last_y - 10.0
    } else {
        last_y + 18.0
    };
    let line = points
        .iter()
        .map(|(x, y)| format!("{x},{y}"))
        .collect::<Vec<_>>()
        .join(" ");
    rsx! {
        h3 { class: "section-heading", {heading.to_uppercase()} }
        svg {
            class: "report-trend chart",
            view_box: "0 0 {PRICE_PLOT.width} {PRICE_PLOT.height}",
            role: "img",
            "aria-label": heading,
            YAxis { plot: PRICE_PLOT, ticks, range, unit }
            MonthAxis { plot: PRICE_PLOT, labels: months }
            if let (Some(value), Some(y)) = (average, average_y) {
                RefLine { plot: PRICE_PLOT, y, label: tr_with(messages::FUEL_AVERAGE_LINE, &[("value", MessageArg::from(format!("{value:.places$}").as_str()))]) }
            }
            polyline { class: "chart-line", points: line }
            for (index, (x, y)) in points.iter().enumerate() {
                circle { key: "p{index}", class: "chart-dot", cx: "{x}", cy: "{y}", r: "4",
                    title { {format!("{} · {:.places$}", day(prices[index].0, &zone, &units), prices[index].1)} }
                }
            }
            text { class: "chart-label", x: "{last_x}", y: "{last_label_y}", text_anchor: "end",
                {tr_with(messages::FUEL_CHART_LAST, &[("value", MessageArg::from(format!("{last:.places$}").as_str()))])}
            }
        }
        if let Some(note) = note {
            p { class: "muted-note", {note} }
        }
    }
}

/// Spend by month, with a table view.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn SpendChart(trends: FuelTrends, units: Preferences) -> Element {
    let mut table = use_signal(|| false);
    let currency = units.currency;
    let money = move |minor: i64| show_money(minor, currency, currency);
    let months = trends.months;
    let (columns, ticks, range) = spend_columns(&months, currency);
    let every = labelled_months(months.len());
    let fills = |month: &MonthSpend| {
        tr_with(
            messages::REPORTS_FILL_COUNT,
            &[(
                "count",
                count(usize::try_from(month.fills).unwrap_or(usize::MAX)),
            )],
        )
    };
    rsx! {
        div { class: "fuel-chart-head",
            h3 { class: "section-heading", {tr(messages::REPORTS_SPEND).to_uppercase()} }
            button { class: "link-button", r#type: "button", onclick: move |_| table.set(!table()),
                {tr(if table() { messages::FUEL_SHOW_CHART } else { messages::FUEL_SHOW_TABLE })}
            }
        }
        if months.is_empty() {
            p { class: "placeholder", {tr(messages::REPORTS_NO_FILLS)} }
        } else if table() {
            div { class: "report-scroll",
                table { class: "report-table",
                    thead {
                        tr {
                            th { scope: "col", {tr(messages::REPORTS_MONTH)} }
                            th { scope: "col", class: "number", {tr(messages::REPORTS_SPEND_COLUMN)} }
                            th { scope: "col", class: "number", {tr(messages::REPORTS_VOLUME)} }
                            th { scope: "col", class: "number", {tr(messages::REPORTS_FILLS)} }
                        }
                    }
                    tbody {
                        for month in months.iter().rev() {
                            tr { key: "{month.year}-{month.month}",
                                th { scope: "row", {month_text(month)} }
                                td { class: "number", {money(month.cost_minor)} }
                                td { class: "number", {show_volume(month.volume_ml, units.volume)} }
                                td { class: "number", "{month.fills}" }
                            }
                        }
                    }
                }
            }
        } else {
            svg {
                class: "report-trend chart",
                view_box: "0 0 {SPEND_PLOT.width} {SPEND_PLOT.height}",
                role: "img",
                "aria-label": tr(messages::REPORTS_SPEND),
                YAxis { plot: SPEND_PLOT, ticks, range, unit: currency.symbol(currency) }
                for (index, (month, column)) in months.iter().zip(columns).enumerate() {
                    g { key: "{month.year}-{month.month}",
                        if column.height > 0.0 {
                            rect { class: "report-month", x: "{column.x}", y: "{column.top}", width: "{column.width}", height: "{column.height}" }
                        }
                        // The hover target spans the whole slot, so an empty month says so too.
                        rect { class: "report-hover", x: "{column.x}", y: "{SPEND_PLOT.top}", width: "{column.width}", height: "{SPEND_PLOT.floor() - SPEND_PLOT.top}",
                            title { {format!("{}: {} · {} · {}", month_text(month), money(month.cost_minor), show_volume(month.volume_ml, units.volume), fills(month))} }
                        }
                        if index % every == 0 {
                            text { class: "chart-axis", x: "{column.x + column.width / 2.0}", y: "{SPEND_PLOT.height - 6.0}", text_anchor: "middle", {tr(month_name(month.month))} }
                        }
                    }
                }
            }
        }
    }
}

/// Economy by year: a bar per year from zero, its average and stretches at the end.
#[component]
fn EconomyYears(years: Vec<(i32, Average)>, units: Preferences) -> Element {
    let most = years
        .iter()
        .map(|(_, average)| plotted(average.economy, &units))
        .fold(0.0, f64::max);
    rsx! {
        h3 { class: "section-heading", {tr_with(messages::REPORTS_ECONOMY_YEARS, &[("unit", MessageArg::from(economy_abbr(units.economy).as_str()))]).to_uppercase()} }
        if years.is_empty() {
            p { class: "placeholder", {tr(messages::REPORTS_NO_ECONOMY)} }
        }
        div { class: "fuel-group",
            for (year, average) in years {
                div { key: "{year}", class: "fuel-band",
                    span { class: "fuel-band-label", "{year}" }
                    span { class: "fuel-band-track",
                        span { class: "fuel-band-bar", style: "width: {plotted(average.economy, &units) * 100.0 / most.max(f64::EPSILON):.1}%" }
                    }
                    span { class: "fuel-band-value",
                        {format!("{} · {}", show_economy(average.economy, units.economy), tr_with(messages::FUEL_STRETCHES, &[("count", count(average.stretches))]))}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
