//! **Manage → Backup and import** (phaseplan-6.md 6d and 6e, #093; sketch parts 1A and 3): the
//! household's Admin, in Admin mode. **Back up the household** and **Restore a backup** are in
//! `backup_restore`.
//!
//! **Import a vehicle** takes a vehicle's file (a `.zip` exported from this app) in three steps:
//! ① **the file**: what it holds, and if its vehicle is already here, **Import as a copy**;
//! ② **people**: each person in it linked to an account here or made as a new, empty one;
//! ③ **group**, then **Import**, written all at once on the server.

use dioxus::prelude::*;
use domain::api::{ArchiveSummary, ImportOutcome, ImportProblem};
use domain::archive::import::{ChoiceProblem, ImportChoices, PersonChoice};
use domain::asset::{AssetId, AssetName};
use domain::group::GroupId;
use domain::help::Info;
use domain::i18n::{MessageArg, MessageId, messages};
use domain::user::{UserId, Username};

use crate::ui::routes::Route;
use crate::ui::{tr, tr_with};

/// Where the import is.
#[derive(Debug, Clone, PartialEq)]
enum Stage {
    /// Picking the file.
    Picking,
    /// Sending it.
    Uploading,
    /// Step 1, 2, or 3 with what it holds.
    Step(u8, Box<ArchiveSummary>),
    /// Writing it.
    Importing(Box<ArchiveSummary>),
    /// Done.
    Imported {
        asset: AssetId,
        people_made: Vec<Username>,
        left_out: usize,
    },
}

/// What to say about an answer that isn't the next step.
fn problem_message(outcome: &ImportOutcome) -> MessageId {
    match outcome {
        ImportOutcome::Refused { problem } => match problem {
            ImportProblem::NotAnArchive => messages::IMPORT_NOT_AN_ARCHIVE,
            ImportProblem::NewerVersion => messages::IMPORT_NEWER_VERSION,
            ImportProblem::Damaged => messages::IMPORT_DAMAGED,
            ImportProblem::Unsafe => messages::IMPORT_UNSAFE,
            ImportProblem::TooLarge => messages::IMPORT_TOO_LARGE,
            ImportProblem::NotAVehicle => messages::IMPORT_NOT_A_VEHICLE,
            ImportProblem::NotABackup => messages::IMPORT_NOT_A_BACKUP,
            ImportProblem::AlreadyHere => messages::IMPORT_ALREADY_HERE,
            ImportProblem::AlreadyImported => messages::IMPORT_ALREADY_IMPORTED,
            ImportProblem::UploadGone => messages::IMPORT_UPLOAD_GONE,
            ImportProblem::Choices { problem } => match problem {
                ChoiceProblem::NoSuchGroup => messages::IMPORT_NO_SUCH_GROUP,
                ChoiceProblem::PeopleNotChosen
                | ChoiceProblem::NoSuchAccount
                | ChoiceProblem::LinkedTwice => messages::IMPORT_PEOPLE_PROBLEM,
                ChoiceProblem::NoNewId => messages::IMPORT_UNAVAILABLE,
            },
        },
        ImportOutcome::NotAllowed => messages::IMPORT_NOT_ALLOWED,
        ImportOutcome::BackupReady { .. } => messages::IMPORT_NOT_A_VEHICLE,
        ImportOutcome::Ready { .. }
        | ImportOutcome::Imported { .. }
        | ImportOutcome::Cancelled
        | ImportOutcome::Unavailable => messages::IMPORT_UNAVAILABLE,
    }
}

/// Whether two people are linked to the same account (the server refuses that too).
fn linked_twice(people: &[(UserId, PersonChoice)]) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    people.iter().any(|(_, choice)| match choice {
        PersonChoice::Link { user } => !seen.insert(*user),
        PersonChoice::New => false,
    })
}

