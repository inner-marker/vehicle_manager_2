//! The signed-in user's controls in the shell (option A of
//! `docs/ui-sketches/p2m2-mode-options.svg`, decision #040):
//!
//! - the **mode chip** (`Driver ▾`): switch between the modes the user's roles allow;
//!   Admin asks for the password in a dialog first;
//! - the **account chip** (`Jordan ▾`): change password, sign out;
//! - the **Admin banner**: an orange strip with **Leave** while in Admin mode (with the
//!   orange chip, the only Admin-mode signal; no sidebar edge, decision #046).
//!
//! The server decides; after every change the app asks it again (`auth::refresh`).

use dioxus::prelude::*;
use domain::access::ActiveMode;
use domain::api::SwitchModeOutcome;
use domain::help::Info;
use domain::i18n::{MessageArg, MessageId, messages};
use domain::log_area;

use super::auth::{AuthState, refresh, use_auth};
use super::screens::{ChangePasswordForm, problem_from_error};
use super::{tr, tr_with};
use crate::api;

/// Whether Export backup… is open (the account menu and the backup reminder's button open it;
/// phaseplan-6.md 7e).
pub(crate) static EXPORT_BACKUP_OPEN: GlobalSignal<bool> = Signal::global(|| false);

/// Whether Move to a server… is open (phaseplan-6.md 7f).
static MOVE_OPEN: GlobalSignal<bool> = Signal::global(|| false);

/// Whether this app uses this computer's own server (standalone, #094).
fn this_computer_only() -> bool {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        crate::standalone::in_use()
    }
    #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
    {
        false
    }
}

/// The label of a mode.
const fn mode_label(mode: ActiveMode) -> MessageId {
    match mode {
        ActiveMode::Driver => messages::MODE_DRIVER,
        ActiveMode::Maintainer => messages::MODE_MAINTAINER,
        ActiveMode::Admin => messages::MODE_ADMIN,
    }
}

/// Asks the server to switch mode, then refreshes the session. Returns the error to show,
/// if any (only Admin's password can be wrong).
pub(super) async fn switch(mode: ActiveMode, password: Option<String>) -> Option<String> {
    match api::switch_mode(mode, password.map(domain::secret::Secret::new)).await {
        Ok(SwitchModeOutcome::Switched { mode }) => {
            tracing::info!(target: log_area::AUTH, ?mode, "mode switched");
            None
        }
        Ok(SwitchModeOutcome::WrongPassword) => Some(tr(messages::WRONG_PASSWORD)),
        Ok(SwitchModeOutcome::WrongPin) => Some(tr(messages::WRONG_PIN)),
        Ok(SwitchModeOutcome::TooManyAttempts {
            retry_after_seconds,
        }) => Some(super::screens::too_many_attempts(retry_after_seconds)),
        Ok(SwitchModeOutcome::NotAllowed | SwitchModeOutcome::Unavailable) => {
            Some(tr(messages::SOMETHING_WENT_WRONG))
        }
        Ok(SwitchModeOutcome::NotSignedIn) => Some(tr(messages::API_ERROR_MISSING_CREDENTIAL)),
        Err(error) => Some(tr(problem_from_error(&error).message())),
    }
}

/// Signs out: tells the server, forgets the desktop token and its pairing (#073), and refreshes
/// the session (which shows sign-in). Used by the account chip and the idle watcher.
pub(super) async fn sign_out(state: Signal<AuthState>) {
    if let Err(error) = api::sign_out().await {
        tracing::warn!(target: log_area::AUTH, %error, "sign-out request failed; forgetting the session anyway");
    }
    crate::pairing::forget();
    refresh(state).await;
}

