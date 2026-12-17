//! Every screen's address. All screens render inside the [`Shell`] layout.

use dioxus::prelude::*;
use domain::i18n::{MessageId, messages};

use super::screens::{
    AllVehicles, Backup, CorrectEvent, Diagnostics, Due, DueList, EditEvent, EventDetail,
    GroupVehicles, Groups, Help, HelpPage, LogEvent, LogForm, LogService, Messages, NotFound,
    Places, RepairSquawk, Reports, Roles, Settings, SquawkDetail, Templates, Timeline, Users,
    VehicleDetail, VehicleReport, VehicleTab, VehicleTypes,
};
use super::shell::Shell;

/// The app's routes. Each variant renders the component of the same name.
#[derive(Debug, Clone, PartialEq, Routable)]
#[rustfmt::skip]
pub(crate) enum Route {
    #[layout(Shell)]
        // Every group's vehicles (#056); a group's own page is below.
        #[route("/")]
        AllVehicles {},
        #[route("/due")]
        Due {},
        // Due & squawks with one filter, from the Garage's fleet strip (#083).
        #[route("/due/:filter")]
        DueList { filter: String },
        #[route("/messages")]
        Messages {},
        #[route("/timeline")]
        Timeline {},
        #[route("/reports")]
        Reports {},
        // A vehicle's report: costs, fuel, or history (#092).
        #[route("/reports/:asset_id/:report")]
        VehicleReport { asset_id: String, report: String },
        // One group's vehicles (#056).
        #[route("/vehicles/group/:group_id")]
        GroupVehicles { group_id: String },
        // The UI says "vehicle"; the field is `asset_id` (AGENTS.md terminology rule).
        #[route("/vehicles/:asset_id")]
        VehicleDetail { asset_id: String },
        #[route("/log")]
        LogEvent {},
        // A fuel-up or reading form for one vehicle (step 6g).
        // A vehicle's page on one tab (e.g. back from an event to the Fuel tab).
        #[route("/vehicles/:asset_id/tab/:tab")]
        VehicleTab { asset_id: String, tab: String },
        #[route("/vehicles/:asset_id/log/:kind")]
        LogForm { asset_id: String, kind: String },
        // A maintenance job from a bundle (**Log this service**, #084).
        #[route("/vehicles/:asset_id/service/:bundle_id")]
        LogService { asset_id: String, bundle_id: String },
        // One event, and changing or correcting it (step 6h).
        #[route("/events/:event_id")]
        EventDetail { event_id: String },
        #[route("/events/:event_id/edit")]
        EditEvent { event_id: String },
        #[route("/events/:event_id/correct")]
        CorrectEvent { event_id: String },
        // One squawk (step 7f).
        #[route("/squawks/:squawk_id")]
        SquawkDetail { squawk_id: String },
        // A repair started from a squawk (step 7i, Repair this).
        #[route("/squawks/:squawk_id/repair")]
        RepairSquawk { squawk_id: String },
        #[route("/users")]
        Users {},
        // Managing groups (#058).
        #[route("/groups")]
        Groups {},
        // Each person's saved places (#060).
        #[route("/places")]
        Places {},
        // The household's schedule templates (#084).
        #[route("/templates")]
        Templates {},
        // The household's vehicle types (#090).
        #[route("/vehicle-types")]
        VehicleTypes {},
        // The household's own roles (#091).
        #[route("/roles")]
        Roles {},
        // Backing up and importing (#093).
        #[route("/backup")]
        Backup {},
        #[route("/settings")]
        Settings {},
        #[route("/diagnostics")]
        Diagnostics {},
        // The help pages (#096): the first topic, or one by its slug (`/help/formulas`).
        #[route("/help")]
        Help {},
        #[route("/help/:topic")]
        HelpPage { topic: String },
        // Anything else.
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}

