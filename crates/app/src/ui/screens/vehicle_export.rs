//! The vehicle page's **⬇ Export ▾** menu (phaseplan-6.md 6c and 6f, #093): the vehicle's
//! whole file now, the spreadsheet files later.
//!
//! **Vehicle file (.zip)…** opens the export dialog (sketch part 2): Photos and documents (on),
//! Originals (off), Exact locations (off). The file is made by the server (or offline, from the
//! desktop's copy) and saved where the person says (`crate::save_file`).

use dioxus::prelude::*;
use domain::archive::ExportOptions;
use domain::asset::AssetId;
use domain::i18n::{MessageArg, MessageId, messages};
use domain::log_area;

use crate::files::{ExportFailure, VehicleFile};
use crate::save_file::Saved;
use crate::ui::{tr, tr_with};

/// Where the export dialog is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    /// Picking what goes in.
    Choosing,
    /// Making and saving the file.
    Busy,
    /// Done or not: what to say.
    Finished(Finish),
}

/// How an export ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Finish {
    /// Saved as `name`, with `left_out` files that weren't there.
    Saved { name: String, left_out: usize },
    /// The person closed the Save dialog: back to choosing.
    Cancelled,
    /// It wasn't made or saved.
    Failed(MessageId),
}

/// How making the file (and, if it was made, saving it) ended.
fn finish(made: Result<(VehicleFile, Saved), ExportFailure>) -> Finish {
    match made {
        Ok((file, saved)) => match saved {
            Saved::Saved => Finish::Saved {
                name: file.name,
                left_out: file.left_out,
            },
            Saved::Cancelled => Finish::Cancelled,
            Saved::Failed(error) => {
                tracing::warn!(target: log_area::UI, error, "couldn't save a vehicle's file");
                Finish::Failed(messages::EXPORT_SAVE_FAILED)
            }
        },
        Err(ExportFailure::NotAllowed) => Finish::Failed(messages::EXPORT_NOT_ALLOWED),
        Err(ExportFailure::NotFound) => Finish::Failed(messages::EXPORT_NOT_FOUND),
        Err(ExportFailure::Unavailable) => Finish::Failed(messages::EXPORT_UNAVAILABLE),
    }
}

/// **⬇ Export ▾** and the dialog it opens.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(super) fn ExportMenu(asset: AssetId, vehicle: String) -> Element {
    let mut open = use_signal(|| false);
    let mut dialog = use_signal(|| false);
    rsx! {
        div { class: "snooze",
            button {
                class: "secondary-button",
                "aria-expanded": open(),
                "aria-haspopup": "menu",
                onclick: move |_| open.set(!open()),
                {format!("⬇ {} ▾", tr(messages::EXPORT_MENU))}
            }
            if open() {
                div { class: "snooze-menu", role: "menu",
                    button {
                        class: "snooze-choice",
                        role: "menuitem",
                        onclick: move |_| {
                            open.set(false);
                            dialog.set(true);
                        },
                        {tr(messages::EXPORT_VEHICLE_FILE)}
                    }
                }
            }
        }
        if dialog() {
            ExportDialog { asset, vehicle, on_close: move |()| dialog.set(false) }
        }
    }
}

