//! **Move to a server…** (phaseplan-6.md 7f, sketch 5A) and **Remove this computer's
//! records** (Settings → This computer's records), on a desktop in standalone mode.
//!
//! The move, in Admin mode: ① the new server's address and setup code, checked; ② a backup
//! made here, copied into the data folder, sent to the server, and restored there, each stage
//! shown; ③ the temporary passwords (shown once), and the server saved as the one to use from
//! the next start. The work is in [`crate::moving`].

use dioxus::prelude::*;
use domain::api::{BackupOutcome, MadeBackup};
use domain::i18n::{MessageArg, MessageId, messages};
use domain::log_area;
use domain::secret::Secret;
use domain::server_address::ServerAddress;
use domain::sync::TemporaryPassword;

use crate::moving;
use crate::ui::{tr, tr_with};

/// The word typed to remove this computer's records.
const REMOVE_WORD: &str = "REMOVE";

/// Where the move is.
#[derive(Debug, Clone, PartialEq)]
enum Stage {
    /// The address and code.
    Enter,
    /// Moving: what it's doing now.
    Working(MessageId),
    /// Moved: the temporary passwords, the files left out, and whether the server was saved.
    Done(Vec<TemporaryPassword>, usize, bool),
}

/// Waits `millis` milliseconds.
async fn pause(millis: u64) {
    tokio::time::sleep(std::time::Duration::from_millis(millis)).await;
}

/// Makes a backup on this computer's server (originals included: it's a move) and waits until
/// it's ready to download.
async fn make_backup() -> Result<MadeBackup, MessageId> {
    // The zone only names the file, which the new server never keeps.
    let zone = domain::location::TimeZone::utc();
    let started = crate::data::start_backup(true, zone)
        .await
        .map_err(|_| messages::MOVE_SERVER_BACKUP_FAILED)?;
    if !matches!(started, BackupOutcome::Making) {
        return Err(backup_problem(&started));
    }
    loop {
        pause(2_000).await;
        match crate::data::backup_status().await {
            Ok(BackupOutcome::Ready { backup }) => return Ok(backup),
            Ok(BackupOutcome::Making) | Err(_) => {}
            Ok(other) => return Err(backup_problem(&other)),
        }
    }
}

const fn backup_problem(outcome: &BackupOutcome) -> MessageId {
    match outcome {
        BackupOutcome::NotAllowed => messages::MOVE_SERVER_NEEDS_ADMIN,
        BackupOutcome::Idle { .. }
        | BackupOutcome::Making
        | BackupOutcome::Ready { .. }
        | BackupOutcome::Failed
        | BackupOutcome::Unavailable => messages::MOVE_SERVER_BACKUP_FAILED,
    }
}

/// The whole move to `server` with `code`, telling `stage` each step. The backup's copy in the
/// data folder is removed whatever happens.
async fn run_move(
    server: ServerAddress,
    code: Secret,
    mut stage: Signal<Stage>,
) -> Result<(Vec<TemporaryPassword>, usize, bool), MessageId> {
    let data_folder =
        crate::data_folder::platform_data_folder().ok_or(messages::MOVE_SERVER_BACKUP_FAILED)?;
    stage.set(Stage::Working(messages::MOVE_SERVER_CHECKING));
    moving::check(&server, &code)
        .await
        .map_err(|problem| problem.message())?;
    stage.set(Stage::Working(messages::MOVE_SERVER_MAKING));
    let backup = make_backup().await?;
    stage.set(Stage::Working(messages::MOVE_SERVER_COPYING));
    let file = moving::moving_file(&data_folder);
    let sent = async {
        crate::files::download_backup_to(&backup.ticket, &file)
            .await
            .map_err(|error| {
                tracing::warn!(target: log_area::STANDALONE, error, "moving: couldn't copy the backup");
                messages::MOVE_SERVER_BACKUP_FAILED
            })?;
        stage.set(Stage::Working(messages::MOVE_SERVER_SENDING));
        moving::send(&server, &code, &file)
            .await
            .map_err(|problem| problem.message())
    }
    .await;
    if let Err(error) = std::fs::remove_file(&file) {
        tracing::warn!(target: log_area::STANDALONE, %error, "moving: couldn't remove the backup's copy");
    }
    let upload = sent?;
    stage.set(Stage::Working(messages::MOVE_SERVER_RESTORING));
    moving::restore(&server, &code, &upload)
        .await
        .map_err(|problem| problem.message())?;
    let (passwords, left_out) = moving::wait_restored(&server, &upload)
        .await
        .map_err(|problem| problem.message())?;
    let saved = moving::switch_to(&data_folder, &server)
        .map_err(|error| tracing::error!(target: log_area::STANDALONE, %error, "moving: couldn't save the server"))
        .is_ok();
    Ok((passwords, left_out, saved))
}