/// The choices as made, if they can be sent: a copy needs a name that reads.
fn choices(
    as_copy: bool,
    copy_name: &str,
    people: &[(UserId, PersonChoice)],
    group: Option<GroupId>,
) -> Option<ImportChoices> {
    let as_copy = if as_copy {
        Some(AssetName::parse(copy_name).ok()?)
    } else {
        None
    };
    (!linked_twice(people)).then_some(())?;
    Some(ImportChoices {
        as_copy,
        people: people.to_vec(),
        group: group?,
    })
}

/// The screen.
#[component]
pub(crate) fn Backup() -> Element {
    rsx! {
        section { class: "backup-section",
            super::backup_restore::DownloadBackup { in_dialog: false }
        }
        section { class: "backup-section",
            div { class: "with-info",
                h2 { class: "section-heading", {tr(messages::IMPORT_HEADING)} }
                super::InfoButton { info: Info::ImportVehicle }
            }
            p { class: "muted-note", {tr(messages::IMPORT_INTRO)} }
            ImportVehicle {}
        }
        section { class: "backup-section backup-danger",
            super::backup_restore::RestoreBackup {}
        }
    }
}

/// The three steps.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ImportVehicle() -> Element {
    let mut stage = use_signal(|| Stage::Picking);
    let mut problem = use_signal(|| None::<MessageId>);
    let mut as_copy = use_signal(|| false);
    let mut copy_name = use_signal(String::new);
    let mut people = use_signal(Vec::<(UserId, PersonChoice)>::new);
    let mut group = use_signal(|| None::<GroupId>);

    let mut picked = move |files: Vec<dioxus::html::FileData>| {
        let Some(file) = files.into_iter().next() else {
            return;
        };
        problem.set(None);
        stage.set(Stage::Uploading);
        spawn(async move {
            let answer = match file.read_bytes().await {
                Ok(bytes) => crate::data::upload_archive(bytes.to_vec()).await,
                Err(error) => Err(error.to_string()),
            };
            match answer {
                Ok(ImportOutcome::Ready { summary }) => {
                    let must_copy = summary.already_here || summary.imported_before.is_some();
                    as_copy.set(must_copy);
                    let name = summary
                        .vehicle
                        .as_ref()
                        .map(|vehicle| vehicle.asset.name.as_str().to_owned())
                        .unwrap_or_default();
                    copy_name.set(tr_with(
                        messages::IMPORT_COPY_NAME,
                        &[("name", MessageArg::from(name.as_str()))],
                    ));
                    people.set(
                        summary
                            .people
                            .iter()
                            .map(|person| (person.person.id, person.suggestion))
                            .collect(),
                    );
                    let in_its_group = summary.vehicle.as_ref().and_then(|vehicle| {
                        summary
                            .groups
                            .iter()
                            .find(|(id, _)| *id == vehicle.asset.group)
                            .map(|(id, _)| *id)
                    });
                    group.set(in_its_group.or_else(|| summary.groups.first().map(|(id, _)| *id)));
                    stage.set(Stage::Step(1, summary));
                }
                Ok(ImportOutcome::BackupReady { summary }) => {
                    // A backup is restored, not imported: let it go.
                    let _ = crate::data::cancel_import(summary.upload).await;
                    problem.set(Some(messages::IMPORT_NOT_A_VEHICLE));
                    stage.set(Stage::Picking);
                }
                Ok(other) => {
                    problem.set(Some(problem_message(&other)));
                    stage.set(Stage::Picking);
                }
                Err(error) => {
                    tracing::warn!(target: domain::log_area::UI, error, "couldn't upload a file to import");
                    problem.set(Some(messages::IMPORT_UNAVAILABLE));
                    stage.set(Stage::Picking);
                }
            }
        });
    };
    let mut cancel = move |summary: Box<ArchiveSummary>| {
        stage.set(Stage::Picking);
        spawn(async move {
            let _ = crate::data::cancel_import(summary.upload).await;
        });
    };
    let mut import = move |summary: Box<ArchiveSummary>| {
        let Some(chosen) = choices(as_copy(), &copy_name(), &people(), group()) else {
            problem.set(Some(messages::IMPORT_PEOPLE_PROBLEM));
            return;
        };
        problem.set(None);
        stage.set(Stage::Importing(summary.clone()));
        spawn(async move {
            match crate::data::import_vehicle(summary.upload.clone(), chosen).await {
                Ok(ImportOutcome::Imported {
                    asset,
                    people_made,
                    left_out,
                }) => stage.set(Stage::Imported {
                    asset,
                    people_made,
                    left_out,
                }),
                Ok(other) => {
                    problem.set(Some(problem_message(&other)));
                    stage.set(Stage::Step(3, summary));
                }
                Err(_) => {
                    problem.set(Some(messages::IMPORT_UNAVAILABLE));
                    stage.set(Stage::Step(3, summary));
                }
            }
        });
    };

    let body = match stage() {
        Stage::Picking | Stage::Uploading => {
            let busy = stage() == Stage::Uploading;
            rsx! {
                label { class: "sheet-choice",
                    input {
                        r#type: "file",
                        accept: ".zip,application/zip",
                        disabled: busy,
                        onchange: move |event| picked(event.files()),
                    }
                    span { class: "sheet-choice-label", {tr(messages::IMPORT_PICK)} }
                    span { class: "sheet-choice-hint", {tr(messages::IMPORT_PICK_HINT)} }
                }
                if busy {
                    p { class: "muted-note", role: "status", {tr(messages::IMPORT_UPLOADING)} }
                }
            }
        }
        Stage::Step(1, summary) => {
            let must_copy = summary.already_here || summary.imported_before.is_some();
            let next = summary.clone();
            let back = summary.clone();
            rsx! {
                FileStep { summary }
                if must_copy {
                    p { class: "form-error", role: "alert", {tr(messages::IMPORT_ALREADY_HERE)} }
                }
                label { class: "check",
                    input {
                        r#type: "checkbox",
                        checked: as_copy(),
                        disabled: must_copy,
                        onchange: move |event: FormEvent| as_copy.set(event.checked()),
                    }
                    span { {tr(messages::IMPORT_AS_COPY)} }
                }
                if as_copy() {
                    label { class: "field",
                        span { class: "field-label", {tr(messages::IMPORT_COPY_NAME_LABEL)} }
                        input {
                            r#type: "text",
                            value: "{copy_name}",
                            oninput: move |event| copy_name.set(event.value()),
                        }
                    }
                    p { class: "muted-note", {tr(messages::IMPORT_AS_COPY_NOTE)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| cancel(back.clone()), {tr(messages::ACTION_CANCEL)} }
                    button {
                        class: "primary-button",
                        r#type: "button",
                        disabled: as_copy() && AssetName::parse(&copy_name()).is_err(),
                        onclick: move |_| stage.set(Stage::Step(2, next.clone())),
                        {tr(messages::IMPORT_NEXT)}
                    }
                }
            }
        }
        Stage::Step(2, summary) => {
            let next = summary.clone();
            let back = summary.clone();
            let twice = linked_twice(&people());
            rsx! {
                h3 { class: "section-heading", {tr(messages::IMPORT_PEOPLE_HEADING)} }
                p { class: "muted-note", {tr(messages::IMPORT_PEOPLE_INTRO)} }
                for (index, person) in summary.people.iter().enumerate() {
                    label { key: "{person.person.id}", class: "field",
                        span { class: "field-label",
                            {format!("{} (@{})", person.person.display_name, person.person.username.as_str())}
                        }
                        select {
                            value: choice_value(people().get(index).map(|(_, choice)| *choice)),
                            onchange: move |event| {
                                let picked = choice_from(&event.value());
                                people.with_mut(|people| {
                                    if let (Some(entry), Some(picked)) = (people.get_mut(index), picked) {
                                        entry.1 = picked;
                                    }
                                });
                            },
                            option { value: "new", {tr(messages::IMPORT_PERSON_NEW)} }
                            for account in summary.accounts.iter() {
                                option {
                                    key: "{account.id}",
                                    value: "{account.id}",
                                    {tr_with(messages::IMPORT_PERSON_LINK, &[
                                        ("name", MessageArg::from(account.display_name.as_str())),
                                        ("username", MessageArg::from(account.username.as_str())),
                                    ])}
                                }
                            }
                        }
                    }
                }
                if twice {
                    p { class: "form-error", role: "alert", {tr(messages::IMPORT_PEOPLE_PROBLEM)} }
                }
                p { class: "muted-note", {tr(messages::IMPORT_PERSON_NEW_NOTE)} }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| stage.set(Stage::Step(1, back.clone())), {tr(messages::IMPORT_BACK)} }
                    button {
                        class: "primary-button",
                        r#type: "button",
                        disabled: twice,
                        onclick: move |_| stage.set(Stage::Step(3, next.clone())),
                        {tr(messages::IMPORT_NEXT)}
                    }
                }
            }
        }
        Stage::Step(_, summary) | Stage::Importing(summary) => {
            let busy = matches!(stage(), Stage::Importing(_));
            let back = summary.clone();
            let go = summary.clone();
            rsx! {
                h3 { class: "section-heading", {tr(messages::IMPORT_GROUP_HEADING)} }
                label { class: "field",
                    span { class: "field-label", {tr(messages::IMPORT_GROUP)} }
                    select {
                        disabled: busy,
                        value: group().map(|id| id.to_string()).unwrap_or_default(),
                        onchange: move |event| group.set(event.value().parse().ok()),
                        for (id, name) in summary.groups.iter() {
                            option { key: "{id}", value: "{id}", {name.clone()} }
                        }
                    }
                }
                p { class: "muted-note", {tr(messages::IMPORT_ALL_AT_ONCE)} }
                if busy {
                    p { class: "muted-note", role: "status", {tr(messages::IMPORT_IMPORTING)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", disabled: busy, onclick: move |_| stage.set(Stage::Step(2, back.clone())), {tr(messages::IMPORT_BACK)} }
                    button { class: "primary-button", r#type: "button", disabled: busy || group().is_none(), onclick: move |_| import(go.clone()), {tr(messages::IMPORT_ACTION)} }
                }
            }
        }
        Stage::Imported {
            asset,
            people_made,
            left_out,
        } => rsx! {
            p { class: "dialog-text", role: "status", {tr(messages::IMPORT_DONE)} }
            if !people_made.is_empty() {
                p { class: "muted-note",
                    {tr_with(messages::IMPORT_PEOPLE_MADE, &[(
                        "names",
                        MessageArg::from(people_made.iter().map(Username::as_str).collect::<Vec<_>>().join(", ").as_str()),
                    )])}
                }
            }
            if left_out > 0 {
                p { class: "muted-note",
                    {tr_with(messages::IMPORT_LEFT_OUT, &[("count", MessageArg::from(i64::try_from(left_out).unwrap_or(i64::MAX)))])}
                }
            }
            div { class: "form-buttons",
                button { class: "secondary-button", r#type: "button", onclick: move |_| stage.set(Stage::Picking), {tr(messages::IMPORT_ANOTHER)} }
                Link { class: "primary-button", to: Route::VehicleDetail { asset_id: asset.to_string() }, {tr(messages::IMPORT_OPEN)} }
            }
        },
    };
    rsx! {
        if let Stage::Step(step, _) = stage() {
            p { class: "muted-note", {tr_with(messages::IMPORT_STEP, &[("step", MessageArg::from(i64::from(step)))])} }
        }
        {body}
        if let Some(message) = problem() {
            p { class: "form-error", role: "alert", {tr(message)} }
        }
    }
}

/// Step ①: what the file holds.
#[component]
fn FileStep(summary: Box<ArchiveSummary>) -> Element {
    let zone = super::squawks::use_device_zone();
    let units = crate::ui::units::use_units();
    let made = domain::dates::format_date(
        summary.manifest.made,
        &zone(),
        units().date_format,
        domain::i18n::Translator::english(),
    )
    .unwrap_or_default();
    let Some(vehicle) = summary.vehicle.clone() else {
        return rsx! {
            p { class: "form-error", role: "alert", {tr(messages::IMPORT_NOT_A_VEHICLE)} }
        };
    };
    let count = |value: usize| MessageArg::from(i64::try_from(value).unwrap_or(i64::MAX));
    rsx! {
        h3 { class: "section-heading", {vehicle.asset.name.as_str().to_owned()} }
        p { class: "muted-note",
            {tr_with(messages::IMPORT_MADE, &[("when", MessageArg::from(made.as_str())), ("app", MessageArg::from(summary.manifest.app.as_str()))])}
        }
        p { class: "dialog-text",
            {tr_with(messages::IMPORT_HOLDS, &[
                ("records", count(vehicle.events)),
                ("issue-count", count(vehicle.squawks)),
                ("files", count(vehicle.attachments)),
                ("people", count(summary.people.len())),
            ])}
        }
        if vehicle.left_out > 0 {
            p { class: "muted-note", {tr_with(messages::IMPORT_LEFT_OUT, &[("count", count(vehicle.left_out))])} }
        }
    }
}

/// A person's choice as the select's value: `new`, or the account's ID.
fn choice_value(choice: Option<PersonChoice>) -> String {
    match choice {
        Some(PersonChoice::Link { user }) => user.to_string(),
        Some(PersonChoice::New) | None => "new".to_owned(),
    }
}

/// The choice a select's value is.
fn choice_from(value: &str) -> Option<PersonChoice> {
    if value == "new" {
        Some(PersonChoice::New)
    } else {
        value.parse().ok().map(|user| PersonChoice::Link { user })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::test_support::test_id;

    #[test]
    fn a_choice_reads_back_from_its_select_value() {
        for choice in [PersonChoice::New, PersonChoice::Link { user: test_id(7) }] {
            assert_eq!(choice_from(&choice_value(Some(choice))), Some(choice));
        }
        assert_eq!(choice_from("someone"), None);
    }

    #[test]
    fn the_choices_need_a_copy_name_a_group_and_each_account_once() {
        let people = vec![
            (test_id(1), PersonChoice::Link { user: test_id(10) }),
            (test_id(2), PersonChoice::New),
        ];
        let group = Some(test_id(20));
        let made = choices(true, "Test truck (imported)", &people, group).unwrap();
        assert_eq!(made.as_copy.unwrap().as_str(), "Test truck (imported)");
        assert_eq!(choices(false, "", &people, group).unwrap().as_copy, None);
        assert_eq!(
            choices(true, "  ", &people, group),
            None,
            "a copy needs a name"
        );
        assert_eq!(choices(false, "", &people, None), None, "and a group");
        let twice = vec![
            (test_id(1), PersonChoice::Link { user: test_id(10) }),
            (test_id(2), PersonChoice::Link { user: test_id(10) }),
        ];
        assert!(linked_twice(&twice));
        assert_eq!(choices(false, "", &twice, group), None);
    }

    #[test]
    fn each_refusal_has_its_own_message() {
        let refused = |problem| ImportOutcome::Refused { problem };
        let all = [
            ImportProblem::NotAnArchive,
            ImportProblem::NewerVersion,
            ImportProblem::Damaged,
            ImportProblem::Unsafe,
            ImportProblem::TooLarge,
            ImportProblem::NotAVehicle,
            ImportProblem::AlreadyHere,
            ImportProblem::AlreadyImported,
            ImportProblem::UploadGone,
        ];
        let said: std::collections::BTreeSet<_> = all
            .into_iter()
            .map(|problem| problem_message(&refused(problem)).as_str())
            .collect();
        assert_eq!(said.len(), all.len());
        assert_eq!(
            problem_message(&ImportOutcome::NotAllowed),
            messages::IMPORT_NOT_ALLOWED
        );
    }
}