impl Route {
    /// The title shown in the top bar for this screen (a group's page shows the group's name
    /// instead; see the shell).
    pub(crate) const fn title(&self) -> MessageId {
        match self {
            Self::AllVehicles {} => messages::NAV_ALL_VEHICLES,
            Self::GroupVehicles { .. } => messages::NAV_VEHICLES,
            Self::Due {} | Self::DueList { .. } => messages::NAV_DUE_AND_SQUAWKS,
            Self::Messages {} => messages::NAV_MESSAGES,
            Self::Timeline {} => messages::NAV_TIMELINE,
            Self::Reports {} | Self::VehicleReport { .. } => messages::NAV_REPORTS,
            Self::VehicleDetail { .. } | Self::VehicleTab { .. } => messages::SCREEN_VEHICLE_DETAIL,
            Self::LogEvent {} | Self::LogForm { .. } | Self::LogService { .. } => {
                messages::SCREEN_LOG_EVENT
            }
            Self::EventDetail { .. } => messages::SCREEN_EVENT,
            Self::EditEvent { .. } => messages::SCREEN_EDIT_EVENT,
            Self::CorrectEvent { .. } => messages::SCREEN_CORRECT_EVENT,
            Self::SquawkDetail { .. } => messages::SCREEN_SQUAWK,
            Self::RepairSquawk { .. } => messages::EVENT_KIND_REPAIR,
            Self::Users {} => messages::NAV_USERS,
            Self::Groups {} => messages::NAV_GROUPS,
            Self::Places {} => messages::NAV_PLACES,
            Self::Templates {} => messages::NAV_TEMPLATES,
            Self::VehicleTypes {} => messages::NAV_VEHICLE_TYPES,
            Self::Roles {} => messages::NAV_ROLES,
            Self::Backup {} => messages::NAV_BACKUP,
            Self::Settings {} => messages::NAV_SETTINGS,
            Self::Diagnostics {} => messages::NAV_DIAGNOSTICS,
            Self::Help {} | Self::HelpPage { .. } => messages::NAV_HELP,
            Self::NotFound { .. } => messages::SCREEN_NOT_FOUND,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    fn every_route() -> Vec<Route> {
        vec![
            Route::AllVehicles {},
            Route::GroupVehicles {
                group_id: "0192f3a4".to_owned(),
            },
            Route::Due {},
            Route::DueList {
                filter: "overdue".to_owned(),
            },
            Route::Messages {},
            Route::Timeline {},
            Route::Reports {},
            Route::VehicleReport {
                asset_id: "0192f3a4".to_owned(),
                report: "costs".to_owned(),
            },
            Route::VehicleDetail {
                asset_id: "0192f3a4".to_owned(),
            },
            Route::LogEvent {},
            Route::VehicleTab {
                asset_id: "0192f3a4".to_owned(),
                tab: "fuel".to_owned(),
            },
            Route::LogForm {
                asset_id: "0192f3a4".to_owned(),
                kind: "fuel".to_owned(),
            },
            Route::LogService {
                asset_id: "0192f3a4".to_owned(),
                bundle_id: "0192f3a7".to_owned(),
            },
            Route::EventDetail {
                event_id: "0192f3a5".to_owned(),
            },
            Route::EditEvent {
                event_id: "0192f3a5".to_owned(),
            },
            Route::CorrectEvent {
                event_id: "0192f3a5".to_owned(),
            },
            Route::SquawkDetail {
                squawk_id: "0192f3a6".to_owned(),
            },
            Route::RepairSquawk {
                squawk_id: "0192f3a6".to_owned(),
            },
            Route::Groups {},
            Route::Places {},
            Route::Templates {},
            Route::VehicleTypes {},
            Route::Roles {},
            Route::Backup {},
            Route::Settings {},
            Route::Diagnostics {},
            Route::Help {},
            Route::HelpPage {
                topic: "formulas".to_owned(),
            },
        ]
    }

    #[test]
    fn every_route_round_trips_through_its_path() {
        for route in every_route() {
            let path = route.to_string();
            assert_eq!(
                Route::from_str(&path).ok(),
                Some(route.clone()),
                "path {path}"
            );
        }
    }

    #[test]
    fn routes_use_the_planned_paths() {
        assert_eq!(Route::AllVehicles {}.to_string(), "/");
        assert_eq!(
            Route::GroupVehicles {
                group_id: "abc".to_owned()
            }
            .to_string(),
            "/vehicles/group/abc"
        );
        assert_eq!(Route::Due {}.to_string(), "/due");
        assert_eq!(
            Route::VehicleDetail {
                asset_id: "abc".to_owned()
            }
            .to_string(),
            "/vehicles/abc"
        );
        assert_eq!(Route::Help {}.to_string(), "/help");
        assert_eq!(
            Route::HelpPage {
                topic: domain::help::HelpTopic::Formulas.slug().to_owned()
            }
            .to_string(),
            "/help/formulas"
        );
    }

    #[test]
    fn unknown_paths_route_to_not_found() {
        let route = Route::from_str("/no/such/screen").ok();
        assert!(matches!(route, Some(Route::NotFound { .. })), "{route:?}");
    }
}
