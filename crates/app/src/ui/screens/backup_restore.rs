//! **Back up the household** and **Restore a backup** (Manage → Backup and import;
//! phaseplan-6.md 6e, #093; sketch parts 1A, 4, and 5), and restoring while setting up a fresh
//! server.
//!
//! - **Backing up:** the server makes the backup in the background (a household's can take
//!   minutes; this screen asks how it's going), then it downloads: in a browser straight to a
//!   file from a one-time link; on a desktop to a file chosen in the Save dialog, as it arrives.
//! - **Restoring onto a server in use**, in four steps: ① what the backup holds and what would
//!   be lost; ② a backup of now, made and **downloaded** (Next waits for the server to say it
//!   was sent to the end); ③ and ④ the two sentences typed. Then it runs on the server, and
//!   everyone is signed out.
//! - **Restoring while setting up** ([`SetupRestore`]): the setup code, the file, Restore.
//!
//! The backup is **streamed** from its file to the server (a browser sends the chosen file
//! itself; a desktop reads it from the disk as it sends). The temporary passwords a restore
//! makes are kept in [`RESTORED`] until dismissed, so they're still shown when the restore's
//! signing everyone out moves this device to the sign-in page ([`RestoredNotice`]).

use dioxus::prelude::*;
use domain::api::{
    BackupOutcome, BackupSummary, ImportOutcome, ImportProblem, MadeBackup, RestoreOutcome,
    RestoreProblem, UploadToken,
};
use domain::archive::restore::{FIRST_SENTENCE, SECOND_SENTENCE, size_text, typed_matches};
use domain::help::Info;
use domain::i18n::{MessageArg, MessageId, messages};
use domain::secret::Secret;
use domain::sync::TemporaryPassword;

use crate::ui::{tr, tr_with};

/// Whether this is the desktop app (its own Open and Save dialogs) rather than a browser.
const DESKTOP: bool = cfg!(all(feature = "desktop", not(target_arch = "wasm32")));

/// The file input a browser sends a backup from.
const FILE_INPUT: &str = "backup-file";

/// A restore's result, kept until it's dismissed: its temporary passwords (shown once) and
/// how many photos and documents were left out.
pub(crate) static RESTORED: GlobalSignal<Option<(Vec<TemporaryPassword>, usize)>> =
    Signal::global(|| None);

/// Waits `millis` milliseconds.
async fn pause(millis: u64) {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    tokio::time::sleep(std::time::Duration::from_millis(millis)).await;
    #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
    {
        let script =
            format!("await new Promise((resolve) => setTimeout(resolve, {millis})); return true;");
        let _ = document::eval(&script).join::<bool>().await;
    }
}

/// A count as a message argument.
fn count(value: usize) -> MessageArg {
    MessageArg::from(i64::try_from(value).unwrap_or(i64::MAX))
}

/// What to say about an upload that isn't a backup ready to restore.
fn upload_problem(outcome: &ImportOutcome) -> MessageId {
    match outcome {
        ImportOutcome::Refused { problem } => file_problem(*problem),
        ImportOutcome::Ready { .. } => messages::IMPORT_NOT_A_BACKUP,
        ImportOutcome::NotAllowed => messages::RESTORE_NOT_ALLOWED,
        ImportOutcome::BackupReady { .. }
        | ImportOutcome::Imported { .. }
        | ImportOutcome::Cancelled
        | ImportOutcome::Unavailable => messages::IMPORT_UNAVAILABLE,
    }
}

/// What to say about a file that can't be restored.
const fn file_problem(problem: ImportProblem) -> MessageId {
    match problem {
        ImportProblem::NotAnArchive => messages::IMPORT_NOT_AN_ARCHIVE,
        ImportProblem::NewerVersion => messages::IMPORT_NEWER_VERSION,
        ImportProblem::Damaged => messages::IMPORT_DAMAGED,
        ImportProblem::Unsafe => messages::IMPORT_UNSAFE,
        ImportProblem::TooLarge => messages::IMPORT_TOO_LARGE,
        ImportProblem::NotABackup => messages::IMPORT_NOT_A_BACKUP,
        ImportProblem::UploadGone => messages::IMPORT_UPLOAD_GONE,
        ImportProblem::NotAVehicle
        | ImportProblem::AlreadyHere
        | ImportProblem::AlreadyImported
        | ImportProblem::Choices { .. } => messages::RESTORE_FAILED,
    }
}