/// The move's dialog. `on_close` closes it (not offered while moving).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn MoveDialog(
    admin: bool,
    on_admin: EventHandler<()>,
    on_close: EventHandler<()>,
) -> Element {
    let mut address = use_signal(String::new);
    let mut code = use_signal(String::new);
    let mut stage = use_signal(|| Stage::Enter);
    let mut problem = use_signal(|| None::<MessageId>);
    let start = move |event: FormEvent| {
        event.prevent_default();
        let Ok(server) = ServerAddress::parse(address().trim()) else {
            problem.set(Some(messages::MOVE_SERVER_BAD_ADDRESS));
            return;
        };
        problem.set(None);
        let code = Secret::new(code().trim().to_owned());
        spawn(async move {
            match run_move(server, code, stage).await {
                Ok((passwords, left_out, saved)) => {
                    stage.set(Stage::Done(passwords, left_out, saved));
                }
                Err(message) => {
                    problem.set(Some(message));
                    stage.set(Stage::Enter);
                }
            }
        });
    };
    rsx! {
        div { class: "dialog-scrim",
            div { class: "dialog needs-server-zone", role: "dialog", "aria-modal": "true",
                h2 { class: "dialog-title", {tr(messages::MOVE_SERVER_TITLE)} }
                match stage() {
                    Stage::Enter if !admin => rsx! {
                        p { class: "dialog-text", {tr(messages::MOVE_SERVER_INTRO)} }
                        p { class: "muted-note", {tr(messages::MOVE_SERVER_NEEDS_ADMIN)} }
                        div { class: "form-buttons",
                            button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::ACTION_CANCEL)} }
                            button { class: "primary-button admin-button", r#type: "button", onclick: move |_| on_admin.call(()), {tr(messages::EXPORT_BACKUP_ADMIN)} }
                        }
                    },
                    Stage::Enter => rsx! {
                        form { onsubmit: start,
                            p { class: "dialog-text", {tr(messages::MOVE_SERVER_INTRO)} }
                            label { class: "field",
                                span { class: "field-label", {tr(messages::MOVE_SERVER_ADDRESS)} }
                                input { class: "field-input", r#type: "url", autocomplete: "off", spellcheck: "false", placeholder: "https://", value: address(), oninput: move |event| address.set(event.value()) }
                            }
                            label { class: "field",
                                span { class: "field-label", {tr(messages::MOVE_SERVER_CODE)} }
                                input { class: "field-input mono", r#type: "text", autocomplete: "off", spellcheck: "false", value: code(), oninput: move |event| code.set(event.value()) }
                            }
                            p { class: "muted-note", {tr(messages::MOVE_SERVER_STAYS)} }
                            if let Some(message) = problem() {
                                p { class: "form-error", role: "alert", {tr(message)} }
                            }
                            div { class: "form-buttons",
                                button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::ACTION_CANCEL)} }
                                button { class: "primary-button", r#type: "submit", disabled: address().trim().is_empty() || code().trim().is_empty(), {tr(messages::MOVE_SERVER_START)} }
                            }
                        }
                    },
                    Stage::Working(now) => rsx! {
                        p { class: "dialog-text", role: "status", {tr(now)} }
                        p { class: "muted-note", {tr(messages::MOVE_SERVER_KEEP_OPEN)} }
                    },
                    Stage::Done(passwords, left_out, saved) => rsx! {
                        p { class: "dialog-text", role: "status", {tr(messages::MOVE_SERVER_DONE)} }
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
                            p { class: "muted-note", {tr_with(messages::IMPORT_LEFT_OUT, &[("count", MessageArg::from(i64::try_from(left_out).unwrap_or(i64::MAX)))])} }
                        }
                        p { class: "muted-note", {tr(if saved { messages::MOVE_SERVER_REOPEN } else { messages::MOVE_SERVER_SAVE_FAILED })} }
                        div { class: "form-buttons",
                            button { class: "primary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::ACTION_CLOSE)} }
                        }
                    },
                }
            }
        }
    }
}

/// Settings → **This computer's records**: what's kept, and **Remove…** with the word typed.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn RemoveRecords() -> Element {
    let mut typed = use_signal(String::new);
    let mut confirming = use_signal(|| false);
    let mut outcome = use_signal(|| None::<MessageId>);
    let remove = move |_| {
        let said = match crate::data_folder::platform_data_folder()
            .map(|folder| moving::remove_records(&folder))
        {
            Some(Ok(())) => messages::REMOVE_RECORDS_DONE,
            Some(Err(moving::RemoveError::InUse)) => messages::REMOVE_RECORDS_IN_USE,
            Some(Err(moving::RemoveError::Io(error))) => {
                tracing::error!(target: log_area::STANDALONE, %error, "couldn't remove this computer's records");
                messages::REMOVE_RECORDS_FAILED
            }
            None => messages::REMOVE_RECORDS_FAILED,
        };
        outcome.set(Some(said));
        confirming.set(false);
        typed.set(String::new());
    };
    rsx! {
        p { class: "muted-note", {tr(messages::REMOVE_RECORDS_INTRO)} }
        if let Some(message) = outcome() {
            p { class: "muted-note", role: "status", {tr(message)} }
        }
        if confirming() {
            crate::ui::screens::TypeToConfirm { expected: REMOVE_WORD.to_owned(), value: typed, autofocus: true }
            div { class: "form-buttons",
                button { class: "secondary-button", r#type: "button", onclick: move |_| confirming.set(false), {tr(messages::ACTION_CANCEL)} }
                button { class: "danger-button", r#type: "button", disabled: typed().trim() != REMOVE_WORD, onclick: remove, {tr(messages::REMOVE_RECORDS_CONFIRM)} }
            }
        } else if outcome() != Some(messages::REMOVE_RECORDS_DONE) {
            div { class: "form-buttons",
                button { class: "secondary-button", r#type: "button", onclick: move |_| confirming.set(true), {tr(messages::REMOVE_RECORDS_START)} }
            }
        }
    }
}

/// Whether Settings offers This computer's records: the records are there and not in use.
#[must_use]
pub(crate) fn has_records_to_remove() -> bool {
    crate::data_folder::platform_data_folder()
        .is_some_and(|folder| moving::has_records_to_remove(&folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_that_can_t_be_made_says_why() {
        assert_eq!(
            backup_problem(&BackupOutcome::NotAllowed),
            messages::MOVE_SERVER_NEEDS_ADMIN
        );
        assert_eq!(
            backup_problem(&BackupOutcome::Failed),
            messages::MOVE_SERVER_BACKUP_FAILED
        );
    }
}