/// The mode chip and its menu, plus the Admin password dialog.
// rsx! expands event handlers to fully qualified `dioxus_elements::events::on*` calls,
// and the prelude glob also imports those functions, so rustc flags the macro's own
// paths. Not fixable in our code (explicit imports would depend on Dioxus internals).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn ModeChip() -> Element {
    let state = use_auth();
    let mut menu_open = use_signal(|| false);
    let mut admin_dialog = use_signal(|| false);
    let AuthState::SignedIn(session) = state() else {
        return rsx! {};
    };
    if session.available_modes.is_empty() {
        // A Viewer-only user works read-only: nothing to switch.
        return rsx! {
            span { class: "chip chip-static", {tr(messages::MODE_READ_ONLY)} }
        };
    }
    let current = session.mode;
    let chip_class = if current == ActiveMode::Admin {
        "chip chip-admin"
    } else {
        "chip"
    };

    rsx! {
        div { class: "chip-anchor",
            button {
                class: chip_class,
                "aria-label": tr(messages::MODE_MENU_LABEL),
                "aria-expanded": menu_open(),
                onclick: move |_| menu_open.toggle(),
                {tr(mode_label(current))}
                span { class: "chip-caret", "▾" }
            }
            super::screens::InfoButton { info: Info::Modes }
            if menu_open() {
                div { class: "menu-scrim", onclick: move |_| menu_open.set(false) }
                div { class: "chip-menu", role: "menu",
                    for mode in session.available_modes {
                        button {
                            key: "{mode:?}",
                            class: if mode == current { "menu-item checked" } else { "menu-item" },
                            role: "menuitemradio",
                            "aria-checked": mode == current,
                            onclick: move |_| {
                                menu_open.set(false);
                                if mode == current {
                                    return;
                                }
                                if mode == ActiveMode::Admin {
                                    admin_dialog.set(true);
                                } else {
                                    spawn(async move {
                                        let _ = switch(mode, None).await;
                                        refresh(state).await;
                                    });
                                }
                            },
                            span { class: "menu-check", if mode == current { "✓" } }
                            span { {tr(mode_label(mode))} }
                            if mode == ActiveMode::Admin && current != ActiveMode::Admin {
                                span { class: "menu-hint", "🔒 " {tr(messages::MODE_NEEDS_PASSWORD)} }
                            }
                        }
                    }
                }
            }
            if admin_dialog() {
                AdminDialog { on_close: move |()| admin_dialog.set(false) }
            }
        }
    }
}

/// A message about Admin mode's idle limit, with its minutes (15, or the test timers').
fn admin_minutes_text(message: MessageId, state: &AuthState) -> String {
    let timers = match state {
        AuthState::SignedIn(session) => session.timers,
        AuthState::Loading
        | AuthState::NeedsSetup
        | AuthState::SignedOut
        | AuthState::Unreachable(_) => domain::timers::Timers::NORMAL,
    };
    let minutes = timers.admin_idle_millis() / 60_000;
    tr_with(message, &[("minutes", MessageArg::from(minutes))])
}

/// "Enter Admin mode": the password again.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn AdminDialog(on_close: EventHandler<()>) -> Element {
    let state = use_auth();
    let mut password = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    // A PIN instead of the password, if the person chose one (phaseplan-6.md 4e).
    let has_pin = use_resource(|| async {
        matches!(
            api::admin_pin_status().await,
            Ok(domain::api::AdminPinOutcome::Status { has_pin: true })
        )
    });
    let pin = has_pin.read().unwrap_or(false);

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        spawn(async move {
            let problem = switch(ActiveMode::Admin, Some(password())).await;
            busy.set(false);
            password.set(String::new());
            match problem {
                None => {
                    refresh(state).await;
                    on_close.call(());
                }
                Some(message) => error.set(Some(message)),
            }
        });
    };

    rsx! {
        div { class: "dialog-scrim",
            form { class: "dialog", role: "dialog", "aria-modal": "true", onsubmit: submit,
                h2 { class: "dialog-title", {tr(messages::ADMIN_DIALOG_TITLE)} }
                p { class: "dialog-text", {admin_minutes_text(if pin { messages::ADMIN_DIALOG_TEXT_PIN } else { messages::ADMIN_DIALOG_TEXT }, &state())} }
                label { class: "field",
                    span { class: "field-label", {tr(if pin { messages::FIELD_PIN } else { messages::FIELD_PASSWORD })} }
                    input {
                        class: "field-input",
                        r#type: "password",
                        autocomplete: if pin { "off" } else { "current-password" },
                        inputmode: if pin { "numeric" } else { "text" },
                        autofocus: true,
                        value: password(),
                        oninput: move |event| password.set(event.value()),
                    }
                }
                if let Some(message) = error() {
                    p { class: "form-error", role: "alert", {message} }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()),
                        {tr(messages::ACTION_CANCEL)}
                    }
                    button { class: "primary-button admin-button", r#type: "submit", disabled: busy(),
                        {tr(messages::ADMIN_DIALOG_CONFIRM)}
                    }
                }
            }
        }
    }
}

