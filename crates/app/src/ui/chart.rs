//! The app's charts' shared pieces (Phase 6 milestone 5, decision #092; sketch
//! `docs/ui-sketches/p6m5-reports-options.svg` part 5): drawn as inline SVG, no chart library.
//!
//! - **One value axis** with round steps ([`nice_ticks`]: 1, 2, or 5 times a power of ten),
//!   its unit above it, and recessive gridlines ([`YAxis`]); never two scales on one chart.
//! - **Time along the bottom** by month ([`month_labels`]), thinned so labels never crowd.
//! - **A labelled reference line** (an average, [`RefLine`]).
//! - **Point labels** only where they help (the best, the last), placed so they don't sit on
//!   the reference line's label ([`label_above`]).
//!
//! Text wears the text colours; marks wear the accent (`main.css`, `.chart`).

use dioxus::prelude::*;
use domain::i18n::{MessageId, messages};
use domain::location::TimeZone;
use domain::time::UnixMillis;

use crate::ui::tr;

/// A chart's drawing area, in its own units (the SVG scales to the width it's given).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Plot {
    /// The whole width.
    pub width: f64,
    /// The whole height.
    pub height: f64,
    /// Room on the left, for the value axis.
    pub left: f64,
    /// Room above, for the unit and labels.
    pub top: f64,
    /// Room below, for the time axis.
    pub bottom: f64,
}

impl Plot {
    /// Where `value` sits up the plot, in `range`.
    #[must_use]
    pub(crate) fn y_at(&self, value: f64, (low, high): (f64, f64)) -> f64 {
        let inner = self.height - self.top - self.bottom;
        self.top + inner - (value - low) / (high - low).max(f64::EPSILON) * inner
    }

    /// Where item `index` of `total` sits across the plot (evenly spaced, with a little room
    /// at each end).
    #[must_use]
    pub(crate) fn x_at(&self, index: usize, total: usize) -> f64 {
        let span = self.width - self.left - 16.0;
        let steps = as_f64(total.saturating_sub(1).max(1));
        self.left + 8.0 + span * as_f64(index) / steps
    }

    /// The bottom of the plot (the zero line for bars).
    #[must_use]
    pub(crate) fn floor(&self) -> f64 {
        self.height - self.bottom
    }
}

/// A count as a float, for positions.
fn as_f64(value: usize) -> f64 {
    f64::from(u32::try_from(value).unwrap_or(u32::MAX))
}

/// Round axis steps covering `low` to `high` with about `wanted` intervals: each step is 1, 2,
/// or 5 times a power of ten, and the range is widened to whole steps. Returns the ticks and
/// the range they cover. An empty or flat range gets a step of 1 around it.
#[must_use]
pub(crate) fn nice_ticks(low: f64, high: f64, wanted: u32) -> (Vec<f64>, (f64, f64)) {
    let (low, high) = if low.is_finite() && high.is_finite() && high > low {
        (low, high)
    } else if low.is_finite() {
        (low - 1.0, low + 1.0)
    } else {
        (0.0, 1.0)
    };
    let rough = (high - low) / f64::from(wanted.max(1));
    let power = 10_f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|each| each * power)
        .find(|each| *each >= rough)
        .unwrap_or(10.0 * power);
    let start = (low / step).floor() * step;
    let end = (high / step).ceil() * step;
    // Snap away float dust (3.4000000000000004) to the step's decimals.
    let scale = 10_f64.powf((-step.log10().floor()).max(0.0));
    let snap = |value: f64| (value * scale).round() / scale;
    let mut ticks = Vec::new();
    let mut tick = start;
    while tick <= end + step / 1_000.0 {
        ticks.push(snap(tick));
        tick += step;
    }
    (ticks, (snap(start), snap(end)))
}

/// A tick's text: whole numbers without decimals, others with as few as the step needs.
#[must_use]
pub(crate) fn tick_text(value: f64, step: f64) -> String {
    if step >= 1.0 || value.fract().abs() < f64::EPSILON {
        format!("{value:.0}")
    } else if step >= 0.1 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    }
}

/// Whether a point's label goes above it (`true`) or below: above, unless that would sit on a
/// reference line's label at `reference_y` (within a line's height), or run off the top.
#[must_use]
pub(crate) fn label_above(point_y: f64, reference_y: Option<f64>, plot: &Plot) -> bool {
    let above = point_y - 10.0;
    let clashes = reference_y.is_some_and(|line| (above - (line - 5.0)).abs() < 12.0);
    let off_top = above < plot.top - 4.0;
    !(clashes || off_top)
}

/// A month's short name ("Jan").
#[must_use]
pub(crate) fn month_name(month: u8) -> MessageId {
    match month {
        1 => messages::MONTH_1,
        2 => messages::MONTH_2,
        3 => messages::MONTH_3,
        4 => messages::MONTH_4,
        5 => messages::MONTH_5,
        6 => messages::MONTH_6,
        7 => messages::MONTH_7,
        8 => messages::MONTH_8,
        9 => messages::MONTH_9,
        10 => messages::MONTH_10,
        11 => messages::MONTH_11,
        _ => messages::MONTH_12,
    }
}

/// `at`'s local year and month, where `zone` says.
#[must_use]
pub(crate) fn year_month(at: UnixMillis, zone: &TimeZone) -> Option<(i32, u8)> {
    let (date, _) = domain::dates::utc_to_local(at, zone).ok()?;
    Some((date.get(..4)?.parse().ok()?, date.get(5..7)?.parse().ok()?))
}

