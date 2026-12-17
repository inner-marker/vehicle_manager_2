//! A vehicle's Maintenance tab (milestone 7 step 7g; choice 15, the human's pick,
//! `docs/ui-sketches/p2m7-schedule-options-2.svg`).
//!
//! One tab, with a segmented control:
//! - **Schedule** (everyone): each requirement as a card, with its rules and when it was last
//!   done (the date, the reading, and the job); turned-off ones and the bundles below. With
//!   nothing set up, Maintainers get **Set it up** and **Copy from…**.
//! - **Jobs** (everyone): the vehicle's maintenance and repairs, drafts first (the Timeline's
//!   rows, see `timeline`).
//! - **Set up** (Maintainers, in Maintainer or Admin mode): the requirements and bundles, with
//!   dialogs to add and change them, and **Copy from…** while there are no requirements.
//!
//! The view is in the address: `/vehicles/:id/tab/maintenance`, `…/tab/jobs`, `…/tab/set-up`.

use dioxus::prelude::*;
use domain::api::{AssetView, AssetsOutcome, ReferenceView, RequirementView, ScheduleOutcome};
use domain::asset::AssetId;
use domain::dates::format_date;
use domain::help::Info;
use domain::i18n::{MessageArg, MessageId, Translator, messages};
use domain::label::Label;
use domain::location::TimeZone;
use domain::log_area;
use domain::meter::{Meter, MeterId, MeterUnit};
use domain::notes::Notes;
use domain::preferences::Preferences;
use domain::quantity::{parse_reading, reading_value, show_reading};
use domain::reference::ReferenceDocumentId;
use domain::requirement::{
    Applicability, Bundle, BundleId, CalendarUnit, ComplianceMode, DoneTask, IntervalRule,
    Requirement, RequirementId, check_bundle, check_rules, copy_schedule,
};

use super::compliance::{ComplianceChoices, TypedCompliance, chip_date, is_settled, status_chip};
use super::due_view::{DueChip, DueSettings, TypedDueSettings, left_text, step_class};
use super::problem_from_error;
use super::references::{
    ReferenceDialog, ReferenceLine, ReferencePicker, ReferenceSheet, short_name,
    summary as reference_summary, use_references,
};
use super::squawks::use_device_zone;
use super::timeline::{Shown, Timeline};
use super::vehicle_setup::{RowButtons, SectionHeading};
use crate::api;
use crate::data;
use crate::ui::routes::Route;
use crate::ui::units::use_units;
use crate::ui::vehicles::use_vehicles;
use crate::ui::{tr, tr_with};

/// The Maintenance tab's views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MaintenanceView {
    Schedule,
    /// The vehicle's specs (#084).
    Specs,
    Jobs,
    SetUp,
}

impl MaintenanceView {
    /// Its name in an address (`/vehicles/:id/tab/set-up`).
    pub(super) const fn slug(self) -> &'static str {
        match self {
            Self::Schedule => "maintenance",
            Self::Specs => "specs",
            Self::Jobs => "jobs",
            Self::SetUp => "set-up",
        }
    }

    /// The view an address names, if it's one of the Maintenance tab's.
    pub(super) fn from_slug(slug: &str) -> Option<Self> {
        [Self::Schedule, Self::Specs, Self::Jobs, Self::SetUp]
            .into_iter()
            .find(|view| view.slug() == slug)
    }

    const fn label(self) -> MessageId {
        match self {
            Self::Schedule => messages::MAINTENANCE_SCHEDULE,
            Self::Specs => messages::MAINTENANCE_SPECS,
            Self::Jobs => messages::MAINTENANCE_JOBS,
            Self::SetUp => messages::MAINTENANCE_SET_UP,
        }
    }
}

/// A vehicle's schedule, once loaded.
#[derive(Debug, Clone, PartialEq)]
struct Schedule {
    requirements: Vec<RequirementView>,
    bundles: Vec<(BundleId, Bundle)>,
    /// The vehicle's specs, by name (#084).
    specs: Vec<(domain::spec::SpecId, domain::spec::Spec)>,
    /// The vehicle's usages, the default first (#086).
    usages: Vec<(domain::usage::UsageId, domain::usage::Usage)>,
    may_configure: bool,
}

/// Loads `asset`'s schedule, again whenever `reloads` changes.
fn use_schedule(
    asset: AssetId,
    reloads: Signal<u32>,
) -> Signal<Option<Result<Schedule, MessageId>>> {
    let mut loaded = use_signal(|| None);
    use_effect(use_reactive!(|asset| {
        let _ = reloads();
        spawn(async move {
            let answer = match data::vehicle_schedule(asset).await {
                Ok(ScheduleOutcome::Schedule {
                    requirements,
                    bundles,
                    specs,
                    usages,
                    may_configure,
                    ..
                }) => {
                    tracing::debug!(target: log_area::UI, %asset, requirements = requirements.len(), specs = specs.len(), "schedule loaded");
                    Ok(Schedule {
                        requirements,
                        bundles,
                        specs,
                        usages,
                        may_configure,
                    })
                }
                Ok(other) => Err(refusal(&other)),
                Err(error) => Err(problem_from_error(&error).message()),
            };
            loaded.set(Some(answer));
        });
    }));
    loaded
}

/// A refusal's message.
fn refusal(outcome: &ScheduleOutcome) -> MessageId {
    match outcome {
        ScheduleOutcome::Invalid { problem } => problem.message(),
        ScheduleOutcome::InvalidSpec { problem } => problem.message(),
        ScheduleOutcome::InvalidUsage { problem } => problem.message(),
        ScheduleOutcome::NotFound => messages::VEHICLE_NOT_FOUND,
        ScheduleOutcome::NotAllowed => messages::VEHICLES_NOT_ALLOWED,
        ScheduleOutcome::Schedule { .. }
        | ScheduleOutcome::SavedRequirement { .. }
        | ScheduleOutcome::SavedBundle { .. }
        | ScheduleOutcome::SavedSpec { .. }
        | ScheduleOutcome::SavedUsage { .. }
        | ScheduleOutcome::Copied { .. }
        | ScheduleOutcome::Done
        | ScheduleOutcome::Unavailable => messages::SOMETHING_WENT_WRONG,
    }
}

/// The tab: the segmented control and the chosen view.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(super) fn MaintenanceTab(vehicle: AssetView, start: MaintenanceView) -> Element {
    let mut view = use_signal(|| start);
    let reloads = use_signal(|| 0_u32);
    let schedule = use_schedule(vehicle.id, reloads);
    use_effect(use_reactive!(|start| view.set(start)));
    let views: Vec<MaintenanceView> = [
        MaintenanceView::Schedule,
        MaintenanceView::Specs,
        MaintenanceView::Jobs,
        MaintenanceView::SetUp,
    ]
    .into_iter()
    .filter(|each| *each != MaintenanceView::SetUp || vehicle.can_configure)
    .collect();
    let current = if views.contains(&view()) {
        view()
    } else {
        MaintenanceView::Schedule
    };
    rsx! {
        div { class: "maintenance",
            div { class: "segmented maintenance-views", role: "tablist",
                for each in views {
                    button {
                        key: "{each:?}",
                        class: if each == current { "segment on" } else { "segment" },
                        role: "tab",
                        "aria-selected": each == current,
                        onclick: move |_| view.set(each),
                        {tr(each.label())}
                    }
                }
            }
            match (current, schedule()) {
                (MaintenanceView::Jobs, _) => rsx! { Timeline { view: vehicle, only: Some(Shown::Jobs) } },
                (_, None) => rsx! { p { class: "auth-loading", {tr(messages::LOADING)} } },
                (_, Some(Err(problem))) => rsx! { p { class: "placeholder", role: "alert", {tr(problem)} } },
                (MaintenanceView::Schedule, Some(Ok(loaded))) => rsx! {
                    ScheduleView { vehicle, schedule: loaded, reloads, on_set_up: move |()| view.set(MaintenanceView::SetUp) }
                },
                (MaintenanceView::Specs, Some(Ok(loaded))) => rsx! {
                    super::specs_view::SpecsView { vehicle, specs: loaded.specs, may_configure: loaded.may_configure, reloads }
                },
                (MaintenanceView::SetUp, Some(Ok(loaded))) => rsx! {
                    SetUpView { vehicle, schedule: loaded, reloads }
                },
            }
        }
    }
}

// --- Words for rules and last done -------------------------------------------------------

/// A meter's short unit name.
fn unit_abbr(unit: MeterUnit) -> String {
    tr(unit.abbr())
}

/// A date (`2026-11-30`) in the person's format.
fn civil_text(date: &str, units: &Preferences) -> String {
    let utc = TimeZone::utc();
    domain::dates::local_to_utc(date, "12:00", &utc)
        .ok()
        .and_then(|at| format_date(at, &utc, units.date_format, Translator::english()).ok())
        .unwrap_or_else(|| date.to_owned())
}

/// "6 months", "90 days", "2 years": a calendar rule's count, by its unit.
const fn calendar_count(unit: CalendarUnit) -> MessageId {
    match unit {
        CalendarUnit::Days => messages::SCHEDULE_DAYS,
        CalendarUnit::Months => messages::SCHEDULE_MONTHS,
        CalendarUnit::Years => messages::SCHEDULE_YEARS,
    }
}