/// The account chip: the user's name; change password; Lock now (a desktop with a PIN); sign out.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn AccountChip() -> Element {
    let state = use_auth();
    let mut menu_open = use_signal(|| false);
    // Lock now shows on a desktop with a PIN; checked as the menu opens (it reads the keychain).
    let mut can_lock = use_signal(|| false);
    let mut password_dialog = use_signal(|| false);
    // Whether the household lets people change their own names (#091), read as the menu opens.
    let mut own_names = use_signal(|| false);
    let mut rename_dialog = use_signal(|| false);
    let mut pin_dialog = use_signal(|| false);
    // The person's own email address (phaseplan-6.md 4h), read as its dialog opens.
    let mut email_dialog = use_signal(|| None::<String>);
    // Changes on this computer not yet sent: signing out asks first (phaseplan-3.md 5e, 3B).
    let mut unsent_check = use_signal(|| false);
    let AuthState::SignedIn(session) = state() else {
        return rsx! {};
    };
    // The full name on wide screens; just its first letter on phones (CSS chooses).
    let initial: String = session.display_name.chars().take(1).collect();

    let sign_out_now = move |_| {
        menu_open.set(false);
        if crate::ui::outbox::unsent_count() > 0 {
            unsent_check.set(true);
            return;
        }
        spawn(sign_out(state));
    };

    rsx! {
        div { class: "chip-anchor",
            button {
                class: "chip",
                "aria-label": tr(messages::ACCOUNT_MENU_LABEL),
                "aria-expanded": menu_open(),
                onclick: move |_| {
                    if !menu_open() {
                        can_lock.set(super::lock::has_lock());
                        spawn(async move {
                            if let Ok(domain::api::PreferencesOutcome::Preferences { view }) =
                                crate::data::get_preferences().await
                            {
                                own_names.set(view.effective.own_names);
                            }
                        });
                    }
                    menu_open.toggle();
                },
                span { class: "chip-name-full", {session.display_name.clone()} }
                span { class: "chip-name-short", {initial} }
                span { class: "chip-caret", "▾" }
            }
            if menu_open() {
                div { class: "menu-scrim", onclick: move |_| menu_open.set(false) }
                div { class: "chip-menu", role: "menu",
                    p { class: "menu-heading", "{session.display_name} ({session.username.as_str()})" }
                    button {
                        class: "menu-item",
                        role: "menuitem",
                        onclick: move |_| {
                            menu_open.set(false);
                            password_dialog.set(true);
                        },
                        span { class: "menu-check" }
                        span { {tr(messages::ACCOUNT_CHANGE_PASSWORD)} }
                    }
                    if own_names() {
                        button {
                            class: "menu-item",
                            role: "menuitem",
                            onclick: move |_| {
                                menu_open.set(false);
                                rename_dialog.set(true);
                            },
                            span { class: "menu-check" }
                            span { {tr(messages::ACCOUNT_RENAME)} }
                        }
                    }
                    button {
                        class: "menu-item",
                        role: "menuitem",
                        onclick: move |_| {
                            menu_open.set(false);
                            spawn(async move {
                                let address = match crate::api::email_address(None).await {
                                    Ok(domain::api::EmailAddressOutcome::Current { address }) => address,
                                    _ => None,
                                };
                                email_dialog.set(Some(address.unwrap_or_default()));
                            });
                        },
                        span { class: "menu-check" }
                        span { {tr(messages::ACCOUNT_EMAIL)} }
                    }
                    if session.available_modes.contains(&ActiveMode::Admin) {
                        button {
                            class: "menu-item",
                            role: "menuitem",
                            onclick: move |_| {
                                menu_open.set(false);
                                pin_dialog.set(true);
                            },
                            span { class: "menu-check" }
                            span { {tr(messages::ACCOUNT_ADMIN_PIN)} }
                        }
                    }
                    if can_lock() {
                        button {
                            class: "menu-item",
                            role: "menuitem",
                            onclick: move |_| {
                                menu_open.set(false);
                                super::lock::lock_now();
                            },
                            span { class: "menu-check", "🔒" }
                            span { {tr(messages::LOCK_NOW)} }
                        }
                    }
                    if this_computer_only() && session.available_modes.contains(&ActiveMode::Admin) {
                        button {
                            class: "menu-item",
                            role: "menuitem",
                            onclick: move |_| {
                                menu_open.set(false);
                                *EXPORT_BACKUP_OPEN.write() = true;
                            },
                            span { class: "menu-check" }
                            span { {tr(messages::EXPORT_BACKUP_MENU)} }
                        }
                        button {
                            class: "menu-item",
                            role: "menuitem",
                            onclick: move |_| {
                                menu_open.set(false);
                                *MOVE_OPEN.write() = true;
                            },
                            span { class: "menu-check" }
                            span { {tr(messages::MOVE_SERVER_MENU)} }
                        }
                    }
                    button { class: "menu-item", role: "menuitem", onclick: sign_out_now,
                        span { class: "menu-check" }
                        span { {tr(messages::ACCOUNT_SIGN_OUT)} }
                    }
                }
            }
            if password_dialog() {
                div { class: "dialog-scrim",
                    // A password is the server's: off while offline.
                    div { class: "dialog needs-server-zone", role: "dialog", "aria-modal": "true",
                        h2 { class: "dialog-title", {tr(messages::PASSWORD_DIALOG_TITLE)} }
                        ChangePasswordForm {
                            on_done: move |()| {
                                password_dialog.set(false);
                                spawn(refresh(state));
                            },
                            on_cancel: move |()| password_dialog.set(false),
                        }
                    }
                }
            }
            if rename_dialog() {
                div { class: "dialog-scrim",
                    // Names are the server's: off while offline.
                    div { class: "dialog needs-server-zone", role: "dialog", "aria-modal": "true",
                        crate::ui::screens::RenameForm {
                            user: None,
                            username: session.username.as_str().to_owned(),
                            display_name: session.display_name.clone(),
                            on_close: move |()| rename_dialog.set(false),
                            on_done: move |()| {
                                rename_dialog.set(false);
                                spawn(refresh(state));
                            },
                        }
                    }
                }
            }
            if pin_dialog() {
                AdminPinDialog { on_close: move |()| pin_dialog.set(false) }
            }
            if let Some(address) = email_dialog() {
                div { class: "dialog-scrim",
                    // Addresses are the server's: off while offline.
                    div { class: "dialog needs-server-zone", role: "dialog", "aria-modal": "true",
                        crate::ui::screens::EmailForm {
                            user: None,
                            address,
                            on_close: move |()| email_dialog.set(None),
                            on_done: move |()| email_dialog.set(None),
                        }
                    }
                }
            }
            if EXPORT_BACKUP_OPEN() {
                ExportBackupDialog {}
            }
            if MOVE_OPEN() {
                MoveToServer {}
            }
            if unsent_check() {
                crate::ui::outbox::SignOutCheck {
                    on_cancel: move |()| unsent_check.set(false),
                    on_sign_out: move |()| {
                        unsent_check.set(false);
                        spawn(sign_out(state));
                    },
                }
            }
        }
    }
}