/// What to say about a restore that didn't start or didn't finish.
fn restore_problem(outcome: &RestoreOutcome) -> MessageId {
    match outcome {
        RestoreOutcome::Refused { problem } => match problem {
            RestoreProblem::File { problem } => file_problem(*problem),
            RestoreProblem::NotDownloaded => messages::RESTORE_NOT_DOWNLOADED,
            RestoreProblem::Mistyped => messages::RESTORE_MISTYPED,
            RestoreProblem::NotFresh => messages::RESTORE_NOT_FRESH,
        },
        RestoreOutcome::WrongCode | RestoreOutcome::TooManyAttempts { .. } => {
            messages::SETUP_WRONG_CODE
        }
        RestoreOutcome::NotAllowed => messages::RESTORE_NOT_ALLOWED,
        RestoreOutcome::Started
        | RestoreOutcome::Running
        | RestoreOutcome::Restored { .. }
        | RestoreOutcome::Unavailable => messages::RESTORE_FAILED,
    }
}

/// Where making a backup stands, asked again every few seconds while one is being made or
/// waits to be downloaded.
fn use_backup_status() -> Signal<Option<BackupOutcome>> {
    let mut status = use_signal(|| None::<BackupOutcome>);
    use_future(move || async move {
        loop {
            if let Ok(answer) = crate::data::backup_status().await {
                status.set(Some(answer));
            }
            let busy = matches!(
                status(),
                Some(
                    BackupOutcome::Making
                        | BackupOutcome::Ready {
                            backup: MadeBackup {
                                downloaded: false,
                                ..
                            }
                        }
                )
            );
            pause(if busy { 2_000 } else { 15_000 }).await;
        }
    });
    status
}

/// Asks how the restore of `upload` is going until it's done, keeping its result in
/// [`RESTORED`] (it runs past this screen: the restore signs this device out). `on_problem`
/// hears why it failed.
fn follow_restore(upload: UploadToken, mut on_problem: impl FnMut(MessageId) + 'static) {
    dioxus_core::spawn_forever(async move {
        loop {
            pause(2_000).await;
            match crate::data::restore_status(upload.clone()).await {
                Ok(RestoreOutcome::Running) | Err(_) => {}
                Ok(RestoreOutcome::Restored {
                    passwords,
                    left_out,
                }) => {
                    *RESTORED.write() = Some((passwords, left_out));
                    return;
                }
                Ok(other) => {
                    on_problem(restore_problem(&other));
                    return;
                }
            }
        }
    });
}

/// **Back up the household**: Make a backup, then download it. `in_dialog`: inside Export
/// backup… (standalone, phaseplan-6.md 7e), which has its own title and text.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn DownloadBackup(in_dialog: bool) -> Element {
    let mut status = use_backup_status();
    let mut originals = use_signal(|| false);
    let zone = super::squawks::use_device_zone();
    let units = crate::ui::units::use_units();
    let make = move |_| {
        spawn(async move {
            if let Ok(answer) = crate::data::start_backup(originals(), zone()).await {
                status.set(Some(answer));
            }
        });
    };
    let date = move |when| {
        domain::dates::format_date(
            when,
            &zone(),
            units().date_format,
            domain::i18n::Translator::english(),
        )
        .unwrap_or_default()
    };
    let making = matches!(status(), Some(BackupOutcome::Making));
    rsx! {
        if !in_dialog {
            div { class: "with-info",
                h2 { class: "section-heading", {tr(messages::BACKUP_HEADING)} }
                super::InfoButton { info: Info::Backup }
            }
            p { class: "muted-note", {tr(messages::BACKUP_INTRO)} }
        }
        match status() {
            Some(BackupOutcome::Idle { last, downloaded }) => rsx! {
                if let Some(when) = last {
                    p { class: "muted-note", {tr_with(messages::BACKUP_LAST, &[("when", MessageArg::from(date(when).as_str()))])} }
                } else {
                    p { class: "muted-note", {tr(messages::BACKUP_NEVER)} }
                }
                if let Some(when) = downloaded {
                    p { class: "muted-note", {tr_with(messages::BACKUP_LAST_DOWNLOADED, &[("when", MessageArg::from(date(when).as_str()))])} }
                }
            },
            Some(BackupOutcome::Making) => rsx! {
                p { class: "muted-note", role: "status", {tr(messages::BACKUP_MAKING)} }
            },
            Some(BackupOutcome::Ready { backup }) => rsx! {
                ReadyBackup { backup }
            },
            Some(BackupOutcome::Failed) => rsx! {
                p { class: "form-error", role: "alert", {tr(messages::BACKUP_FAILED)} }
            },
            Some(BackupOutcome::NotAllowed) => rsx! {
                p { class: "form-error", role: "alert", {tr(messages::BACKUP_NOT_ALLOWED)} }
            },
            Some(BackupOutcome::Unavailable) => rsx! {
                p { class: "form-error", role: "alert", {tr(messages::IMPORT_UNAVAILABLE)} }
            },
            None => rsx! {},
        }
        label { class: "check",
            input {
                r#type: "checkbox",
                checked: originals(),
                disabled: making,
                onchange: move |event: FormEvent| originals.set(event.checked()),
            }
            span { {tr(messages::BACKUP_ORIGINALS)} }
        }
        div { class: "form-buttons",
            button { class: "primary-button", r#type: "button", disabled: making, onclick: make, {tr(messages::BACKUP_MAKE)} }
        }
        p { class: "muted-note", {tr(messages::BACKUP_KEPT)} }
    }
}

