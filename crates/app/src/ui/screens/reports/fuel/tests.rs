use super::*;

fn month(year: i32, month: u8, dollars: i64) -> MonthSpend {
    MonthSpend {
        year,
        month,
        cost_minor: dollars * 100,
        volume_ml: 0,
        fills: u32::from(dollars > 0),
    }
}

#[test]
fn periods_start_a_year_or_two_back_or_at_the_first_fill() {
    let now = UnixMillis::from_millis(1_767_225_600_000);
    assert_eq!(
        Period::Year.start(now),
        Some(UnixMillis::from_millis(now.as_millis() - 365 * DAY))
    );
    assert_eq!(
        Period::TwoYears.start(now),
        Some(UnixMillis::from_millis(now.as_millis() - 730 * DAY))
    );
    assert_eq!(Period::All.start(now), None);
}

#[test]
fn spend_columns_stand_on_the_floor_and_empty_months_have_none() {
    let months = [month(2026, 1, 120), month(2026, 2, 0), month(2026, 3, 240)];
    let (columns, ticks, range) = spend_columns(&months, CurrencyCode::USD);
    assert_eq!(columns.len(), 3);
    assert!((range.0).abs() < f64::EPSILON, "from zero");
    assert!(ticks.last().copied().unwrap() >= 240.0);
    for column in &columns {
        assert!((column.top + column.height - SPEND_PLOT.floor()).abs() < 1e-9);
    }
    assert!(columns[1].height.abs() < 1e-9, "February: nothing");
    assert!(columns[2].height > columns[0].height);
    assert!(columns[0].x < columns[1].x);
}

#[test]
fn about_six_month_names_under_the_spend_chart() {
    assert_eq!(labelled_months(12), 2);
    assert_eq!(labelled_months(24), 4);
    assert_eq!(labelled_months(3), 1);
    assert_eq!(labelled_months(0), 1);
}