/// A calendar unit's name in the rule's menu: "days", "months", "years".
const fn calendar_unit_label(unit: CalendarUnit) -> MessageId {
    match unit {
        CalendarUnit::Days => messages::SCHEDULE_UNIT_DAYS,
        CalendarUnit::Months => messages::SCHEDULE_MONTHS_LABEL,
        CalendarUnit::Years => messages::SCHEDULE_UNIT_YEARS,
    }
}

/// "First at 100,000 mi, then every 50,000 mi" (#090).
fn first_then(first: String, every: String) -> String {
    tr_with(
        messages::SCHEDULE_FIRST_THEN,
        &[
            ("first", MessageArg::from(first)),
            ("every", MessageArg::from(every)),
        ],
    )
}

/// "Every 5,000 mi or 6 months", "When needed", "On a fixed date · next 30 Nov 2026": a
/// requirement's rules, whichever comes first. `next` is a fixed date's next due date, if
/// known. Until it's `started` (done once, or "last done before these records" typed), a rule
/// with a different first interval reads "first at 100,000 mi, then every 50,000 mi" (#090).
fn rules_text(
    rules: &[IntervalRule],
    meters: &[(MeterId, Meter)],
    next: Option<&str>,
    started: bool,
    units: &Preferences,
) -> String {
    let mut periodic: Vec<String> = Vec::new();
    let mut chained: Vec<String> = Vec::new();
    let mut fixed: Option<String> = None;
    for rule in rules {
        match rule {
            IntervalRule::Meter {
                meter,
                every,
                first,
            } => {
                if let Some((_, meter)) = meters.iter().find(|(id, _)| id == meter) {
                    let shown = |value: i64| meter_amount(value, meter);
                    match first.filter(|_| !started) {
                        Some(first) => chained.push(first_then(shown(first), shown(*every))),
                        None => periodic.push(shown(*every)),
                    }
                }
            }
            IntervalRule::Calendar {
                every,
                unit,
                end_of_month,
                first,
            } => {
                let shown = |count: u16| calendar_amount(count, *unit, *end_of_month);
                match first.filter(|_| !started) {
                    Some(first) => chained.push(first_then(shown(first), shown(*every))),
                    None => periodic.push(shown(*every)),
                }
            }
            IntervalRule::Reaches { meter, at } => {
                if let Some((_, meter)) = meters.iter().find(|(id, _)| id == meter) {
                    let value = meter_amount(*at, meter);
                    periodic.push(tr_with(
                        messages::SCHEDULE_REACHES,
                        &[
                            ("meter", MessageArg::from(meter.name.as_str().to_owned())),
                            ("value", MessageArg::from(value)),
                        ],
                    ));
                }
            }
            IntervalRule::FixedDate { first } => {
                fixed = Some(match next.or(first.as_deref()) {
                    Some(date) => tr_with(
                        messages::SCHEDULE_FIXED_NEXT,
                        &[("date", MessageArg::from(civil_text(date, units)))],
                    ),
                    None => tr(messages::SCHEDULE_FIXED),
                });
            }
        }
    }
    let every = (!periodic.is_empty()).then(|| {
        tr_with(
            messages::SCHEDULE_EVERY,
            &[(
                "rules",
                MessageArg::from(periodic.join(&format!(" {} ", tr(messages::SCHEDULE_OR)))),
            )],
        )
    });
    or_joined(every.into_iter().chain(chained).chain(fixed).collect())
}

/// "5,000 mi": a value on `meter`, in its unit.
fn meter_amount(value: i64, meter: &Meter) -> String {
    format!(
        "{} {}",
        show_reading(value, meter.unit, meter.precision),
        unit_abbr(meter.unit)
    )
}

/// "6 months", or "2 years, by the month's end".
fn calendar_amount(count: u16, unit: CalendarUnit, end_of_month: bool) -> String {
    let count = tr_with(
        calendar_count(unit),
        &[("count", MessageArg::from(u32::from(count)))],
    );
    if end_of_month && unit != CalendarUnit::Days {
        format!("{count}, {}", tr(messages::SCHEDULE_END_OF_MONTH))
    } else {
        count
    }
}