/// A made backup: its name and size, and the way to download it.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ReadyBackup(backup: MadeBackup) -> Element {
    let mut downloading = use_signal(|| false);
    let path = domain::api::backup_download_path(&backup.ticket);
    let size = size_text(backup.bytes);
    let ready = tr_with(
        messages::BACKUP_READY,
        &[
            ("name", MessageArg::from(backup.name.as_str())),
            ("size", MessageArg::from(size.as_str())),
        ],
    );
    let (ticket, name) = (backup.ticket.clone(), backup.name.clone());
    let save = move |_| {
        let (ticket, name) = (ticket.clone(), name.clone());
        downloading.set(true);
        spawn(async move {
            #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
            if let Err(error) = crate::files::download_backup(&ticket, &name).await {
                tracing::warn!(target: domain::log_area::UI, error, "couldn't download the backup");
            }
            #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
            let _ = (ticket, name);
            downloading.set(false);
        });
    };
    rsx! {
        p { class: "dialog-text", {ready} }
        if backup.downloaded {
            p { class: "muted-note", role: "status", {tr(messages::BACKUP_DOWNLOADED)} }
        }
        div { class: "form-buttons",
            if DESKTOP {
                button { class: "secondary-button", r#type: "button", disabled: downloading(), onclick: save,
                    if downloading() { {tr(messages::BACKUP_DOWNLOADING)} } else { {tr(messages::BACKUP_DOWNLOAD)} }
                }
            } else {
                a { class: "secondary-button", href: "{path}", download: "{backup.name}", {tr(messages::BACKUP_DOWNLOAD)} }
            }
        }
    }
}

/// Choosing the backup file: a button opening the Open dialog on a desktop, a file input in a
/// browser. `on_chosen` runs when one is chosen (the desktop's dialog opens then).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ChooseBackup(busy: bool, on_chosen: EventHandler<()>) -> Element {
    rsx! {
        if DESKTOP {
            div { class: "form-buttons",
                button { class: "secondary-button", r#type: "button", disabled: busy, onclick: move |_| on_chosen.call(()), {tr(messages::RESTORE_PICK)} }
            }
            p { class: "muted-note", {tr(messages::RESTORE_PICK_HINT)} }
        } else {
            label { class: "sheet-choice",
                input {
                    id: FILE_INPUT,
                    r#type: "file",
                    accept: ".zip,application/zip",
                    disabled: busy,
                    onchange: move |_| on_chosen.call(()),
                }
                span { class: "sheet-choice-label", {tr(messages::RESTORE_PICK)} }
                span { class: "sheet-choice-hint", {tr(messages::RESTORE_PICK_HINT)} }
            }
        }
        if busy {
            p { class: "muted-note", role: "status", {tr(messages::RESTORE_UPLOADING)} }
        }
    }
}

