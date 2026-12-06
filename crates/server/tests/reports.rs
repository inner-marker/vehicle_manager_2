//! Household costs on the server (Phase 6 milestone 5; decision #092): each vehicle the person
//! can see, by group then name, with its running costs and distance in a year; the years with
//! records offered; a vehicle in a group the person can't see left out.

mod common;

// In a `#[cfg(test)]` module so clippy treats the helpers as test code too (unwrap allowed).
#[cfg(test)]
mod reports {
    use crate::common::{NOW, setup};
    use domain::access::{ActiveMode, GrantTarget, Role, RoleGrant};
    use domain::api::{AssetsOutcome, EventsOutcome, ReportOutcome};
    use domain::asset::AssetId;
    use domain::asset_form::{AssetForm, GroupForm};
    use domain::dates::EventDates;
    use domain::event::{EventInput, EventLocation, EventSource, FuelDetails, Reading};
    use domain::group::{GroupIcon, GroupId};
    use domain::location::{LocationSource, Place, TimeZone};
    use domain::meter::{EventKind, MeterDimension, MeterId};
    use domain::notes::Notes;
    use domain::preferences::CurrencyCode;
    use domain::report::Costs;
    use domain::test_support::{ManualClock, test_id};
    use domain::time::UnixMillis;
    use server::assets::{AssetsContext, add as add_vehicle, view as vehicle_page};
    use server::groups::{add_group, ensure_default_group};
    use server::health::Health;
    use server::reports::household_costs;
    use server::sessions::SignedIn;
    use storage::Database;

    const MILE: i64 = 1_609;
    const DAY: i64 = 24 * 60 * 60 * 1_000;