/// "…, or first at …, or on a fixed date": each part after the first lower-cased at its start;
/// "When needed" for none.
fn or_joined(parts: Vec<String>) -> String {
    if parts.is_empty() {
        return tr(messages::SCHEDULE_WHEN_NEEDED);
    }
    let or = format!(", {} ", tr(messages::SCHEDULE_OR));
    parts
        .into_iter()
        .enumerate()
        .map(|(index, part)| {
            if index == 0 {
                return part;
            }
            let mut letters = part.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_lowercase().chain(letters).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(&or)
}

/// "3 Nov 2026 · 52,644 mi": when a requirement was last done, with the reading it resets
/// from (its meter rule's meter, or the first reading).
fn last_done_text(
    done: &DoneTask,
    requirement: &Requirement,
    meters: &[(MeterId, Meter)],
    zone: &TimeZone,
    units: &Preferences,
) -> String {
    let date =
        format_date(done.at, zone, units.date_format, Translator::english()).unwrap_or_default();
    let ruled = requirement.rules.iter().find_map(|rule| match rule {
        IntervalRule::Meter { meter, .. } | IntervalRule::Reaches { meter, .. } => Some(*meter),
        IntervalRule::Calendar { .. } | IntervalRule::FixedDate { .. } => None,
    });
    let reading = ruled
        .and_then(|meter| done.readings.iter().find(|reading| reading.meter == meter))
        .or_else(|| done.readings.first())
        .and_then(|reading| {
            let (_, meter) = meters.iter().find(|(id, _)| *id == reading.meter)?;
            Some(format!(
                "{} {}",
                show_reading(reading.value, meter.unit, meter.precision),
                unit_abbr(meter.unit)
            ))
        });
    match reading {
        Some(reading) => format!("{date} · {reading}"),
        None => date,
    }
}

// --- Schedule ----------------------------------------------------------------------------

/// The Schedule view: each requirement in use, with its rules and when it was last done.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ScheduleView(
    vehicle: AssetView,
    schedule: Schedule,
    reloads: Signal<u32>,
    on_set_up: EventHandler<()>,
) -> Element {
    let mut copying = use_signal(|| false);
    let known = use_references(reloads);
    let mut filter = use_signal(|| ScheduleFilter::Open);
    if schedule.requirements.is_empty() {
        return rsx! {
            section { class: "vehicle-panel schedule-empty",
                h3 { class: "schedule-empty-title", {tr(messages::SCHEDULE_EMPTY_TITLE)} }
                if schedule.may_configure {
                    p { class: "muted-note", {tr(messages::SCHEDULE_EMPTY_HINT)} }
                    div { class: "form-buttons",
                        button { class: "primary-button", r#type: "button", onclick: move |_| on_set_up.call(()), {tr(messages::SCHEDULE_SET_IT_UP)} }
                        button { class: "secondary-button", r#type: "button", onclick: move |_| copying.set(true), {tr(messages::SCHEDULE_COPY_FROM)} }
                    }
                } else {
                    p { class: "muted-note", {tr(messages::SCHEDULE_NOTHING_TRACKED)} }
                }
            }
            if copying() {
                CopyDialog { vehicle, reloads, on_close: move |()| copying.set(false) }
            }
        };
    }
    // Open (the default) hides complied, not-applicable, and turned-off ones; All shows them
    // (the human's note, milestone 9 test).
    let shown: Vec<RequirementView> = schedule
        .requirements
        .iter()
        .filter(|view| filter() == ScheduleFilter::All || is_open(view))
        .cloned()
        .collect();
    let hidden = schedule.requirements.len() - shown.len();
    // Your own schedule, then recalls and bulletins, each in its own section.
    let (recalls, own): (Vec<RequirementView>, Vec<RequirementView>) = shown
        .into_iter()
        .partition(|view| view.requirement.reference.is_some());
    let refs = known();
    let name_of = |id: RequirementId| {
        schedule
            .requirements
            .iter()
            .find(|view| view.id == id)
            .map(|view| view.requirement.name.as_str().to_owned())
            .unwrap_or_default()
    };
    rsx! {
        div { class: "schedule",
            div { class: "chip-row schedule-filter", role: "group",
                for each in [ScheduleFilter::Open, ScheduleFilter::All] {
                    button {
                        key: "{each:?}",
                        class: if filter() == each { "chip-filter on" } else { "chip-filter" },
                        r#type: "button",
                        "aria-pressed": filter() == each,
                        onclick: move |_| filter.set(each),
                        {tr(each.label())}
                    }
                }
            }
            if !own.is_empty() {
                h3 { class: "section-heading", {tr(messages::SCHEDULE_YOUR_SCHEDULE).to_uppercase()} }
                for view in own {
                    ScheduleCard { key: "{view.id}", view, vehicle: vehicle.clone(), refs: refs.clone() }
                }
            }
            if !recalls.is_empty() {
                h3 { class: "section-heading", {tr(messages::SCHEDULE_RECALLS).to_uppercase()} }
                for view in recalls {
                    ScheduleCard { key: "{view.id}", view, vehicle: vehicle.clone(), refs: refs.clone() }
                }
            }
            if filter() == ScheduleFilter::Open && hidden > 0 {
                p { class: "muted-note",
                    {tr_with(messages::SCHEDULE_HIDDEN, &[("count", MessageArg::from(i64::try_from(hidden).unwrap_or(i64::MAX)))])}
                }
            }
            if !schedule.bundles.is_empty() {
                h3 { class: "section-heading", {tr(messages::SCHEDULE_BUNDLES).to_uppercase()} }
                // A card each, like the requirements: its name, and what it covers.
                for (id, bundle) in schedule.bundles.clone() {
                    section { key: "{id}", class: "schedule-card",
                        div { class: "schedule-card-text",
                            span { class: "schedule-card-name", {bundle.name.as_str().to_owned()} }
                            span { class: "schedule-card-rules",
                                {tr_with(messages::SCHEDULE_BUNDLE_COVERS_LIST, &[(
                                    "names",
                                    MessageArg::from(bundle.requirements.iter().map(|id| name_of(*id)).collect::<Vec<_>>().join(", ")),
                                )])}
                            }
                        }
                        div { class: "schedule-card-last",
                            span { class: "schedule-card-label", {tr(messages::SCHEDULE_BUNDLE_LABEL).to_uppercase()} }
                            span { class: "schedule-card-when",
                                {tr_with(messages::SCHEDULE_BUNDLE_COUNT, &[("count", MessageArg::from(i64::try_from(bundle.requirements.len()).unwrap_or(i64::MAX)))])}
                            }
                            // A job with its tasks, parts pre-filled (5A, #084); not once the
                            // vehicle's disposal is finalized (#067).
                            if schedule.may_configure && vehicle.standing.takes_new_records {
                                Link {
                                    class: "primary-button log-service",
                                    to: Route::LogService { asset_id: vehicle.id.to_string(), bundle_id: id.to_string() },
                                    {tr(messages::SCHEDULE_LOG_SERVICE)}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Which requirements the Schedule shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScheduleFilter {
    /// What still applies: not complied with, applicable, and turned on.
    Open,
    /// Everything.
    All,
}

impl ScheduleFilter {
    const fn label(self) -> MessageId {
        match self {
            Self::Open => messages::SCHEDULE_FILTER_OPEN,
            Self::All => messages::SCHEDULE_FILTER_ALL,
        }
    }
}

/// Whether a requirement still applies: turned on, and neither complied with nor ruled out.
fn is_open(view: &RequirementView) -> bool {
    view.requirement.enabled && !is_settled(view.status)
}

/// What a requirement's card or row says under its name: its rules (a recurring one), or
/// "One-time" and the recall it's for; and why it doesn't apply, if it doesn't.
fn detail_line(
    view: &RequirementView,
    meters: &[(MeterId, Meter)],
    refs: &[ReferenceView],
    units: &Preferences,
) -> String {
    let requirement = &view.requirement;
    let mut parts = Vec::new();
    if requirement.mode == ComplianceMode::OneTime {
        parts.push(tr(ComplianceMode::OneTime.label()));
    } else {
        parts.push(rules_text(
            &requirement.rules,
            meters,
            view.last_done
                .as_ref()
                .and_then(|done| done.next_due.as_deref()),
            view.last_done.is_some() || requirement.before_records.is_some(),
            units,
        ));
    }
    if let Some(found) = requirement
        .reference
        .and_then(|id| refs.iter().find(|known| known.id == id))
    {
        parts.push(reference_summary(&found.document));
    }
    if let Applicability::NotApplicable { reason } = &requirement.applicability {
        parts.push(reason.as_str().to_owned());
    }
    parts.join(" · ")
}

/// One requirement in the Schedule: its name, status chip, what it says, the recall it's for
/// (opens it), and when it was last done.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ScheduleCard(view: RequirementView, vehicle: AssetView, refs: Vec<ReferenceView>) -> Element {
    let units = use_units();
    let zone = use_device_zone();
    let mut showing = use_signal(|| false);
    let chip = if view.requirement.enabled {
        status_chip(view.status, &view.requirement.applicability, |at| {
            chip_date(at, &zone(), &units())
        })
    } else {
        Some((tr(messages::SCHEDULE_OFF), "status-chip muted"))
    };
    let reference = view.requirement.reference;
    // What's due (1A, #082): the step's colour on the card's edge, its chip, what's left.
    let step = view.due.as_ref().map(|due| due.step);
    let card_class = step.map_or("schedule-card".to_owned(), |step| {
        format!("schedule-card {}", step_class(step))
    });
    let left = view.due.as_ref().map(|due| {
        (
            step_class(due.step),
            left_text(due, &vehicle.meters, &units()),
        )
    });
    rsx! {
        section { class: card_class,
            div { class: "schedule-card-text",
                span { class: "schedule-card-name",
                    {view.requirement.name.as_str().to_owned()}
                    if let Some((text, class)) = chip {
                        span { class, {text} }
                    }
                    if let Some(step) = step {
                        DueChip { step }
                    }
                }
                if let Some((class, text)) = left {
                    span { class: "due-left {class}", {text} }
                }
                span { class: "schedule-card-rules", {detail_line(&view, &vehicle.meters, &refs, &units())} }
                if reference.is_some() {
                    button { class: "link-button", r#type: "button", onclick: move |_| showing.set(true), {format!("{} ›", tr(messages::REFERENCE_OPEN))} }
                }
            }
            div { class: "schedule-card-last",
                span { class: "schedule-card-label", {tr(messages::SCHEDULE_LAST_DONE).to_uppercase()} }
                match &view.last_done {
                    Some(done) => rsx! {
                        span { class: "schedule-card-when", {last_done_text(done, &view.requirement, &vehicle.meters, &zone(), &units())} }
                        Link { class: "schedule-card-job", to: Route::EventDetail { event_id: done.event.to_string() }, {tr(messages::SCHEDULE_THE_JOB)} }
                    },
                    None => rsx! { span { class: "schedule-card-when muted", {tr(messages::SCHEDULE_NOT_DONE)} } },
                }
            }
        }
        if let (Some(id), true) = (reference, showing()) {
            ReferenceSheet { id, vehicle, on_close: move |()| showing.set(false) }
        }
    }
}

// --- Set up ------------------------------------------------------------------------------

/// What a dialog in Set up is doing.
#[derive(Debug, Clone, PartialEq)]
enum Editing {
    NewRequirement,
    Requirement(RequirementId, Requirement),
    NewBundle,
    Bundle(BundleId, Bundle),
    RemoveRequirement(RequirementId, String),
    RemoveBundle(BundleId, String),
    Copy,
    /// **Save as template…** (#084).
    SaveTemplate,
    /// **+ Recall or bulletin**: new, or one already recorded (1B).
    PickReference,
    NewReference,
    LinkReference(Box<ReferenceView>),
    /// A recall's own view (after adding one, to attach its PDF).
    ShowReference(ReferenceDocumentId),
}

/// The Set up view: the requirements and bundles, with their dialogs.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn SetUpView(vehicle: AssetView, schedule: Schedule, reloads: Signal<u32>) -> Element {
    let units = use_units();
    let mut editing = use_signal(|| None::<Editing>);
    let known = use_references(reloads);
    let linked: Vec<ReferenceDocumentId> = schedule
        .requirements
        .iter()
        .filter_map(|view| view.requirement.reference)
        .collect();
    let refs = known();
    let name_of = |id: RequirementId| {
        schedule
            .requirements
            .iter()
            .find(|view| view.id == id)
            .map(|view| view.requirement.name.as_str().to_owned())
            .unwrap_or_default()
    };
    let close = move |()| editing.set(None);
    rsx! {
        section { class: "setup-section",
            SectionHeading { title: messages::SCHEDULE_REQUIREMENTS,
                div { class: "setup-row-buttons",
                    if schedule.requirements.is_empty() {
                        button { class: "secondary-button", onclick: move |_| editing.set(Some(Editing::Copy)), {tr(messages::SCHEDULE_COPY_FROM)} }
                        Link { class: "secondary-button", to: Route::Templates {}, {tr(messages::TEMPLATE_FROM)} }
                    } else {
                        button { class: "secondary-button", onclick: move |_| editing.set(Some(Editing::SaveTemplate)), {tr(messages::TEMPLATE_SAVE_AS)} }
                    }
                    button { class: "secondary-button", onclick: move |_| editing.set(Some(Editing::NewRequirement)), {tr(messages::SCHEDULE_ADD_REQUIREMENT)} }
                    // Nothing new once the vehicle's disposal is finalized (#067).
                    if vehicle.standing.takes_new_records {
                        button { class: "secondary-button", onclick: move |_| editing.set(Some(Editing::PickReference)), {tr(messages::SCHEDULE_ADD_REFERENCE)} }
                    }
                }
            }
            if schedule.requirements.is_empty() {
                p { class: "muted-note", {tr(messages::SCHEDULE_NONE_YET)} }
            }
            for view in schedule.requirements.clone() {
                div { key: "{view.id}", class: if view.requirement.enabled { "setup-row" } else { "setup-row off" },
                    div { class: "setup-row-text",
                        span { class: "setup-row-name", {view.requirement.name.as_str().to_owned()} }
                        span { class: "setup-row-detail", {detail_line(&view, &vehicle.meters, &refs, &units())} }
                        if !view.requirement.enabled {
                            span { class: "setup-row-detail", {tr(messages::SCHEDULE_OFF)} }
                        }
                    }
                    RowButtons {
                        on_edit: {
                            let view = view.clone();
                            move |()| editing.set(Some(Editing::Requirement(view.id, view.requirement.clone())))
                        },
                        on_remove: {
                            let view = view.clone();
                            move |()| editing.set(Some(Editing::RemoveRequirement(view.id, view.requirement.name.as_str().to_owned())))
                        },
                    }
                }
            }
        }
        section { class: "setup-section",
            SectionHeading { title: messages::SCHEDULE_BUNDLES,
                if !schedule.requirements.is_empty() {
                    button { class: "secondary-button", onclick: move |_| editing.set(Some(Editing::NewBundle)), {tr(messages::SCHEDULE_ADD_BUNDLE)} }
                }
            }
            if schedule.bundles.is_empty() {
                p { class: "muted-note", {tr(messages::SCHEDULE_NO_BUNDLES)} }
            }
            for (id, bundle) in schedule.bundles.clone() {
                div { key: "{id}", class: "setup-row",
                    div { class: "setup-row-text",
                        span { class: "setup-row-name", {bundle.name.as_str().to_owned()} }
                        span { class: "setup-row-detail",
                            {bundle.requirements.iter().map(|id| name_of(*id)).collect::<Vec<_>>().join(", ")}
                        }
                    }
                    RowButtons {
                        on_edit: {
                            let bundle = bundle.clone();
                            move |()| editing.set(Some(Editing::Bundle(id, bundle.clone())))
                        },
                        on_remove: {
                            let name = bundle.name.as_str().to_owned();
                            move |()| editing.set(Some(Editing::RemoveBundle(id, name.clone())))
                        },
                    }
                }
            }
        }
        p { class: "muted-note", {tr(messages::SCHEDULE_REMOVE_NOTE)} }
        // Its usages (3A, #086).
        super::readiness_view::UsagesSection { vehicle: vehicle.clone(), usages: schedule.usages.clone(), reloads }
        match editing() {
            None => rsx! {},
            Some(Editing::NewRequirement) => rsx! { RequirementDialog { vehicle, existing: None, specs: schedule.specs.clone(), usages: schedule.usages.clone(), reloads, on_close: close } },
            Some(Editing::Requirement(id, requirement)) => rsx! { RequirementDialog { vehicle, existing: Some((id, requirement)), specs: schedule.specs.clone(), usages: schedule.usages.clone(), reloads, on_close: close } },
            Some(Editing::NewBundle) => rsx! { BundleDialog { vehicle, requirements: schedule.requirements.clone(), existing: None, reloads, on_close: close } },
            Some(Editing::Bundle(id, bundle)) => rsx! { BundleDialog { vehicle, requirements: schedule.requirements.clone(), existing: Some((id, bundle)), reloads, on_close: close } },
            Some(Editing::RemoveRequirement(id, name)) => rsx! { RemoveDialog { target: Removal::Requirement(id), name, reloads, on_close: close } },
            Some(Editing::RemoveBundle(id, name)) => rsx! { RemoveDialog { target: Removal::Bundle(id), name, reloads, on_close: close } },
            Some(Editing::Copy) => rsx! { CopyDialog { vehicle, reloads, on_close: close } },
            Some(Editing::SaveTemplate) => rsx! { super::templates::SaveTemplateDialog { asset: vehicle.id, on_close: close } },
            Some(Editing::PickReference) => rsx! {
                ReferencePicker {
                    known: refs,
                    linked,
                    on_new: move |()| editing.set(Some(Editing::NewReference)),
                    on_pick: move |view: ReferenceView| editing.set(Some(Editing::LinkReference(Box::new(view)))),
                    on_close: close,
                }
            },
            Some(Editing::NewReference) => rsx! {
                ReferenceDialog {
                    vehicle,
                    existing: None,
                    on_saved: move |id| {
                        reloads += 1;
                        editing.set(Some(Editing::ShowReference(id)));
                    },
                    on_close: close,
                }
            },
            Some(Editing::LinkReference(view)) => rsx! { RequirementDialog { vehicle, existing: None, link: Some(*view), specs: schedule.specs.clone(), usages: schedule.usages.clone(), reloads, on_close: close } },
            Some(Editing::ShowReference(id)) => rsx! { ReferenceSheet { id, vehicle, on_close: close } },
        }
    }
}

// --- The requirement dialog --------------------------------------------------------------

/// One rule as typed.
#[derive(Debug, Clone, PartialEq)]
enum TypedRule {
    /// `first`: a different first interval, as typed (#090); `None`: the same every time.
    Meter {
        meter: MeterId,
        every: String,
        first: Option<String>,
    },
    Calendar {
        every: String,
        unit: CalendarUnit,
        end_of_month: bool,
        first: Option<String>,
    },
    FixedDate {
        first: String,
    },
    /// "When Oil life reaches [15] %" (#082).
    Reaches {
        meter: MeterId,
        at: String,
    },
}

impl TypedRule {
    /// A stored rule as typed again.
    fn from_rule(rule: &IntervalRule, meters: &[(MeterId, Meter)]) -> Self {
        match rule {
            IntervalRule::Meter {
                meter,
                every,
                first,
            } => {
                let typed = |value: i64| {
                    meters
                        .iter()
                        .find(|(id, _)| id == meter)
                        .map(|(_, found)| reading_value(value, found.unit, found.precision))
                        .unwrap_or_default()
                };
                Self::Meter {
                    meter: *meter,
                    every: typed(*every),
                    first: first.map(typed),
                }
            }
            IntervalRule::Calendar {
                every,
                unit,
                end_of_month,
                first,
            } => Self::Calendar {
                every: every.to_string(),
                unit: *unit,
                end_of_month: *end_of_month,
                first: first.map(|first| first.to_string()),
            },
            IntervalRule::FixedDate { first } => Self::FixedDate {
                first: first.clone().unwrap_or_default(),
            },
            IntervalRule::Reaches { meter, at } => Self::Reaches {
                meter: *meter,
                at: meters
                    .iter()
                    .find(|(id, _)| id == meter)
                    .map(|(_, found)| reading_value(*at, found.unit, found.precision))
                    .unwrap_or_default(),
            },
        }
    }
}

/// "☐ A different first interval", and once ticked, "First at [ ] mi on the meter (from
/// zero)" (#090; sketch p6m3 part 2). `first` is `None` while unticked.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn FirstInterval(
    first: Option<String>,
    inputmode: &'static str,
    note: String,
    on_change: EventHandler<Option<String>>,
) -> Element {
    let ticked = first.is_some();
    rsx! {
        div { class: "rule-first",
            label { class: "check",
                input {
                    r#type: "checkbox",
                    checked: ticked,
                    onchange: move |event| on_change.call(event.checked().then(String::new)),
                }
                span { {tr(messages::SCHEDULE_FIRST_DIFFERENT)} }
            }
            if let Some(value) = first {
                div { class: "rule-inputs rule-first-inputs",
                    span { {tr(messages::SCHEDULE_FIRST_AT_LABEL)} }
                    input {
                        class: "field-input rule-number",
                        inputmode,
                        value,
                        oninput: move |event| on_change.call(Some(event.value())),
                    }
                    span { class: "muted-note", {note} }
                }
            }
        }
    }
}

/// The rules as typed, checked against the vehicle's meters.
fn rules_from(
    typed: &[TypedRule],
    meters: &[(MeterId, Meter)],
) -> Result<Vec<IntervalRule>, MessageId> {
    let rules = typed
        .iter()
        .map(|rule| match rule {
            TypedRule::Meter {
                meter,
                every,
                first,
            } => {
                let (_, found) = meters
                    .iter()
                    .find(|(id, _)| id == meter)
                    .ok_or(messages::SOMETHING_WENT_WRONG)?;
                let parse = |typed: &str| {
                    parse_reading(typed, found.unit, found.precision)
                        .map_err(domain::quantity::QuantityError::message)
                };
                Ok(IntervalRule::Meter {
                    meter: *meter,
                    every: parse(every)?,
                    first: first.as_deref().map(parse).transpose()?,
                })
            }
            TypedRule::Calendar {
                every,
                unit,
                end_of_month,
                first,
            } => {
                let parse = |typed: &str| {
                    typed
                        .trim()
                        .parse()
                        .map_err(|_| messages::REQUIREMENT_BAD_CALENDAR)
                };
                Ok(IntervalRule::Calendar {
                    every: parse(every)?,
                    unit: *unit,
                    // The month's end is for months and years.
                    end_of_month: *end_of_month && *unit != CalendarUnit::Days,
                    first: first.as_deref().map(parse).transpose()?,
                })
            }
            TypedRule::FixedDate { first } => Ok(IntervalRule::FixedDate {
                first: Some(first.trim().to_owned()).filter(|date| !date.is_empty()),
            }),
            TypedRule::Reaches { meter, at } => {
                let (_, found) = meters
                    .iter()
                    .find(|(id, _)| id == meter)
                    .ok_or(messages::SOMETHING_WENT_WRONG)?;
                let at = parse_reading(at, found.unit, found.precision)
                    .map_err(domain::quantity::QuantityError::message)?;
                Ok(IntervalRule::Reaches { meter: *meter, at })
            }
        })
        .collect::<Result<Vec<_>, MessageId>>()?;
    check_rules(&rules, meters).map_err(domain::requirement::RequirementProblem::message)?;
    Ok(rules)
}

/// What the requirement dialog's fields hold.
#[derive(Debug, Clone, PartialEq)]
struct TypedRequirement {
    name: String,
    notes: String,
    enabled: bool,
    rules: Vec<TypedRule>,
}

/// `requirement` with what's typed for "last done before these records" and its warnings
/// (#082); a one-time one keeps neither, having no intervals.
fn with_due_settings(
    requirement: Requirement,
    settings: &TypedDueSettings,
    meters: &[(MeterId, Meter)],
) -> Result<Requirement, MessageId> {
    if requirement.mode == ComplianceMode::OneTime {
        return Ok(requirement);
    }
    let (before_records, warnings) = settings.parse(meters)?;
    Ok(Requirement {
        before_records,
        warnings,
        ..requirement
    })
}

/// The requirement to save, or the problem with what's typed: a one-time one keeps no
/// intervals (#068), and `reference` is the recall or bulletin it's for.
fn requirement_from(
    typed: &TypedRequirement,
    compliance: &TypedCompliance,
    reference: Option<ReferenceDocumentId>,
    asset: AssetId,
    meters: &[(MeterId, Meter)],
) -> Result<Requirement, MessageId> {
    let one_time = compliance.mode == ComplianceMode::OneTime;
    Ok(Requirement {
        asset,
        name: Label::parse(&typed.name).map_err(domain::label::LabelError::message)?,
        notes: Notes::parse(&typed.notes).map_err(domain::notes::NotesError::message)?,
        enabled: typed.enabled,
        rules: if one_time {
            Vec::new()
        } else {
            rules_from(&typed.rules, meters)?
        },
        reference,
        mode: compliance.mode,
        applicability: compliance.applicability()?,
        before_records: None,
        warnings: None,
        specs: vec![],
        usages: None,
    })
}

/// "Engine oil · 5.5 qt", "Oil filter · FL-500S": a spec in the checklist.
fn spec_choice(spec: &domain::spec::Spec) -> String {
    let what = spec
        .amount
        .map(domain::spec::SpecAmount::show)
        .or_else(|| spec.part_number.clone());
    what.map_or_else(
        || spec.name.as_str().to_owned(),
        |what| format!("{} · {what}", spec.name.as_str()),
    )
}

/// Add or change a requirement: its name, notes, whether it's in use, and its rules.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn RequirementDialog(
    vehicle: AssetView,
    existing: Option<(RequirementId, Requirement)>,
    /// A new requirement for this recall or bulletin (from **+ Recall or bulletin**).
    #[props(default)]
    link: Option<ReferenceView>,
    /// The vehicle's specs, to tick the ones its job uses (#084).
    #[props(default)]
    specs: Vec<(domain::spec::SpecId, domain::spec::Spec)>,
    /// The vehicle's usages, to tick the ones it's needed for (#086).
    #[props(default)]
    usages: Vec<(domain::usage::UsageId, domain::usage::Usage)>,
    reloads: Signal<u32>,
    on_close: EventHandler<()>,
) -> Element {
    let start_usages = existing
        .as_ref()
        .and_then(|(_, requirement)| requirement.usages.clone());
    let needed_for = use_signal(move || start_usages);
    let start_specs = existing
        .as_ref()
        .map(|(_, requirement)| requirement.specs.clone())
        .unwrap_or_default();
    let mut ticked = use_signal(move || start_specs);
    let meters = vehicle.meters.clone();
    let start = existing.clone();
    let start_link = link.clone();
    let mut typed = use_signal(|| match &start {
        Some((_, requirement)) => TypedRequirement {
            name: requirement.name.as_str().to_owned(),
            notes: requirement.notes.as_str().to_owned(),
            enabled: requirement.enabled,
            rules: requirement
                .rules
                .iter()
                .map(|rule| TypedRule::from_rule(rule, &meters))
                .collect(),
        },
        None => TypedRequirement {
            name: start_link
                .as_ref()
                .map(|view| short_name(&view.document.title))
                .unwrap_or_default(),
            notes: String::new(),
            enabled: true,
            rules: Vec::new(),
        },
    });
    let start = existing.clone();
    let linking = link.is_some();
    let compliance = use_signal(|| match &start {
        Some((_, requirement)) => {
            TypedCompliance::from_stored(requirement.mode, &requirement.applicability)
        }
        // A recall is most often done once.
        None if linking => TypedCompliance {
            mode: ComplianceMode::OneTime,
            ..TypedCompliance::default()
        },
        None => TypedCompliance::default(),
    });
    let reference = existing
        .as_ref()
        .and_then(|(_, requirement)| requirement.reference)
        .or_else(|| link.as_ref().map(|view| view.id));
    let mut problem = use_signal(|| None::<MessageId>);
    let mut busy = use_signal(|| false);
    let rules = typed().rules;
    let used_meter = |meter: MeterId| {
        rules
            .iter()
            .any(|rule| matches!(rule, TypedRule::Meter { meter: used, .. } if *used == meter))
    };
    let free_meter = vehicle
        .meters
        .iter()
        .map(|(id, _)| *id)
        .find(|id| !used_meter(*id));
    let has_calendar = rules
        .iter()
        .any(|rule| matches!(rule, TypedRule::Calendar { .. }));
    let has_fixed = rules
        .iter()
        .any(|rule| matches!(rule, TypedRule::FixedDate { .. }));
    // A "reaches" rule suits a resettable meter (Oil life) best; any meter without one will do.
    let reaches_meter = vehicle
        .meters
        .iter()
        .filter(|(id, _)| {
            !rules
                .iter()
                .any(|rule| matches!(rule, TypedRule::Reaches { meter: used, .. } if used == id))
        })
        .max_by_key(|(_, meter)| meter.resettable())
        .map(|(id, _)| *id);
    // "Last done before these records" and the warnings (4A, #082), for the meters the rules
    // count on.
    let due_settings = use_signal(|| {
        TypedDueSettings::of(
            existing.as_ref().map(|(_, requirement)| requirement),
            &vehicle.meters,
        )
    });
    let ruled: Vec<(MeterId, Meter)> = vehicle
        .meters
        .iter()
        .filter(|(id, _)| {
            rules.iter().any(|rule| match rule {
                TypedRule::Meter { meter, .. } | TypedRule::Reaches { meter, .. } => meter == id,
                TypedRule::Calendar { .. } | TypedRule::FixedDate { .. } => false,
            })
        })
        .cloned()
        .collect();
    let household = use_units()().due_warnings;
    let save_meters = vehicle.meters.clone();
    let asset = vehicle.id;
    let editing_id = existing.as_ref().map(|(id, _)| *id);
    let save = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        let requirement = requirement_from(&typed(), &compliance(), reference, asset, &save_meters)
            .and_then(|requirement| with_due_settings(requirement, &due_settings(), &save_meters));
        let requirement = match requirement {
            Ok(requirement) => domain::requirement::Requirement {
                specs: ticked(),
                usages: needed_for(),
                ..requirement
            },
            Err(message) => {
                problem.set(Some(message));
                return;
            }
        };
        busy.set(true);
        spawn(async move {
            let result = match editing_id {
                Some(id) => api::edit_requirement(id, requirement).await,
                None => api::add_requirement(requirement).await,
            };
            busy.set(false);
            match result {
                Ok(ScheduleOutcome::SavedRequirement { id }) => {
                    tracing::debug!(target: log_area::UI, requirement = %id, "requirement saved");
                    reloads += 1;
                    on_close.call(());
                }
                Ok(other) => problem.set(Some(refusal(&other))),
                Err(error) => problem.set(Some(problem_from_error(&error).message())),
            }
        });
    };
    let title = existing.as_ref().map_or_else(
        || tr(messages::SCHEDULE_ADD_REQUIREMENT_TITLE),
        |(_, requirement)| requirement.name.as_str().to_owned(),
    );
    rsx! {
        div { class: "dialog-scrim", onclick: move |_| on_close.call(()),
            form {
                class: "dialog wide-dialog requirement-dialog",
                role: "dialog",
                "aria-modal": "true",
                onclick: move |event| event.stop_propagation(),
                onsubmit: save,
                h2 { class: "dialog-title", {title} }
                if let Some(reference) = reference {
                    ReferenceLine { reference, vehicle: vehicle.clone() }
                }
                label { class: "field",
                    span { class: "field-label", {tr(messages::SCHEDULE_NAME)} }
                    input { class: "field-input", value: typed().name, maxlength: "40", oninput: move |event| typed.write().name = event.value() }
                }
                label { class: "field",
                    span { class: "field-label", {tr(messages::SQUAWK_NOTES_LABEL)} }
                    input { class: "field-input", value: typed().notes, oninput: move |event| typed.write().notes = event.value() }
                }
                label { class: "switch",
                    input { r#type: "checkbox", checked: typed().enabled, onchange: move |event| typed.write().enabled = event.checked() }
                    span { {tr(messages::SCHEDULE_IN_USE)} }
                }
                // The specs its job uses (2A, #084): ticked ones pre-fill a task's parts.
                if !specs.is_empty() {
                    fieldset { class: "spec-checklist",
                        legend { class: "field-label", {tr(messages::SPEC_CHECKLIST)} }
                        for (id, spec) in specs.iter().cloned() {
                            label { key: "{id}", class: "switch",
                                input {
                                    r#type: "checkbox",
                                    checked: ticked().contains(&id),
                                    onchange: move |event| {
                                        let mut list = ticked.write();
                                        list.retain(|have| *have != id);
                                        if event.checked() {
                                            list.push(id);
                                        }
                                    },
                                }
                                span { {spec_choice(&spec)} }
                            }
                        }
                        p { class: "muted-note", {tr(messages::SPEC_CHECKLIST_NOTE)} }
                    }
                }
                // The usages it's needed for (4A, #086).
                if !usages.is_empty() {
                    super::readiness_view::NeededFor { usages, chosen: needed_for }
                }
                ComplianceChoices { compliance }
                if compliance().mode == ComplianceMode::Recurring {
                div { class: "with-info",
                    h3 { class: "section-heading", {tr(messages::SCHEDULE_DUE_WHEN).to_uppercase()} }
                    super::InfoButton { info: Info::ScheduleRules }
                }
                for (index, rule) in rules.iter().cloned().enumerate() {
                    div { key: "{index}", class: "rule-row",
                        RuleInputs { rule, meters: vehicle.meters.clone(), typed, index }
                        button {
                            class: "link-button rule-remove",
                            r#type: "button",
                            "aria-label": tr(messages::ACTION_REMOVE),
                            onclick: move |_| { typed.write().rules.remove(index); },
                            "✕"
                        }
                    }
                }
                div { class: "check-row",
                    if let Some(meter) = free_meter {
                        button { class: "secondary-button", r#type: "button",
                            onclick: move |_| typed.write().rules.push(TypedRule::Meter { meter, every: String::new(), first: None }),
                            {tr(messages::SCHEDULE_ADD_METER_RULE)}
                        }
                    }
                    if !has_calendar {
                        button { class: "secondary-button", r#type: "button",
                            onclick: move |_| typed.write().rules.push(TypedRule::Calendar { every: "12".into(), unit: CalendarUnit::Months, end_of_month: false, first: None }),
                            {tr(messages::SCHEDULE_ADD_CALENDAR_RULE)}
                        }
                    }
                    if !has_fixed {
                        button { class: "secondary-button", r#type: "button",
                            onclick: move |_| typed.write().rules.push(TypedRule::FixedDate { first: String::new() }),
                            {tr(messages::SCHEDULE_ADD_FIXED_RULE)}
                        }
                    }
                    if let Some(meter) = reaches_meter {
                        button { class: "secondary-button", r#type: "button",
                            onclick: move |_| typed.write().rules.push(TypedRule::Reaches { meter, at: String::new() }),
                            {tr(messages::SCHEDULE_ADD_REACHES_RULE)}
                        }
                    }
                }
                p { class: "muted-note", {tr(messages::SCHEDULE_RULES_HINT)} }
                DueSettings { settings: due_settings, meters: ruled, household }
                }
                if let Some(message) = problem() {
                    p { class: "form-error", role: "alert", {tr(message)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::ACTION_CANCEL)} }
                    button { class: "primary-button", r#type: "submit", disabled: busy(), {tr(messages::ACTION_SAVE)} }
                }
            }
        }
    }
}

/// One rule's inputs.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn RuleInputs(
    rule: TypedRule,
    meters: Vec<(MeterId, Meter)>,
    typed: Signal<TypedRequirement>,
    index: usize,
) -> Element {
    let mut typed = typed;
    let mut set = move |next: TypedRule| {
        if let Some(slot) = typed.write().rules.get_mut(index) {
            *slot = next;
        }
    };
    match rule {
        TypedRule::Meter {
            meter,
            every,
            first,
        } => {
            let unit = meters
                .iter()
                .find(|(id, _)| *id == meter)
                .map(|(_, found)| unit_abbr(found.unit))
                .unwrap_or_default();
            let (every_meter, every_first) = (every.clone(), every.clone());
            let (first_meter, first_every) = (first.clone(), first.clone());
            let first_note = tr_with(
                messages::SCHEDULE_FIRST_FROM_ZERO,
                &[("unit", MessageArg::from(unit.clone()))],
            );
            rsx! {
                div { class: "rule-inputs",
                    select {
                        class: "field-input",
                        onchange: move |event| {
                            if let Ok(chosen) = event.value().parse() {
                                set(TypedRule::Meter { meter: chosen, every: every_meter.clone(), first: first_meter.clone() });
                            }
                        },
                        for (id, found) in meters {
                            option { key: "{id}", value: "{id}", selected: id == meter, {found.name.as_str().to_owned()} }
                        }
                    }
                    span { {tr(messages::SCHEDULE_EVERY_LABEL)} }
                    input {
                        class: "field-input rule-number",
                        inputmode: "decimal",
                        value: every,
                        oninput: move |event| set(TypedRule::Meter { meter, every: event.value(), first: first_every.clone() }),
                    }
                    span { {unit} }
                }
                FirstInterval {
                    first,
                    inputmode: "decimal",
                    note: first_note,
                    on_change: move |first: Option<String>| set(TypedRule::Meter { meter, every: every_first.clone(), first }),
                }
            }
        }
        TypedRule::Calendar {
            every,
            unit,
            end_of_month,
            first,
        } => {
            let (every_unit, every_month, every_first) =
                (every.clone(), every.clone(), every.clone());
            let (first_unit, first_month, first_every) =
                (first.clone(), first.clone(), first.clone());
            let first_note = tr_with(
                messages::SCHEDULE_FIRST_FROM_START,
                &[("unit", MessageArg::from(tr(calendar_unit_label(unit))))],
            );
            rsx! {
                div { class: "rule-inputs",
                    span { class: "rule-kind", {tr(messages::SCHEDULE_CALENDAR)} }
                    span { {tr(messages::SCHEDULE_EVERY_LABEL)} }
                    input {
                        class: "field-input rule-number",
                        inputmode: "numeric",
                        value: every,
                        oninput: move |event| set(TypedRule::Calendar { every: event.value(), unit, end_of_month, first: first_every.clone() }),
                    }
                    select {
                        class: "field-input",
                        "aria-label": tr(messages::SCHEDULE_CALENDAR_UNIT),
                        onchange: move |event| {
                            let picked = CalendarUnit::ALL.into_iter().find(|each| format!("{each:?}") == event.value()).unwrap_or(unit);
                            set(TypedRule::Calendar { every: every_unit.clone(), unit: picked, end_of_month, first: first_unit.clone() });
                        },
                        for each in CalendarUnit::ALL {
                            option { key: "{each:?}", value: "{each:?}", selected: each == unit, {tr(calendar_unit_label(each))} }
                        }
                    }
                    if unit != CalendarUnit::Days {
                        label { class: "check",
                            input {
                                r#type: "checkbox",
                                checked: end_of_month,
                                onchange: move |event| set(TypedRule::Calendar { every: every_month.clone(), unit, end_of_month: event.checked(), first: first_month.clone() }),
                            }
                            span { {tr(messages::SCHEDULE_END_OF_MONTH)} }
                        }
                    }
                }
                FirstInterval {
                    first,
                    inputmode: "numeric",
                    note: first_note,
                    on_change: move |first: Option<String>| set(TypedRule::Calendar { every: every_first.clone(), unit, end_of_month, first }),
                }
            }
        }
        TypedRule::Reaches { meter, at } => {
            let unit = meters
                .iter()
                .find(|(id, _)| *id == meter)
                .map(|(_, found)| unit_abbr(found.unit))
                .unwrap_or_default();
            let at_now = at.clone();
            rsx! {
                div { class: "rule-inputs",
                    span { class: "rule-kind", {tr(messages::SCHEDULE_WHEN_LABEL)} }
                    select {
                        class: "field-input",
                        onchange: move |event| {
                            if let Ok(chosen) = event.value().parse() {
                                set(TypedRule::Reaches { meter: chosen, at: at_now.clone() });
                            }
                        },
                        for (id, found) in meters {
                            option { key: "{id}", value: "{id}", selected: id == meter, {found.name.as_str().to_owned()} }
                        }
                    }
                    span { {tr(messages::SCHEDULE_REACHES_LABEL)} }
                    input {
                        class: "field-input rule-number",
                        inputmode: "decimal",
                        value: at,
                        oninput: move |event| set(TypedRule::Reaches { meter, at: event.value() }),
                    }
                    span { {unit} }
                }
            }
        }
        TypedRule::FixedDate { first } => rsx! {
            div { class: "rule-inputs",
                span { class: "rule-kind", {tr(messages::SCHEDULE_FIXED_LABEL)} }
                span { {tr(messages::SCHEDULE_FIRST_DUE)} }
                input {
                    class: "field-input",
                    r#type: "date",
                    value: first,
                    oninput: move |event| set(TypedRule::FixedDate { first: event.value() }),
                }
            }
        },
    }
}

// --- The bundle dialog -------------------------------------------------------------------

/// Add or change a bundle: its name, and which requirements it covers (in the schedule's
/// order).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn BundleDialog(
    vehicle: AssetView,
    requirements: Vec<RequirementView>,
    existing: Option<(BundleId, Bundle)>,
    reloads: Signal<u32>,
    on_close: EventHandler<()>,
) -> Element {
    let start = existing.clone();
    let mut name = use_signal(|| {
        start
            .as_ref()
            .map(|(_, bundle)| bundle.name.as_str().to_owned())
            .unwrap_or_default()
    });
    let mut chosen = use_signal(|| {
        start
            .as_ref()
            .map(|(_, bundle)| bundle.requirements.clone())
            .unwrap_or_default()
    });
    let mut problem = use_signal(|| None::<MessageId>);
    let order: Vec<RequirementId> = requirements.iter().map(|view| view.id).collect();
    let editing_id = existing.as_ref().map(|(id, _)| *id);
    let asset = vehicle.id;
    let save = move |event: FormEvent| {
        event.prevent_default();
        let label = match Label::parse(&name()) {
            Ok(label) => label,
            Err(error) => {
                problem.set(Some(error.message()));
                return;
            }
        };
        // In the schedule's order, whatever order they were ticked in.
        let picked: Vec<RequirementId> = order
            .iter()
            .copied()
            .filter(|id| chosen().contains(id))
            .collect();
        if let Err(refused) = check_bundle(&picked, &order) {
            problem.set(Some(refused.message()));
            return;
        }
        let bundle = Bundle {
            asset,
            name: label,
            requirements: picked,
        };
        spawn(async move {
            let result = match editing_id {
                Some(id) => api::edit_bundle(id, bundle).await,
                None => api::add_bundle(bundle).await,
            };
            match result {
                Ok(ScheduleOutcome::SavedBundle { id }) => {
                    tracing::debug!(target: log_area::UI, bundle = %id, "bundle saved");
                    reloads += 1;
                    on_close.call(());
                }
                Ok(other) => problem.set(Some(refusal(&other))),
                Err(error) => problem.set(Some(problem_from_error(&error).message())),
            }
        });
    };
    rsx! {
        div { class: "dialog-scrim", onclick: move |_| on_close.call(()),
            form {
                class: "dialog",
                role: "dialog",
                "aria-modal": "true",
                onclick: move |event| event.stop_propagation(),
                onsubmit: save,
                h2 { class: "dialog-title", {tr(if existing.is_some() { messages::SCHEDULE_EDIT_BUNDLE_TITLE } else { messages::SCHEDULE_ADD_BUNDLE_TITLE })} }
                label { class: "field",
                    span { class: "field-label", {tr(messages::SCHEDULE_NAME)} }
                    input { class: "field-input", value: name(), maxlength: "40", oninput: move |event| name.set(event.value()) }
                }
                span { class: "field-label", {tr(messages::SCHEDULE_BUNDLE_COVERS)} }
                for view in requirements {
                    label { key: "{view.id}", class: "check",
                        input {
                            r#type: "checkbox",
                            checked: chosen().contains(&view.id),
                            onchange: move |event| {
                                let mut list = chosen.write();
                                list.retain(|id| *id != view.id);
                                if event.checked() {
                                    list.push(view.id);
                                }
                            },
                        }
                        span { {view.requirement.name.as_str().to_owned()} }
                    }
                }
                if let Some(message) = problem() {
                    p { class: "form-error", role: "alert", {tr(message)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::ACTION_CANCEL)} }
                    button { class: "primary-button", r#type: "submit", {tr(messages::ACTION_SAVE)} }
                }
            }
        }
    }
}

// --- Removing ----------------------------------------------------------------------------

/// What's being removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Removal {
    Requirement(RequirementId),
    Bundle(BundleId),
}

/// "Remove Engine oil & filter?"; a requirement a task has done is refused (turn it off).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn RemoveDialog(
    target: Removal,
    name: String,
    reloads: Signal<u32>,
    on_close: EventHandler<()>,
) -> Element {
    let mut problem = use_signal(|| None::<MessageId>);
    let mut reloads = reloads;
    let remove = move |_| {
        spawn(async move {
            let result = match target {
                Removal::Requirement(id) => api::delete_requirement(id).await,
                Removal::Bundle(id) => api::delete_bundle(id).await,
            };
            match result {
                Ok(ScheduleOutcome::Done) => {
                    tracing::debug!(target: log_area::UI, ?target, "removed from the schedule");
                    reloads += 1;
                    on_close.call(());
                }
                Ok(other) => problem.set(Some(refusal(&other))),
                Err(error) => problem.set(Some(problem_from_error(&error).message())),
            }
        });
    };
    rsx! {
        div { class: "dialog-scrim", onclick: move |_| on_close.call(()),
            div { class: "dialog", role: "dialog", "aria-modal": "true", onclick: move |event| event.stop_propagation(),
                h2 { class: "dialog-title", {tr_with(messages::SCHEDULE_REMOVE_TITLE, &[("name", MessageArg::from(name.as_str()))])} }
                if let Some(message) = problem() {
                    p { class: "form-error", role: "alert", {tr(message)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::ACTION_CANCEL)} }
                    button { class: "danger-button", r#type: "button", onclick: remove, {tr(messages::ACTION_REMOVE)} }
                }
            }
        }
    }
}

// --- Copying a schedule ------------------------------------------------------------------

/// What copying from a vehicle would bring.
#[derive(Debug, Clone, PartialEq)]
struct Preview {
    requirements: usize,
    bundles: usize,
    /// "Engine oil & filter: Engine hours": meter rules with no matching meter here.
    left_out: Vec<String>,
}

/// What copying `from`'s schedule onto `to` would bring.
async fn preview(from: AssetId, to: &AssetView) -> Result<Preview, MessageId> {
    let failed = |error: &ServerFnError| problem_from_error(error).message();
    let ScheduleOutcome::Schedule {
        requirements,
        bundles,
        ..
    } = data::vehicle_schedule(from).await.map_err(|e| failed(&e))?
    else {
        return Err(messages::SOMETHING_WENT_WRONG);
    };
    let AssetsOutcome::Asset { view: source } =
        data::vehicle_page(from).await.map_err(|e| failed(&e))?
    else {
        return Err(messages::SOMETHING_WENT_WRONG);
    };
    let listed: Vec<(RequirementId, Requirement)> = requirements
        .into_iter()
        .map(|view| (view.id, view.requirement))
        .collect();
    let bundles: Vec<Bundle> = bundles.into_iter().map(|(_, bundle)| bundle).collect();
    let copied = copy_schedule(&listed, &bundles, &[], &source.meters, &to.meters, to.id);
    Ok(Preview {
        requirements: copied.requirements.len(),
        bundles: copied.bundles.len(),
        left_out: copied
            .left_out
            .iter()
            .map(|(requirement, meter)| format!("{}: {}", requirement.as_str(), meter.as_str()))
            .collect(),
    })
}

/// "Copy a schedule to Van": choose the vehicle to copy from, see what comes and what's left
/// out, then copy (#031: copies, never links).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn CopyDialog(vehicle: AssetView, reloads: Signal<u32>, on_close: EventHandler<()>) -> Element {
    let vehicles = use_vehicles();
    let others: Vec<(AssetId, String)> = (vehicles.garage)()
        .map(|garage| garage.assets)
        .unwrap_or_default()
        .into_iter()
        .filter(|summary| summary.id != vehicle.id)
        .map(|summary| (summary.id, summary.asset.name.as_str().to_owned()))
        .collect();
    let first = others.first().map(|(id, _)| *id);
    let mut from = use_signal(|| first);
    let mut shown = use_signal(|| None::<Result<Preview, MessageId>>);
    let mut problem = use_signal(|| None::<MessageId>);
    let mut reloads = reloads;
    let to = vehicle.clone();
    use_effect(move || {
        let Some(source) = from() else {
            return;
        };
        let to = to.clone();
        spawn(async move {
            shown.set(Some(preview(source, &to).await));
        });
    });
    let target = vehicle.id;
    let copy = move |_| {
        let Some(source) = from() else {
            return;
        };
        spawn(async move {
            match api::copy_schedule(source, target).await {
                Ok(ScheduleOutcome::Copied {
                    requirements,
                    bundles,
                    ..
                }) => {
                    tracing::debug!(target: log_area::UI, %source, %target, requirements, bundles, "schedule copied");
                    reloads += 1;
                    on_close.call(());
                }
                Ok(other) => problem.set(Some(refusal(&other))),
                Err(error) => problem.set(Some(problem_from_error(&error).message())),
            }
        });
    };
    let can_copy = matches!(shown(), Some(Ok(ref preview)) if preview.requirements > 0);
    rsx! {
        div { class: "dialog-scrim", onclick: move |_| on_close.call(()),
            div { class: "dialog copy-dialog", role: "dialog", "aria-modal": "true", onclick: move |event| event.stop_propagation(),
                h2 { class: "dialog-title", {tr_with(messages::SCHEDULE_COPY_TITLE, &[("vehicle", MessageArg::from(vehicle.asset.name.as_str()))])} }
                if others.is_empty() {
                    p { class: "muted-note", {tr(messages::SCHEDULE_COPY_NO_VEHICLES)} }
                } else {
                    label { class: "field",
                        span { class: "field-label", {tr(messages::SCHEDULE_COPY_FROM_LABEL)} }
                        select {
                            class: "field-input",
                            onchange: move |event| from.set(event.value().parse().ok()),
                            for (id, name) in others {
                                option { key: "{id}", value: "{id}", selected: Some(id) == from(), {name} }
                            }
                        }
                    }
                    match shown() {
                        None => rsx! { p { class: "muted-note", {tr(messages::LOADING)} } },
                        Some(Err(message)) => rsx! { p { class: "form-error", {tr(message)} } },
                        Some(Ok(preview)) => rsx! {
                            p {
                                {tr_with(messages::SCHEDULE_COPY_SUMMARY, &[
                                    ("requirements", MessageArg::from(i64::try_from(preview.requirements).unwrap_or(i64::MAX))),
                                    ("bundles", MessageArg::from(i64::try_from(preview.bundles).unwrap_or(i64::MAX))),
                                ])}
                            }
                            if !preview.left_out.is_empty() {
                                div { class: "copy-left-out",
                                    strong { {tr_with(messages::SCHEDULE_COPY_LEFT_OUT, &[("vehicle", MessageArg::from(vehicle.asset.name.as_str()))])} }
                                    for line in preview.left_out {
                                        span { key: "{line}", {line} }
                                    }
                                }
                            }
                        },
                    }
                }
                if let Some(message) = problem() {
                    p { class: "form-error", role: "alert", {tr(message)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::ACTION_CANCEL)} }
                    button { class: "primary-button", r#type: "button", disabled: !can_copy, onclick: copy, {tr(messages::SCHEDULE_COPY)} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use domain::meter::{EventKind, MeterDimension};
    use domain::test_support::test_id;
    use domain::time::UnixMillis;

    use super::*;

    const MILE: i64 = 1_609_344;

    fn meters() -> Vec<(MeterId, Meter)> {
        [
            (
                20,
                "Odometer",
                MeterDimension::Distance,
                MeterUnit::Miles,
                0,
            ),
            (
                21,
                "Engine hours",
                MeterDimension::Duration,
                MeterUnit::Hours,
                1,
            ),
        ]
        .into_iter()
        .map(|(n, name, dimension, unit, precision)| {
            (
                test_id(n),
                Meter {
                    key: domain::custom_field::FieldKey::from_label(
                        &Label::parse(name).unwrap(),
                        &[],
                    ),
                    formula: None,
                    asset: test_id(10),
                    name: Label::parse(name).unwrap(),
                    dimension,
                    unit,
                    precision,
                    description: None,
                    required_for: vec![EventKind::Maintenance],
                    direction: domain::meter::MeterDirection::Up,
                    reset_to: None,
                },
            )
        })
        .collect()
    }

    #[test]
    fn rules_read_as_one_line_whichever_comes_first() {
        let units = Preferences::default();
        let oil = [
            IntervalRule::Meter {
                meter: test_id(20),
                every: 5_000 * MILE / 1000,
                first: None,
            },
            IntervalRule::Calendar {
                every: 6,
                unit: CalendarUnit::Months,
                end_of_month: false,
                first: None,
            },
        ];
        assert_eq!(
            rules_text(&oil, &meters(), None, false, &units),
            "Every 5,000 mi or 6 months"
        );
        let calendar = |every, unit, end_of_month| {
            rules_text(
                &[IntervalRule::Calendar {
                    every,
                    unit,
                    end_of_month,
                    first: None,
                }],
                &meters(),
                None,
                false,
                &units,
            )
        };
        assert_eq!(calendar(90, CalendarUnit::Days, false), "Every 90 days");
        assert_eq!(calendar(1, CalendarUnit::Years, false), "Every year");
        assert_eq!(
            calendar(2, CalendarUnit::Years, true),
            "Every 2 years, by the month's end"
        );
        assert_eq!(
            rules_text(&[], &meters(), None, false, &units),
            "When needed"
        );
        let inspection = [IntervalRule::FixedDate {
            first: Some("2026-11-30".into()),
        }];
        assert_eq!(
            rules_text(&inspection, &meters(), None, false, &units),
            "On a fixed date · next 30 Nov 2026"
        );
        assert_eq!(
            rules_text(&inspection, &meters(), Some("2027-11-30"), false, &units),
            "On a fixed date · next 30 Nov 2027",
            "the last job's next due date wins"
        );
        let yearly = [IntervalRule::Calendar {
            every: 1,
            unit: CalendarUnit::Months,
            end_of_month: true,
            first: None,
        }];
        assert_eq!(
            rules_text(&yearly, &meters(), None, false, &units),
            "Every month, by the month's end"
        );
    }

    #[test]
    fn a_chained_rule_reads_first_then_every_until_started() {
        let units = Preferences::default();
        let belt = [
            IntervalRule::Meter {
                meter: test_id(20),
                every: 50_000 * MILE / 1000,
                first: Some(100_000 * MILE / 1000),
            },
            IntervalRule::Calendar {
                every: 2,
                unit: CalendarUnit::Years,
                end_of_month: false,
                first: Some(3),
            },
        ];
        assert_eq!(
            rules_text(&belt, &meters(), None, false, &units),
            "First at 100,000 mi, then every 50,000 mi, or first at 3 years, then every 2 years"
        );
        // Once done (or last done before these records), only the repeating part.
        assert_eq!(
            rules_text(&belt, &meters(), None, true, &units),
            "Every 50,000 mi or 2 years"
        );
        // Beside an ordinary rule, the ordinary one first.
        let mixed = [
            IntervalRule::Calendar {
                every: 6,
                unit: CalendarUnit::Months,
                end_of_month: false,
                first: None,
            },
            belt[0].clone(),
        ];
        assert_eq!(
            rules_text(&mixed, &meters(), None, false, &units),
            "Every 6 months, or first at 100,000 mi, then every 50,000 mi"
        );
    }

    #[test]
    fn last_done_shows_the_reading_its_meter_rule_uses() {
        let requirement = Requirement {
            asset: test_id(10),
            name: Label::parse("Engine oil & filter").unwrap(),
            notes: Notes::default(),
            enabled: true,
            rules: vec![IntervalRule::Meter {
                meter: test_id(21),
                every: 360_000,
                first: None,
            }],
            reference: None,
            mode: ComplianceMode::Recurring,
            applicability: Applicability::Applies,
            before_records: None,
            warnings: None,
            specs: vec![],
            usages: None,
        };
        let done = DoneTask {
            requirement: test_id(40),
            at: UnixMillis::from_millis(1_793_620_800_000),
            event: test_id(100),
            readings: vec![
                domain::event::Reading {
                    meter: test_id(20),
                    value: 52_644 * MILE / 1000,
                    reset: false,
                },
                domain::event::Reading {
                    meter: test_id(21),
                    value: 4_446_000,
                    reset: false,
                },
            ],
            next_due: None,
        };
        assert_eq!(
            last_done_text(
                &done,
                &requirement,
                &meters(),
                &TimeZone::utc(),
                &Preferences::default()
            ),
            "2 Nov 2026 · 1,235.0 h"
        );
    }

    #[test]
    fn typed_rules_become_checked_rules() {
        let typed = [
            TypedRule::Meter {
                meter: test_id(20),
                every: "5000".into(),
                first: None,
            },
            TypedRule::Calendar {
                every: " 6 ".into(),
                unit: CalendarUnit::Months,
                end_of_month: true,
                first: None,
            },
            TypedRule::FixedDate {
                first: String::new(),
            },
        ];
        assert_eq!(
            rules_from(&typed, &meters()),
            Ok(vec![
                IntervalRule::Meter {
                    meter: test_id(20),
                    every: parse_reading("5000", MeterUnit::Miles, 0).unwrap(),
                    first: None,
                },
                IntervalRule::Calendar {
                    every: 6,
                    unit: CalendarUnit::Months,
                    end_of_month: true,
                    first: None,
                },
                IntervalRule::FixedDate { first: None },
            ])
        );
        let zero = [TypedRule::Meter {
            meter: test_id(20),
            every: "0".into(),
            first: None,
        }];
        assert_eq!(
            rules_from(&zero, &meters()),
            Err(messages::REQUIREMENT_BAD_INTERVAL)
        );
        let months = [TypedRule::Calendar {
            every: "lots".into(),
            unit: CalendarUnit::Months,
            end_of_month: false,
            first: None,
        }];
        assert_eq!(
            rules_from(&months, &meters()),
            Err(messages::REQUIREMENT_BAD_CALENDAR)
        );
        let days = [TypedRule::Calendar {
            every: "90".into(),
            unit: CalendarUnit::Days,
            end_of_month: true,
            first: None,
        }];
        assert_eq!(
            rules_from(&days, &meters()),
            Ok(vec![IntervalRule::Calendar {
                every: 90,
                unit: CalendarUnit::Days,
                end_of_month: false,
                first: None,
            }]),
            "the month's end is dropped for days"
        );
    }

    #[test]
    fn a_stored_rule_types_back_with_its_first_interval() {
        // A stored rule types back into the same text.
        let rule = IntervalRule::Meter {
            meter: test_id(21),
            every: 360_000,
            first: None,
        };
        assert_eq!(
            TypedRule::from_rule(&rule, &meters()),
            TypedRule::Meter {
                meter: test_id(21),
                every: "100.0".into(),
                first: None,
            }
        );
        // A chained one too, and back again (#090).
        let belt = IntervalRule::Meter {
            meter: test_id(20),
            every: parse_reading("50000", MeterUnit::Miles, 0).unwrap(),
            first: Some(parse_reading("100000", MeterUnit::Miles, 0).unwrap()),
        };
        let typed = TypedRule::from_rule(&belt, &meters());
        assert_eq!(
            typed,
            TypedRule::Meter {
                meter: test_id(20),
                every: "50000".into(),
                first: Some("100000".into()),
            }
        );
        assert_eq!(rules_from(&[typed], &meters()), Ok(vec![belt]));
        // Ticked but left empty, or zero: refused.
        for first in ["", "0"] {
            let typed = TypedRule::Calendar {
                every: "2".into(),
                unit: CalendarUnit::Years,
                end_of_month: false,
                first: Some(first.into()),
            };
            assert_eq!(
                rules_from(&[typed], &meters()),
                Err(messages::REQUIREMENT_BAD_CALENDAR),
                "{first:?}"
            );
        }
    }

    #[test]
    fn a_reaches_rule_types_back_and_saves_again() {
        // "When engine hours reach 250.0": typed back the same, and saved again.
        let reaches = IntervalRule::Reaches {
            meter: test_id(21),
            at: 900_000,
        };
        let typed = TypedRule::from_rule(&reaches, &meters());
        assert_eq!(
            typed,
            TypedRule::Reaches {
                meter: test_id(21),
                at: "250.0".into()
            }
        );
        assert_eq!(rules_from(&[typed], &meters()), Ok(vec![reaches]));
    }

    #[test]
    fn each_view_has_an_address() {
        for view in [
            MaintenanceView::Schedule,
            MaintenanceView::Jobs,
            MaintenanceView::SetUp,
        ] {
            assert_eq!(MaintenanceView::from_slug(view.slug()), Some(view));
        }
        assert_eq!(MaintenanceView::from_slug("fuel"), None);
    }
}