/// Step ①: what the backup holds, and what would be lost here.
#[component]
fn BackupFacts(summary: Box<BackupSummary>, fresh: bool) -> Element {
    let zone = super::squawks::use_device_zone();
    let units = crate::ui::units::use_units();
    let made = domain::dates::format_date(
        summary.manifest.made,
        &zone(),
        units().date_format,
        domain::i18n::Translator::english(),
    )
    .unwrap_or_default();
    let loss = &summary.loss;
    let lost_people = loss
        .people
        .iter()
        .map(domain::user::Username::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    rsx! {
        p { class: "muted-note",
            {tr_with(messages::IMPORT_MADE, &[("when", MessageArg::from(made.as_str())), ("app", MessageArg::from(summary.manifest.app.as_str()))])}
        }
        p { class: "dialog-text",
            {tr_with(messages::RESTORE_HOLDS, &[
                ("vehicles", count(summary.vehicles)),
                ("records", count(summary.records)),
                ("people", count(summary.people)),
                ("files", count(summary.attachments)),
            ])}
        }
        if !fresh {
            p { class: "dialog-text",
                {tr_with(messages::RESTORE_HERE, &[("vehicles", count(summary.vehicles_here)), ("records", count(summary.records_here))])}
            }
            if loss.vehicles > 0 || loss.records > 0 {
                p { class: "form-error", {tr_with(messages::RESTORE_LOSES, &[("vehicles", count(loss.vehicles)), ("records", count(loss.records))])} }
            }
            if !loss.people.is_empty() {
                p { class: "form-error", {tr_with(messages::RESTORE_LOSES_PEOPLE, &[("names", MessageArg::from(lost_people.as_str()))])} }
            }
            if loss.vehicles == 0 && loss.records == 0 && loss.people.is_empty() {
                p { class: "muted-note", {tr(messages::RESTORE_LOSES_NOTHING)} }
            }
        }
    }
}

/// The temporary passwords a restore made, shown until dismissed.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn RestoredNotice() -> Element {
    let Some((passwords, left_out)) = RESTORED() else {
        return rsx! {};
    };
    rsx! {
        div { class: "backup-restored", role: "status",
            p { class: "dialog-text", {tr(messages::RESTORE_DONE)} }
            if !passwords.is_empty() {
                p { class: "muted-note", {tr(messages::RESTORE_PASSWORDS)} }
                ul { class: "restore-passwords",
                    for person in passwords {
                        li { key: "{person.username}",
                            {format!("{} (@{}): ", person.display_name, person.username)}
                            code { class: "mono", {person.password.expose().to_owned()} }
                        }
                    }
                }
            }
            if left_out > 0 {
                p { class: "muted-note", {tr_with(messages::IMPORT_LEFT_OUT, &[("count", count(left_out))])} }
            }
            div { class: "form-buttons",
                button { class: "primary-button", r#type: "button", onclick: move |_| { *RESTORED.write() = None; }, {tr(messages::ACTION_CLOSE)} }
            }
        }
    }
}

/// Where restoring onto this server is.
#[derive(Debug, Clone, PartialEq)]
enum Stage {
    /// Choosing the file.
    Choosing,
    /// Sending it.
    Uploading,
    /// Step 1 to 4, with what it holds.
    Step(u8, Box<BackupSummary>),
    /// Running on the server.
    Running,
}

/// **Restore a backup** onto this server, in use: four steps, then it runs on the server.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(super) fn RestoreBackup() -> Element {
    let mut stage = use_signal(|| Stage::Choosing);
    let mut problem = use_signal(|| None::<MessageId>);
    let mut first = use_signal(String::new);
    let mut second = use_signal(String::new);
    let mut status = use_backup_status();
    let zone = super::squawks::use_device_zone();
    let auth = crate::ui::auth::use_auth();

    let chosen = move |()| {
        problem.set(None);
        stage.set(Stage::Uploading);
        spawn(async move {
            match crate::data::upload_backup(FILE_INPUT, None).await {
                Ok(Some(ImportOutcome::BackupReady { summary })) => {
                    first.set(String::new());
                    second.set(String::new());
                    stage.set(Stage::Step(1, summary));
                }
                Ok(Some(other)) => {
                    problem.set(Some(upload_problem(&other)));
                    stage.set(Stage::Choosing);
                }
                Ok(None) => stage.set(Stage::Choosing),
                Err(error) => {
                    tracing::warn!(target: domain::log_area::UI, error, "couldn't send a backup");
                    problem.set(Some(messages::IMPORT_UNAVAILABLE));
                    stage.set(Stage::Choosing);
                }
            }
        });
    };
    let mut cancel = move |summary: Box<BackupSummary>| {
        stage.set(Stage::Choosing);
        spawn(async move {
            let _ = crate::data::cancel_import(summary.upload).await;
        });
    };
    let mut to_step_two = move |summary: Box<BackupSummary>| {
        let upload = summary.upload.clone();
        stage.set(Stage::Step(2, summary));
        spawn(async move {
            if let Ok(answer) = crate::data::prepare_restore(upload, zone()).await {
                status.set(Some(answer));
            }
        });
    };
    let mut replace = move |summary: Box<BackupSummary>| {
        problem.set(None);
        let upload = summary.upload.clone();
        spawn(async move {
            match crate::data::replace_with_backup(upload.clone(), first(), second()).await {
                Ok(RestoreOutcome::Started | RestoreOutcome::Running) => {
                    stage.set(Stage::Running);
                    // The screen may be gone by then (the restore signs this device out).
                    follow_restore(upload, move |message| {
                        if let Ok(mut said) = problem.try_write() {
                            *said = Some(message);
                        }
                        if let Ok(mut at) = stage.try_write() {
                            *at = Stage::Choosing;
                        }
                    });
                }
                Ok(other) => problem.set(Some(restore_problem(&other))),
                Err(_) => problem.set(Some(messages::IMPORT_UNAVAILABLE)),
            }
        });
    };

    if RESTORED().is_some() {
        return rsx! {
            RestoredNotice {}
            div { class: "form-buttons",
                button { class: "secondary-button", r#type: "button", onclick: move |_| async move { crate::ui::auth::refresh(auth).await; }, {tr(messages::RESTORE_SIGN_IN)} }
            }
        };
    }
    let body = match stage() {
        Stage::Choosing | Stage::Uploading => rsx! {
            ChooseBackup { busy: stage() == Stage::Uploading, on_chosen: chosen }
        },
        Stage::Step(1, summary) => {
            let (next, back) = (summary.clone(), summary.clone());
            rsx! {
                BackupFacts { summary, fresh: false }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| cancel(back.clone()), {tr(messages::ACTION_CANCEL)} }
                    button { class: "primary-button", r#type: "button", onclick: move |_| to_step_two(next.clone()), {tr(messages::IMPORT_NEXT)} }
                }
            }
        }
        Stage::Step(2, summary) => {
            let downloaded = matches!(
                status(),
                Some(BackupOutcome::Ready {
                    backup: MadeBackup {
                        downloaded: true,
                        ..
                    }
                })
            );
            let (next, back) = (summary.clone(), summary);
            rsx! {
                h3 { class: "section-heading", {tr(messages::RESTORE_NOW_HEADING)} }
                p { class: "muted-note", {tr(messages::RESTORE_NOW_INTRO)} }
                match status() {
                    Some(BackupOutcome::Ready { backup }) => rsx! { ReadyBackup { backup } },
                    Some(BackupOutcome::Failed) => rsx! {
                        p { class: "form-error", role: "alert", {tr(messages::BACKUP_FAILED)} }
                    },
                    _ => rsx! {
                        p { class: "muted-note", role: "status", {tr(messages::BACKUP_MAKING)} }
                    },
                }
                if !downloaded {
                    p { class: "muted-note", {tr(messages::RESTORE_NOW_WAIT)} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| cancel(back.clone()), {tr(messages::ACTION_CANCEL)} }
                    button { class: "primary-button", r#type: "button", disabled: !downloaded, onclick: move |_| stage.set(Stage::Step(3, next.clone())), {tr(messages::IMPORT_NEXT)} }
                }
            }
        }
        Stage::Step(3, summary) => {
            let (next, back) = (summary.clone(), summary);
            rsx! {
                p { class: "dialog-text", {tr(messages::RESTORE_GATE_ONE)} }
                super::TypeToConfirm { expected: FIRST_SENTENCE.to_owned(), value: first, autofocus: true }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| cancel(back.clone()), {tr(messages::ACTION_CANCEL)} }
                    button { class: "primary-button", r#type: "button", disabled: !typed_matches(&first(), FIRST_SENTENCE), onclick: move |_| stage.set(Stage::Step(4, next.clone())), {tr(messages::IMPORT_NEXT)} }
                }
            }
        }
        Stage::Step(_, summary) => {
            let (go, back) = (summary.clone(), summary);
            rsx! {
                p { class: "dialog-text", {tr(messages::RESTORE_GATE_TWO)} }
                super::TypeToConfirm { expected: SECOND_SENTENCE.to_owned(), value: second, autofocus: true }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| cancel(back.clone()), {tr(messages::ACTION_CANCEL)} }
                    button { class: "danger-button", r#type: "button", disabled: !typed_matches(&second(), SECOND_SENTENCE), onclick: move |_| replace(go.clone()), {tr(messages::RESTORE_REPLACE)} }
                }
            }
        }
        Stage::Running => rsx! {
            p { class: "muted-note", role: "status", {tr(messages::RESTORE_RUNNING)} }
        },
    };
    rsx! {
        div { class: "with-info",
            h2 { class: "section-heading", {tr(messages::RESTORE_HEADING)} }
            super::InfoButton { info: Info::Restore }
        }
        p { class: "muted-note", {tr(messages::RESTORE_INTRO)} }
        if let Stage::Step(step, _) = stage() {
            p { class: "muted-note", {tr_with(messages::RESTORE_STEP, &[("step", MessageArg::from(i64::from(step)))])} }
        }
        {body}
        if let Some(message) = problem() {
            p { class: "form-error", role: "alert", {tr(message)} }
        }
    }
}