/// **Export backup…** on this computer only (phaseplan-6.md 7e, sketch 3A): 6e's household
/// backup, made and saved with the Save dialog. Admin mode first, as on Manage → Backup and
/// import.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ExportBackupDialog() -> Element {
    let state = use_auth();
    let mut admin_dialog = use_signal(|| false);
    let admin =
        matches!(&*state.read(), AuthState::SignedIn(session) if session.mode == ActiveMode::Admin);
    rsx! {
        div { class: "dialog-scrim",
            // Made by the server: off while it can't be reached.
            div { class: "dialog needs-server-zone", role: "dialog", "aria-modal": "true",
                h2 { class: "dialog-title", {tr(messages::EXPORT_BACKUP_TITLE)} }
                div { class: "with-info",
                    p { class: "dialog-text", {tr(messages::EXPORT_BACKUP_INTRO)} }
                    super::screens::InfoButton { info: Info::ExportBackup }
                }
                if admin {
                    crate::ui::screens::DownloadBackup { in_dialog: true }
                } else {
                    p { class: "muted-note", {tr(messages::EXPORT_BACKUP_NEEDS_ADMIN)} }
                    div { class: "form-buttons",
                        button { class: "primary-button admin-button", r#type: "button", onclick: move |_| admin_dialog.set(true),
                            {tr(messages::EXPORT_BACKUP_ADMIN)}
                        }
                    }
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| *EXPORT_BACKUP_OPEN.write() = false,
                        {tr(messages::ACTION_CLOSE)}
                    }
                }
            }
        }
        if admin_dialog() {
            AdminDialog { on_close: move |()| admin_dialog.set(false) }
        }
    }
}

