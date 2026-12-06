use super::*;
use domain::report::Costs;

fn year(year: i32, fuel: i64, work: i64, send_outs: i64) -> YearCosts {
    YearCosts {
        home: Costs {
            fuel,
            work,
            send_outs,
        },
        ..YearCosts::empty(year)
    }
}

const USD: CurrencyCode = CurrencyCode::USD;

#[test]
fn columns_run_oldest_to_newest_on_a_round_scale_from_zero() {
    // Newest first, as the report lists them: $3,520, $3,100, $4,400 (dollars).
    let years = [
        year(2026, 214_000, 138_000, 0),
        year(2025, 220_000, 90_000, 0),
        year(2024, 300_000, 100_000, 40_000),
    ];
    let (drawn, ticks, range) = columns(&years, USD);
    let columns = drawn;
    assert_eq!(
        columns.iter().map(|column| column.year).collect::<Vec<_>>(),
        [2024, 2025, 2026]
    );
    assert_eq!(ticks, [0.0, 2_000.0, 4_000.0, 6_000.0]);
    assert!((range.0).abs() < f64::EPSILON);
    assert!(columns[0].x < columns[1].x && columns[1].x < columns[2].x);
    // The tallest column's top is at its total; its parts are stacked from the floor.
    assert!((columns[0].top - PLOT.y_at(4_400.0, range)).abs() < 1e-9);
    assert_eq!(columns[0].parts.len(), 3);
    assert!((columns[0].parts[0].1 + columns[0].parts[0].2 - PLOT.floor()).abs() < 1e-9);
    // No send-outs in 2026: two parts.
    assert_eq!(columns[2].parts.len(), 2);
    assert_eq!(columns[2].total, 352_000);
}

#[test]
fn one_year_is_one_column_no_wider_than_the_most() {
    let (one, ticks, _) = columns(&[year(2026, 5_000, 0, 0)], USD);
    assert_eq!(one.len(), 1);
    assert!(one[0].width <= MOST_WIDTH);
    assert!(ticks.len() >= 2);
    let (none, _, _) = columns(&[], USD);
    assert!(none.is_empty());
}

#[test]
fn a_year_without_costs_has_no_parts_but_still_a_column() {
    let (empty, _, range) = columns(&[year(2026, 0, 0, 0)], USD);
    assert!(empty[0].parts.is_empty());
    assert!((empty[0].top - PLOT.y_at(0.0, range)).abs() < 1e-9);
}

#[test]
fn ownership_dates_and_prices_or_a_dash() {
    let units = Preferences::default();
    let zone = TimeZone::parse("UTC").unwrap();
    let at = UnixMillis::from_millis(1_560_297_600_000); // 12 Jun 2019
    let price = Money {
        minor: 1_850_000,
        currency: USD,
    };
    let bought = when_and_price(Some((at, Some(price))), &zone, &units);
    assert!(
        bought.contains("2019") && bought.ends_with("$18500.00"),
        "{bought}"
    );
    assert!(!when_and_price(Some((at, None)), &zone, &units).contains('$'));
    assert_eq!(when_and_price(None, &zone, &units), "—");
}

#[test]
fn this_year_is_so_far() {
    assert!(year_label(2026, 2026).contains("so far"));
    assert_eq!(year_label(2025, 2026), "2025");
}