/// Restoring a backup while setting up a fresh server (sketch part 5), with the setup `code`
/// already checked. `on_back` returns to setting up a new household.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn SetupRestore(code: Signal<String>, on_back: EventHandler<()>) -> Element {
    let mut summary = use_signal(|| None::<Box<BackupSummary>>);
    let mut busy = use_signal(|| false);
    let mut running = use_signal(|| false);
    let mut problem = use_signal(|| None::<MessageId>);
    let auth = crate::ui::auth::use_auth();

    let chosen = move |()| {
        problem.set(None);
        busy.set(true);
        spawn(async move {
            match crate::data::upload_backup(FILE_INPUT, Some(&code())).await {
                Ok(Some(ImportOutcome::BackupReady { summary: found })) => summary.set(Some(found)),
                Ok(Some(other)) => problem.set(Some(upload_problem(&other))),
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(target: domain::log_area::UI, error, "couldn't send a backup");
                    problem.set(Some(messages::IMPORT_UNAVAILABLE));
                }
            }
            busy.set(false);
        });
    };
    let restore = move |_| {
        let Some(found) = summary() else {
            return;
        };
        problem.set(None);
        busy.set(true);
        spawn(async move {
            let upload = found.upload.clone();
            match crate::data::restore_at_setup(Secret::new(code()), upload.clone()).await {
                Ok(RestoreOutcome::Started | RestoreOutcome::Running) => {
                    running.set(true);
                    follow_restore(upload, move |message| {
                        if let Ok(mut said) = problem.try_write() {
                            *said = Some(message);
                        }
                        if let Ok(mut going) = running.try_write() {
                            *going = false;
                        }
                    });
                }
                Ok(other) => problem.set(Some(restore_problem(&other))),
                Err(_) => problem.set(Some(messages::IMPORT_UNAVAILABLE)),
            }
            busy.set(false);
        });
    };

    // The sign-in card shows the passwords (`RestoredNotice`, above this).
    if RESTORED().is_some() {
        return rsx! {
            div { class: "form-buttons",
                button { class: "secondary-button", r#type: "button", onclick: move |_| async move { crate::ui::auth::refresh(auth).await; }, {tr(messages::RESTORE_SIGN_IN)} }
            }
        };
    }
    rsx! {
        div { class: "auth-form",
            h1 { class: "auth-title", {tr(messages::SETUP_RESTORE_TITLE)} }
            p { class: "auth-help", {tr(messages::SETUP_RESTORE_INTRO)} }
            match summary() {
                None => rsx! { ChooseBackup { busy: busy(), on_chosen: chosen } },
                Some(found) => rsx! {
                    BackupFacts { summary: found, fresh: true }
                    if running() {
                        p { class: "muted-note", role: "status", {tr(messages::RESTORE_RUNNING)} }
                    } else {
                        button { class: "primary-button", r#type: "button", disabled: busy(), onclick: restore, {tr(messages::SETUP_RESTORE_ACTION)} }
                    }
                },
            }
            if let Some(message) = problem() {
                p { class: "form-error", role: "alert", {tr(message)} }
            }
            if !running() {
                button { class: "link-button", r#type: "button", onclick: move |_| on_back.call(()), {tr(messages::ACTION_BACK)} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_restore_refusal_has_its_own_message() {
        let refused = |problem| RestoreOutcome::Refused { problem };
        let all = [
            RestoreProblem::NotDownloaded,
            RestoreProblem::Mistyped,
            RestoreProblem::NotFresh,
            RestoreProblem::File {
                problem: ImportProblem::Damaged,
            },
            RestoreProblem::File {
                problem: ImportProblem::NotABackup,
            },
        ];
        let said: std::collections::BTreeSet<_> = all
            .into_iter()
            .map(|problem| restore_problem(&refused(problem)).as_str())
            .collect();
        assert_eq!(said.len(), all.len());
        assert_eq!(
            upload_problem(&ImportOutcome::NotAllowed),
            messages::RESTORE_NOT_ALLOWED
        );
    }
}
