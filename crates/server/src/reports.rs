//! Reports on the server (Phase 6 milestone 5; decision #092): Household costs.
//!
//! [`household_costs`] works out each vehicle's running costs in one year with
//! [`domain::report`], in one pass over the vehicles the person can see (not a request per
//! vehicle). The Reports screen uses it, on the server and, from its copy, on the desktop
//! (offline too).
//!
//! **Which vehicles:** every one the person's role covers, by group (in the groups' order),
//! then name. An archived one (retired or disposed) is listed only in a year it had costs.
//! **Which years:** any with records for those vehicles, and this one.

use domain::access::{AssetScope, role_on};
use domain::api::ReportOutcome;
use domain::location::TimeZone;
use domain::log_area;
use domain::report::{HouseholdCosts, VehicleYear, YearCosts, local_year, vehicle_costs_of_events};
use storage::StorageError;

use crate::assets::{AssetsContext, person_preferences};

/// Household costs in `year` (this year, in `zone`, if `None`), for the vehicles the person
/// can see.
pub async fn household_costs(
    context: &AssetsContext<'_>,
    year: Option<i32>,
    zone: &TimeZone,
) -> ReportOutcome {
    let Ok(preferences) = person_preferences(context).await else {
        return ReportOutcome::Unavailable;
    };
    let this_year = local_year(context.clock.now(), zone);
    match report(
        context,
        year.unwrap_or(this_year),
        this_year,
        preferences.currency,
    )
    .await
    {
        Ok(report) => {
            tracing::debug!(target: log_area::APP, year = report.year, vehicles = report.vehicles.len(), "household costs");
            ReportOutcome::Costs {
                report: Box::new(report),
            }
        }
        Err(error) => {
            tracing::error!(target: log_area::APP, %error, "household costs: can't work them out");
            ReportOutcome::Unavailable
        }
    }
}

async fn report(
    context: &AssetsContext<'_>,
    year: i32,
    this_year: i32,
    currency: domain::preferences::CurrencyCode,
) -> Result<HouseholdCosts, StorageError> {
    let database = context.database;
    let groups = database.groups().await?;
    let group_place = |group| {
        groups
            .iter()
            .position(|(id, _)| *id == group)
            .unwrap_or(usize::MAX)
    };
    let mut visible: Vec<_> = database
        .assets()
        .await?
        .into_iter()
        .filter(|(id, asset)| {
            let scope = AssetScope {
                id: *id,
                group: asset.group,
            };
            role_on(&context.user.grants, scope).is_some()
        })
        .collect();
    // Stable: names stay in order within each group.
    visible.sort_by_key(|(_, asset)| group_place(asset.group));
    let mut years = vec![this_year, year];
    let mut vehicles = Vec::with_capacity(visible.len());
    for (id, asset) in visible {
        let costs = vehicle_costs_of_events(
            &database.events_of(id).await?,
            &database.meters_of(id).await?,
            currency,
        );
        years.extend(costs.years.iter().map(|each| each.year));
        let archived = !asset.status.shows_in_garage();
        let in_year = costs.year(year).cloned();
        if archived && !in_year.as_ref().is_some_and(YearCosts::has_costs) {
            continue;
        }
        vehicles.push(VehicleYear {
            asset: id,
            name: asset.name.as_str().to_owned(),
            archived,
            dimension: costs.dimension,
            costs: in_year.unwrap_or_else(|| YearCosts::empty(year)),
        });
    }
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();
    Ok(HouseholdCosts {
        year,
        years,
        currency,
        vehicles,
    })
}