    fn context<'a>(
        database: &'a Database,
        user: &'a SignedIn,
        clock: &'a ManualClock,
    ) -> AssetsContext<'a> {
        AssetsContext {
            database,
            database_id: test_id(900),
            user,
            health: Health::Healthy,
            clock,
            origin: server::origin::Origin::Online,
        }
    }

    fn utc() -> TimeZone {
        TimeZone::parse("UTC").unwrap()
    }

    /// A vehicle of `kind` named `name` in `group`, and its first meter.
    async fn vehicle(
        database: &Database,
        admin: &SignedIn,
        clock: &ManualClock,
        group: GroupId,
        kind: &str,
        name: &str,
    ) -> (AssetId, Option<MeterId>) {
        let form = AssetForm {
            name: name.into(),
            ..AssetForm::new(kind, group)
        };
        let AssetsOutcome::Added { id, .. } =
            add_vehicle(&context(database, admin, clock), &form).await
        else {
            panic!("{name} wasn't added");
        };
        let AssetsOutcome::Asset { view } =
            vehicle_page(&context(database, admin, clock), id).await
        else {
            panic!("no page for {name}");
        };
        (id, view.meters.first().map(|(id, _)| *id))
    }

    /// A fuel-up `days_ago` at `miles`, costing `dollars`.
    fn fuel_up(
        asset: AssetId,
        odometer: MeterId,
        days_ago: i64,
        miles: i64,
        dollars: i64,
    ) -> EventInput {
        EventInput {
            asset,
            kind: EventKind::Fuel,
            dates: EventDates {
                start: UnixMillis::from_millis(NOW.as_millis() - days_ago * DAY),
                end: None,
                zone: utc(),
            },
            location: EventLocation {
                place: Some(Place::parse("Asheville", "North Carolina", "US").unwrap()),
                coordinates: None,
                accuracy_m: None,
                fix_time: None,
                source: LocationSource::Manual,
                place_name: None,
                saved_place: None,
                geocoder_version: None,
                missing_reason: None,
            },
            readings: vec![Reading {
                meter: odometer,
                value: miles * MILE,
                reset: false,
            }],
            skipped: vec![],
            fields: vec![],
            notes: Notes::default(),
            source: EventSource::Typed,
            performed_by: None,
            fuel: Some(FuelDetails {
                volume_ml: 40_000,
                cost_minor: Some(dollars * 100),
                currency: CurrencyCode::USD,
                filled_full: true,
                missed_previous: false,
                highway_pct: 50,
                towing_pct: 0,
                hauling_pct: 0,
                towed: vec![],
                reported_economy: None,
            }),
            work: None,
            lifecycle: None,
            reading_override: None,
        }
    }

    /// A truck and a car in the Garage and a third vehicle, "Plane", in the Hangar, with fuel-ups
    /// in 2022 and 2023 (NOW is 14 Nov 2023). Gives the Garage and the plane.
    async fn three_vehicles(
        database: &Database,
        jordan: &SignedIn,
        clock: &ManualClock,
    ) -> (GroupId, AssetId) {
        let admin = SignedIn {
            mode: ActiveMode::Admin,
            ..jordan.clone()
        };
        ensure_default_group(database, test_id(901), Health::Healthy, clock)
            .await
            .unwrap();
        add_group(
            &context(database, &admin, clock),
            &GroupForm {
                name: "Hangar".into(),
                icon: GroupIcon::Hangar,
            },
        )
        .await;
        let groups = database.groups().await.unwrap();
        let group = |hangar: bool| {
            groups
                .iter()
                .find(|(_, group)| (group.name.as_str() == "Hangar") == hangar)
                .unwrap()
                .0
        };
        let (garage, hangar) = (group(false), group(true));
        let (truck, odometer) =
            vehicle(database, &admin, clock, garage, "truck", "Test truck").await;
        let odometer = odometer.unwrap();
        let (car, car_odometer) =
            vehicle(database, &admin, clock, garage, "car", "Family car").await;
        let (plane, plane_meter) = vehicle(database, &admin, clock, hangar, "truck", "Plane").await;
        let jordans = context(database, jordan, clock);
        // 400 days ago is in 2022.
        for input in [
            fuel_up(truck, odometer, 400, 9_000, 50),
            fuel_up(truck, odometer, 40, 10_000, 60),
            fuel_up(truck, odometer, 10, 11_240, 70),
            fuel_up(car, car_odometer.unwrap(), 20, 500, 30),
            fuel_up(plane, plane_meter.unwrap(), 5, 1, 900),
        ] {
            let saved = server::events::add(&jordans, input).await;
            assert!(matches!(saved, EventsOutcome::Saved { .. }), "{saved:?}");
        }
        (garage, plane)
    }

    #[tokio::test]
    async fn each_visible_vehicles_costs_in_a_year() {
        let (_temp, database, jordan, mut sam) = setup().await;
        let clock = ManualClock::new(NOW);
        let (garage, plane) = three_vehicles(&database, &jordan, &clock).await;
        let jordans = context(&database, &jordan, &clock);

        // Jordan sees all three: the Garage's by name, then the Hangar's.
        let ReportOutcome::Costs { report } = household_costs(&jordans, None, &utc()).await else {
            panic!("no report");
        };
        assert_eq!(report.year, 2023, "this year");
        assert_eq!(report.years, [2023, 2022]);
        assert_eq!(report.currency, CurrencyCode::USD);
        assert_eq!(
            report
                .vehicles
                .iter()
                .map(|vehicle| vehicle.name.as_str())
                .collect::<Vec<_>>(),
            ["Family car", "Test truck", "Plane"]
        );
        let truck_row = &report.vehicles[1];
        assert_eq!(truck_row.costs.home.fuel, 13_000);
        // From the last reading in 2022 (9,000) to the last in 2023 (11,240).
        assert_eq!(truck_row.costs.distance, Some(2_240 * MILE));
        assert_eq!(truck_row.dimension, Some(MeterDimension::Distance));
        assert_eq!(
            report.total(),
            Costs {
                fuel: 13_000 + 3_000 + 90_000,
                ..Costs::default()
            }
        );

        // 2022: only the truck spent anything, but every active vehicle is listed.
        let ReportOutcome::Costs { report } = household_costs(&jordans, Some(2022), &utc()).await
        else {
            panic!("no 2022 report");
        };
        assert_eq!(report.vehicles.len(), 3);
        assert_eq!(report.total().fuel, 5_000);

        // Sam sees only the Garage: the plane is left out, and so are its costs.
        sam.grants = vec![RoleGrant {
            custom: None,
            user: sam.user,
            target: GrantTarget::Group(garage),
            role: Role::Driver,
        }];
        let ReportOutcome::Costs { report } =
            household_costs(&context(&database, &sam, &clock), None, &utc()).await
        else {
            panic!("no report for Sam");
        };
        assert_eq!(report.vehicles.len(), 2);
        assert!(report.vehicles.iter().all(|vehicle| vehicle.asset != plane));
        assert_eq!(report.total().fuel, 16_000);
    }
}
