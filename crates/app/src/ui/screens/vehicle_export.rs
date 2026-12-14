//! The vehicle page's **⬇ Export ▾** menu (phaseplan-6.md 6c and 6f, #093): the vehicle's
//! spreadsheets, for anyone who can see it, and its whole file, for those who may export it.
//!
//! **Fuel-ups**, **Jobs**, and **Costs by year** (`.csv`) are made on the device from the
//! vehicle's records (`domain::report::csv`), as its tabs and reports are, offline too on a
//! desktop with its copy, and saved where the person says.
//!
//! **Vehicle file (.zip)…** opens the export dialog (sketch part 2): Photos and documents (on),
//! Originals (off), Exact locations (off). The file is made by the server (or offline, from the
//! desktop's copy) and saved where the person says (`crate::save_file`).

use dioxus::prelude::*;
use domain::api::{AssetsOutcome, EventsOutcome, FuelOutcome};
use domain::archive::ExportOptions;
use domain::asset::AssetId;
use domain::i18n::{MessageArg, MessageId, messages};
use domain::log_area;
use domain::preferences::Preferences;
use domain::report::csv::{self as sheets, Sheet};

use crate::files::{ExportFailure, VehicleFile};
use crate::save_file::Saved;
use crate::ui::units::use_units;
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

/// A sheet's menu item.
const fn sheet_label(sheet: Sheet) -> MessageId {
    match sheet {
        Sheet::FuelUps => messages::EXPORT_FUEL_UPS,
        Sheet::Jobs => messages::EXPORT_JOBS,
        Sheet::Costs => messages::EXPORT_COSTS,
    }
}

/// Where a spreadsheet's making is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SheetState {
    /// Nothing yet, or the person closed the Save dialog.
    Idle,
    /// Making and saving it.
    Busy,
    /// Saved as this name.
    Saved(String),
    /// It wasn't made or saved.
    Failed(MessageId),
}

/// A sheet's file: its name and bytes, from the vehicle's records; `None` if they couldn't be
/// loaded.
async fn make_sheet(
    asset: AssetId,
    sheet: Sheet,
    vehicle: &str,
    units: &Preferences,
) -> Option<(String, Vec<u8>)> {
    let Ok(AssetsOutcome::Asset { view }) = crate::data::vehicle_page(asset).await else {
        return None;
    };
    let meters = view.meters;
    let Ok(EventsOutcome::Events { events }) = crate::data::vehicle_events(asset).await else {
        return None;
    };
    let csv = match sheet {
        Sheet::FuelUps => {
            // Without the figures, the economy column is left empty.
            let fuel = match crate::data::vehicle_fuel(asset).await {
                Ok(FuelOutcome::Fuel { view }) => Some(view.summary),
                _ => None,
            };
            sheets::fuel_ups(&events, &meters, fuel.as_ref(), units)
        }
        Sheet::Jobs => sheets::jobs(&events, &meters, units),
        Sheet::Costs => sheets::costs(
            &domain::report::vehicle_costs(&events, &meters, units.currency),
            units,
        ),
    };
    let zone = crate::ui::device_zone().await;
    let now = domain::time::Clock::now(&crate::logging::SystemClock);
    let date = domain::dates::today(now, &zone).unwrap_or_default();
    Some((sheets::file_name(vehicle, sheet, &date), csv.into_bytes()))
}

/// How making and saving a sheet ended.
fn sheet_finish(made: Option<(String, Saved)>) -> SheetState {
    match made {
        None => SheetState::Failed(messages::EXPORT_SHEET_UNAVAILABLE),
        Some((name, Saved::Saved)) => SheetState::Saved(name),
        Some((_, Saved::Cancelled)) => SheetState::Idle,
        Some((_, Saved::Failed(error))) => {
            tracing::warn!(target: log_area::UI, error, "couldn't save a spreadsheet");
            SheetState::Failed(messages::EXPORT_SAVE_FAILED)
        }
    }
}

/// **⬇ Export ▾**: the spreadsheets, and the vehicle's file (with the dialog it opens) if
/// `may_export`.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(super) fn ExportMenu(asset: AssetId, vehicle: String, may_export: bool) -> Element {
    let units = use_units();
    let mut open = use_signal(|| false);
    let mut dialog = use_signal(|| false);
    let mut state = use_signal(|| SheetState::Idle);
    let name = vehicle.clone();
    let save_sheet = use_callback(move |sheet: Sheet| {
        open.set(false);
        state.set(SheetState::Busy);
        let name = name.clone();
        spawn(async move {
            let units = units();
            let made = match make_sheet(asset, sheet, &name, &units).await {
                Some((file, bytes)) => {
                    let saved = crate::save_file::save(&file, "text/csv", &bytes).await;
                    Some((file, saved))
                }
                None => None,
            };
            state.set(sheet_finish(made));
        });
    });
    let busy = state() == SheetState::Busy;
    rsx! {
        div { class: "snooze",
            button {
                class: "secondary-button",
                disabled: busy,
                "aria-expanded": open(),
                "aria-haspopup": "menu",
                onclick: move |_| open.set(!open()),
                {format!("⬇ {} ▾", tr(messages::EXPORT_MENU))}
            }
            if open() {
                div { class: "snooze-menu", role: "menu",
                    for sheet in Sheet::ALL {
                        button {
                            key: "{sheet_label(sheet).as_str()}",
                            class: "snooze-choice",
                            role: "menuitem",
                            onclick: move |_| save_sheet.call(sheet),
                            {tr(sheet_label(sheet))}
                        }
                    }
                    if may_export {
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
        }
        match state() {
            SheetState::Idle => rsx! {},
            SheetState::Busy => rsx! {
                p { class: "muted-note", role: "status", {tr(messages::EXPORT_SHEET_BUSY)} }
            },
            SheetState::Saved(saved) => rsx! {
                p { class: "muted-note", role: "status",
                    {tr_with(messages::EXPORT_SAVED, &[("name", MessageArg::from(saved.as_str()))])}
                }
            },
            SheetState::Failed(problem) => rsx! {
                p { class: "form-error", role: "alert", {tr(problem)} }
            },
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
    fn a_spreadsheet_says_where_it_went_or_why_not() {
        assert_eq!(
            sheet_finish(Some((
                "Test truck jobs 2026-12-13.csv".to_owned(),
                Saved::Saved
            ))),
            SheetState::Saved("Test truck jobs 2026-12-13.csv".to_owned())
        );
        assert_eq!(
            sheet_finish(Some((String::new(), Saved::Cancelled))),
            SheetState::Idle
        );
        assert_eq!(
            sheet_finish(Some((String::new(), Saved::Failed("disk full".to_owned())))),
            SheetState::Failed(messages::EXPORT_SAVE_FAILED)
        );
        assert_eq!(
            sheet_finish(None),
            SheetState::Failed(messages::EXPORT_SHEET_UNAVAILABLE)
        );
    }

    #[test]
    fn every_sheet_has_its_own_menu_item() {
        let labels: std::collections::HashSet<_> = Sheet::ALL.map(sheet_label).into();
        assert_eq!(labels.len(), Sheet::ALL.len());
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