/// The export dialog (sketch part 2).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ExportDialog(asset: AssetId, vehicle: String, on_close: EventHandler<()>) -> Element {
    let mut options = use_signal(|| ExportOptions::VEHICLE);
    let mut stage = use_signal(|| Stage::Choosing);
    let export = move |_| {
        stage.set(Stage::Busy);
        spawn(async move {
            let made = match crate::data::export_vehicle(asset, options()).await {
                Ok(file) => {
                    let saved =
                        crate::save_file::save(&file.name, "application/zip", &file.bytes).await;
                    Ok((file, saved))
                }
                Err(failure) => Err(failure),
            };
            stage.set(match finish(made) {
                Finish::Cancelled => Stage::Choosing,
                ended @ (Finish::Saved { .. } | Finish::Failed(_)) => Stage::Finished(ended),
            });
        });
    };
    let busy = stage() == Stage::Busy;
    let option = |label: MessageId,
                  note: MessageId,
                  on: bool,
                  set: fn(&mut ExportOptions, bool)| {
        rsx! {
            label { class: "check",
                input {
                    r#type: "checkbox",
                    disabled: busy,
                    checked: on,
                    onchange: move |event: FormEvent| options.with_mut(|options| set(options, event.checked())),
                }
                span { {tr(label)} }
            }
            p { class: "muted-note", {tr(note)} }
        }
    };
    let current = options();
    rsx! {
        div { class: "dialog-scrim", onclick: move |_| if !busy { on_close.call(()) },
            div { class: "dialog", role: "dialog", "aria-modal": "true", onclick: move |event| event.stop_propagation(),
                h2 { class: "dialog-title",
                    {tr_with(messages::EXPORT_TITLE, &[("vehicle", MessageArg::from(vehicle.as_str()))])}
                }
                match stage() {
                    Stage::Finished(Finish::Saved { name, left_out }) => rsx! {
                        p { class: "dialog-text", role: "status",
                            {tr_with(messages::EXPORT_SAVED, &[("name", MessageArg::from(name.as_str()))])}
                        }
                        if left_out > 0 {
                            p { class: "muted-note",
                                {tr_with(messages::EXPORT_LEFT_OUT, &[("count", MessageArg::from(i64::try_from(left_out).unwrap_or(i64::MAX)))])}
                            }
                        }
                        p { class: "muted-note", {tr(messages::EXPORT_KEEP_SAFE)} }
                        div { class: "form-buttons",
                            button { class: "primary-button", r#type: "button", onclick: move |_| on_close.call(()),
                                {tr(messages::ACTION_CLOSE)}
                            }
                        }
                    },
                    Stage::Finished(Finish::Failed(problem)) => rsx! {
                        p { class: "form-error", role: "alert", {tr(problem)} }
                        div { class: "form-buttons",
                            button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()),
                                {tr(messages::ACTION_CLOSE)}
                            }
                            button { class: "primary-button", r#type: "button", onclick: move |_| stage.set(Stage::Choosing),
                                {tr(messages::EXPORT_ACTION)}
                            }
                        }
                    },
                    Stage::Choosing | Stage::Busy | Stage::Finished(Finish::Cancelled) => rsx! {
                        p { class: "dialog-text", {tr(messages::EXPORT_INTRO)} }
                        {option(messages::EXPORT_FILES, messages::EXPORT_FILES_NOTE, current.files, |options, on| options.files = on)}
                        {option(messages::EXPORT_ORIGINALS, messages::EXPORT_ORIGINALS_NOTE, current.originals, |options, on| options.originals = on)}
                        {option(messages::EXPORT_COORDINATES, messages::EXPORT_COORDINATES_NOTE, current.coordinates, |options, on| options.coordinates = on)}
                        if busy {
                            p { class: "muted-note", role: "status", {tr(messages::EXPORT_BUSY)} }
                        }
                        div { class: "form-buttons",
                            button { class: "secondary-button", r#type: "button", disabled: busy, onclick: move |_| on_close.call(()),
                                {tr(messages::ACTION_CANCEL)}
                            }
                            button { class: "primary-button", r#type: "button", disabled: busy, onclick: export,
                                {tr(messages::EXPORT_ACTION)}
                            }
                        }
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(left_out: usize) -> VehicleFile {
        VehicleFile {
            name: "Test truck 2026-12-10.zip".to_owned(),
            bytes: vec![1, 2, 3],
            left_out,
        }
    }

    #[test]
    fn a_saved_file_says_its_name_and_what_was_left_out() {
        assert_eq!(
            finish(Ok((file(2), Saved::Saved))),
            Finish::Saved {
                name: "Test truck 2026-12-10.zip".to_owned(),
                left_out: 2
            }
        );
    }

    #[test]
    fn closing_the_save_dialog_goes_back_to_choosing() {
        assert_eq!(finish(Ok((file(0), Saved::Cancelled))), Finish::Cancelled);
    }

    #[test]
    fn each_failure_has_its_own_message() {
        assert_eq!(
            finish(Ok((file(0), Saved::Failed("disk full".to_owned())))),
            Finish::Failed(messages::EXPORT_SAVE_FAILED)
        );
        for (failure, message) in [
            (ExportFailure::NotAllowed, messages::EXPORT_NOT_ALLOWED),
            (ExportFailure::NotFound, messages::EXPORT_NOT_FOUND),
            (ExportFailure::Unavailable, messages::EXPORT_UNAVAILABLE),
        ] {
            assert_eq!(finish(Err(failure)), Finish::Failed(message));
        }
    }

    #[test]
    fn the_dialog_starts_with_files_on_and_originals_and_locations_off() {
        assert_eq!(
            ExportOptions::VEHICLE,
            ExportOptions {
                files: true,
                originals: false,
                coordinates: false
            }
        );
    }
}
