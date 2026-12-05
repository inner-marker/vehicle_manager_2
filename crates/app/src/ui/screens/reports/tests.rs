use super::*;
use domain::report::{VehicleYear, YearCosts};
use domain::test_support::test_id;

fn vehicle(dimension: Option<MeterDimension>, distance: Option<i64>, fuel: i64) -> VehicleYear {
    VehicleYear {
        asset: test_id(1),
        name: "Test truck".to_owned(),
        archived: false,
        dimension,
        costs: YearCosts {
            distance,
            home: Costs {
                fuel,
                work: 0,
                send_outs: 0,
            },
            ..YearCosts::empty(2026)
        },
    }
}

#[test]
fn the_chart_or_table_choice_is_remembered_by_name() {
    for view in [CostsView::Table, CostsView::Chart] {
        assert_eq!(CostsView::from_key(Some(view.key())), view);
    }
    assert_eq!(
        CostsView::from_key(None),
        CostsView::Table,
        "the table first"
    );
    assert_eq!(CostsView::from_key(Some("pie")), CostsView::Table);
}

#[test]
fn bars_are_shares_of_the_widest() {
    let costs = Costs {
        fuel: 2_000,
        work: 1_000,
        send_outs: 0,
    };
    let near = |got: [f64; 3], want: [f64; 3]| {
        got.iter()
            .zip(want)
            .all(|(got, want)| (got - want).abs() < 1e-9)
    };
    assert!(near(widths(&costs, 4_000), [50.0, 25.0, 0.0]));
    assert!(near(widths(&costs, 0), [0.0; 3]), "nothing spent: no bars");
}

#[test]
fn distance_and_per_mile_or_hour_or_a_dash() {
    let usd = CurrencyCode::USD;
    // 100 miles for $31.00.
    let truck = vehicle(Some(MeterDimension::Distance), Some(160_934), 3_100);
    assert_eq!(
        per_text(
            truck.costs.home.total(),
            truck.costs.distance,
            truck.dimension,
            usd,
            DistanceUnit::Miles
        ),
        "$0.31"
    );
    assert!(
        distance_text(
            Some(160_934),
            Some(MeterDimension::Distance),
            DistanceUnit::Miles
        )
        .starts_with("100")
    );
    // 200 hours for $226.00.
    let generator = vehicle(Some(MeterDimension::Duration), Some(200 * 3_600), 22_600);
    assert!(
        per_text(
            generator.costs.home.total(),
            generator.costs.distance,
            generator.dimension,
            usd,
            DistanceUnit::Miles
        )
        .contains("$1.13")
    );
    assert!(
        distance_text(
            Some(200 * 3_600),
            Some(MeterDimension::Duration),
            DistanceUnit::Miles
        )
        .contains("200")
    );
    // No readings to compare, or no meter.
    let trailer = vehicle(None, None, 9_500);
    assert_eq!(
        per_text(
            trailer.costs.home.total(),
            trailer.costs.distance,
            trailer.dimension,
            usd,
            DistanceUnit::Miles
        ),
        "—"
    );
    assert_eq!(
        distance_text(None, Some(MeterDimension::Distance), DistanceUnit::Miles),
        "—"
    );
}