/// The time axis's labels for points at `times` (in order): the month's name at the first
/// point of each month, thinned to at most `most` so they never crowd. Each is the point's
/// index and its month.
#[must_use]
pub(crate) fn month_labels(times: &[UnixMillis], zone: &TimeZone, most: usize) -> Vec<(usize, u8)> {
    let mut starts: Vec<(usize, u8)> = Vec::new();
    let mut last = None;
    for (index, at) in times.iter().enumerate() {
        let Some(month) = year_month(*at, zone) else {
            continue;
        };
        if last != Some(month) {
            starts.push((index, month.1));
            last = Some(month);
        }
    }
    let every = starts.len().div_ceil(most.max(1)).max(1);
    starts.into_iter().step_by(every).collect()
}

/// The value axis: gridlines at each tick, their values on the left, and the unit above.
#[component]
pub(crate) fn YAxis(plot: Plot, ticks: Vec<f64>, range: (f64, f64), unit: String) -> Element {
    let step = ticks
        .get(1)
        .zip(ticks.first())
        .map_or(1.0, |(second, first)| second - first);
    rsx! {
        text { class: "chart-unit", x: "{plot.left - 6.0}", y: "{plot.top - 6.0}", text_anchor: "end", {unit} }
        for value in ticks {
            g { key: "t{value}",
                line { class: "chart-grid", x1: "{plot.left}", x2: "{plot.width}", y1: "{plot.y_at(value, range)}", y2: "{plot.y_at(value, range)}" }
                text { class: "chart-axis", x: "{plot.left - 6.0}", y: "{plot.y_at(value, range) + 4.0}", text_anchor: "end", {tick_text(value, step)} }
            }
        }
    }
}

/// The time axis's month names, under the points they start at.
#[component]
pub(crate) fn MonthAxis(plot: Plot, labels: Vec<(f64, u8)>) -> Element {
    rsx! {
        for (x, month) in labels {
            text { key: "m{x}", class: "chart-axis", x: "{x}", y: "{plot.height - 6.0}", text_anchor: "middle", {tr(month_name(month))} }
        }
    }
}

/// A labelled reference line across the plot (e.g. "average 18.7").
#[component]
pub(crate) fn RefLine(plot: Plot, y: f64, label: String) -> Element {
    rsx! {
        line { class: "chart-average", x1: "{plot.left}", x2: "{plot.width}", y1: "{y}", y2: "{y}" }
        text { class: "chart-axis chart-reference", x: "{plot.left + 6.0}", y: "{y - 5.0}", {label} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLOT: Plot = Plot {
        width: 600.0,
        height: 200.0,
        left: 44.0,
        top: 24.0,
        bottom: 24.0,
    };

    #[test]
    fn axis_steps_are_round_and_cover_the_values() {
        let (ticks, range) = nice_ticks(17.6, 20.4, 4);
        assert_eq!(ticks, [17.0, 18.0, 19.0, 20.0, 21.0]);
        assert_eq!(range, (17.0, 21.0));
        let (ticks, _) = nice_ticks(0.0, 4_400.0, 4);
        assert_eq!(ticks, [0.0, 2_000.0, 4_000.0, 6_000.0]);
        let (ticks, _) = nice_ticks(3.4, 3.92, 4);
        assert_eq!(ticks, [3.4, 3.6, 3.8, 4.0]);
        let (ticks, _) = nice_ticks(9.8, 9.8, 4);
        assert!(
            ticks.len() >= 2,
            "a flat line still gets an axis: {ticks:?}"
        );
        assert_eq!(
            nice_ticks(f64::INFINITY, f64::NEG_INFINITY, 4).1,
            (0.0, 1.0)
        );
    }

    #[test]
    fn tick_text_has_only_the_decimals_the_step_needs() {
        assert_eq!(tick_text(20.0, 1.0), "20");
        assert_eq!(tick_text(3.5, 0.1), "3.5");
        assert_eq!(tick_text(3.0, 0.5), "3");
        assert_eq!(tick_text(0.05, 0.05), "0.05");
    }

    #[test]
    fn a_label_moves_below_when_it_would_sit_on_the_average() {
        let average = PLOT.y_at(18.7, (14.0, 22.0));
        assert!(label_above(
            PLOT.y_at(20.4, (14.0, 22.0)),
            Some(average),
            &PLOT
        ));
        assert!(
            !label_above(average + 3.0, Some(average), &PLOT),
            "just under the average: below it"
        );
        assert!(!label_above(PLOT.top, None, &PLOT), "at the top: below");
    }

    #[test]
    fn month_labels_mark_each_month_and_never_crowd() {
        let zone = TimeZone::parse("UTC").unwrap();
        let day = 86_400_000;
        let start = 1_767_225_600_000; // 1 Jan 2026
        let times: Vec<UnixMillis> = (0..365)
            .step_by(10)
            .map(|n| UnixMillis::from_millis(start + n * day))
            .collect();
        let every_month = month_labels(&times, &zone, 12);
        assert_eq!(
            every_month
                .iter()
                .map(|(_, month)| *month)
                .collect::<Vec<_>>(),
            (1..=12).collect::<Vec<u8>>()
        );
        assert_eq!(
            every_month[1].0, 4,
            "February starts at the 5th point (31 Jan + …)"
        );
        let thinned = month_labels(&times, &zone, 5);
        assert!(thinned.len() <= 5);
        assert_eq!(thinned[0].1, 1);
    }

    #[test]
    fn points_and_values_land_inside_the_plot() {
        assert!((PLOT.y_at(14.0, (14.0, 22.0)) - PLOT.floor()).abs() < f64::EPSILON);
        assert!((PLOT.y_at(22.0, (14.0, 22.0)) - PLOT.top).abs() < f64::EPSILON);
        assert!((PLOT.x_at(0, 5) - 52.0).abs() < f64::EPSILON);
        assert!((PLOT.x_at(4, 5) - (600.0 - 8.0)).abs() < f64::EPSILON);
    }
}