/// **Move to a server…** (phaseplan-6.md 7f): the dialog, with the Admin dialog it may ask
/// for first. A desktop's only.
#[component]
fn MoveToServer() -> Element {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        let state = use_auth();
        let mut admin_dialog = use_signal(|| false);
        let admin = matches!(&*state.read(), AuthState::SignedIn(session) if session.mode == ActiveMode::Admin);
        rsx! {
            super::move_server::MoveDialog {
                admin,
                on_admin: move |()| admin_dialog.set(true),
                on_close: move |()| *MOVE_OPEN.write() = false,
            }
            if admin_dialog() {
                AdminDialog { on_close: move |()| admin_dialog.set(false) }
            }
        }
    }
    #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
    {
        rsx! {}
    }
}

/// "How you enter Admin mode": the password (the default) or a PIN of 6 to 12 digits, confirmed
/// with the password (sub-plan 04 §4.2; phaseplan-6.md 4e). The server's: off while offline.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn AdminPinDialog(on_close: EventHandler<()>) -> Element {
    let mut use_pin = use_signal(|| false);
    let mut pin = use_signal(String::new);
    let mut repeat = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut message = use_signal(|| None::<Result<(), String>>);
    let mut busy = use_signal(|| false);
    // Starts at the person's current choice.
    let _current = use_resource(move || async move {
        if let Ok(domain::api::AdminPinOutcome::Status { has_pin }) = api::admin_pin_status().await
        {
            use_pin.set(has_pin);
        }
    });
    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        let chosen = if use_pin() { Some(pin()) } else { None };
        if let Some(chosen) = &chosen
            && *chosen != repeat()
        {
            message.set(Some(Err(tr(messages::ADMIN_PIN_MISMATCH))));
            return;
        }
        busy.set(true);
        spawn(async move {
            let answer = api::set_admin_pin(
                domain::secret::Secret::new(password()),
                chosen.map(domain::secret::Secret::new),
            )
            .await;
            busy.set(false);
            password.set(String::new());
            message.set(Some(match answer {
                Ok(domain::api::AdminPinOutcome::Done) => {
                    pin.set(String::new());
                    repeat.set(String::new());
                    Ok(())
                }
                Ok(domain::api::AdminPinOutcome::WrongPassword) => {
                    Err(tr(messages::WRONG_PASSWORD))
                }
                Ok(domain::api::AdminPinOutcome::Invalid { reason }) => Err(tr(reason.message())),
                Ok(_) => Err(tr(messages::SOMETHING_WENT_WRONG)),
                Err(error) => Err(tr(problem_from_error(&error).message())),
            }));
        });
    };
    rsx! {
        div { class: "dialog-scrim",
            form { class: "dialog needs-server-zone", role: "dialog", "aria-modal": "true", onsubmit: submit,
                h2 { class: "dialog-title", {tr(messages::ADMIN_PIN_TITLE)} }
                p { class: "dialog-text", {tr(messages::ADMIN_PIN_NOTE)} }
                label { class: "check",
                    input { r#type: "radio", name: "admin-way", checked: !use_pin(), onchange: move |_| use_pin.set(false) }
                    span { {tr(messages::ADMIN_PIN_USE_PASSWORD)} }
                }
                label { class: "check",
                    input { r#type: "radio", name: "admin-way", checked: use_pin(), onchange: move |_| use_pin.set(true) }
                    span { {tr(messages::ADMIN_PIN_USE_PIN)} }
                }
                if use_pin() {
                    label { class: "field",
                        span { class: "field-label", {tr(messages::ADMIN_PIN_NEW)} }
                        input { class: "field-input", r#type: "password", inputmode: "numeric", autocomplete: "off", value: pin(), oninput: move |event| pin.set(event.value()) }
                    }
                    label { class: "field",
                        span { class: "field-label", {tr(messages::ADMIN_PIN_REPEAT)} }
                        input { class: "field-input", r#type: "password", inputmode: "numeric", autocomplete: "off", value: repeat(), oninput: move |event| repeat.set(event.value()) }
                    }
                }
                label { class: "field",
                    span { class: "field-label", {tr(messages::ADMIN_PIN_CONFIRM_PASSWORD)} }
                    input { class: "field-input", r#type: "password", autocomplete: "current-password", value: password(), oninput: move |event| password.set(event.value()) }
                }
                match message() {
                    Some(Ok(())) => rsx! { p { class: "muted-note", role: "status", {tr(messages::ADMIN_PIN_SAVED)} } },
                    Some(Err(text)) => rsx! { p { class: "form-error", role: "alert", {text} } },
                    None => rsx! {},
                }
                div { class: "form-buttons",
                    button { class: "secondary-button", r#type: "button", onclick: move |_| on_close.call(()), {tr(messages::ACTION_CLOSE)} }
                    button { class: "primary-button", r#type: "submit", disabled: busy(), {tr(messages::ACTION_SAVE)} }
                }
            }
        }
    }
}

/// The orange strip under the top bar in Admin mode, with **Leave**.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn AdminBanner() -> Element {
    let state = use_auth();
    let AuthState::SignedIn(session) = state() else {
        return rsx! {};
    };
    if session.mode != ActiveMode::Admin {
        return rsx! {};
    }
    rsx! {
        div { class: "admin-banner", role: "status",
            strong { class: "admin-banner-label", {tr(messages::ADMIN_BANNER_LABEL)} }
            span { class: "admin-banner-text", {admin_minutes_text(messages::ADMIN_BANNER_TEXT, &state())} }
            // Phones show this one line instead.
            span { class: "admin-banner-short", {admin_minutes_text(messages::ADMIN_BANNER_SHORT, &state())} }
            button {
                class: "admin-banner-leave",
                onclick: move |_| {
                    spawn(async move {
                        let _ = switch(ActiveMode::Driver, None).await;
                        refresh(state).await;
                    });
                },
                {tr(messages::ADMIN_BANNER_LEAVE)}
            }
        }
    }
}
