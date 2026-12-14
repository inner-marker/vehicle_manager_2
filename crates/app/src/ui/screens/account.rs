//! Sign-in, first-Admin setup, and changing a password: the screens before the app, in the
//! chosen card layout (`docs/ui-sketches/p2m2-sign-in-chosen.svg`, decision #040).
//!
//! Every action is a server function called from an event handler, never during server
//! rendering (`crate::api`). The forms submit with Enter as well as the button.

use dioxus::prelude::*;
use domain::api::{
    ChangePasswordOutcome, CheckSetupCodeOutcome, RecoveryOutcome, SessionInfo, SetupOutcome,
    SignInOutcome,
};
use domain::i18n::{MessageArg, MessageId, messages};
use domain::log_area;
use domain::secret::Secret;

use crate::api;
use crate::client;
use crate::ui::auth::{AuthState, refresh, use_auth};
use crate::ui::idle::SignedOutNotice;
use crate::ui::screens::problem_from_error;
use crate::ui::{tr, tr_with};

/// "Too many attempts. Try again in N minutes.", rounding up so it never says 0.
pub(crate) fn too_many_attempts(retry_after_seconds: i64) -> String {
    let minutes = (retry_after_seconds + 59) / 60;
    tr_with(
        messages::TOO_MANY_ATTEMPTS,
        &[("minutes", MessageArg::from(minutes.max(1)))],
    )
}

/// The message for a server function that failed outright (unreachable, refused).
fn transport_error(error: &ServerFnError) -> String {
    tr(problem_from_error(error).message())
}

// --- Shared pieces -----------------------------------------------------------------------

/// A labelled input. `autocomplete` helps password managers (`username`, `current-password`,
/// `new-password`, or `off`).
// rsx! expands event handlers to fully qualified `dioxus_elements::events::on*` calls,
// and the prelude glob also imports those functions, so rustc flags the macro's own
// paths. Not fixable in our code (explicit imports would depend on Dioxus internals).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn Field(
    label: MessageId,
    value: Signal<String>,
    /// A label already in words (e.g. from a profile file), used instead of `label`.
    #[props(default)]
    label_text: Option<String>,
    #[props(default = "text")] kind: &'static str,
    #[props(default = "off")] autocomplete: &'static str,
    #[props(default)] mono: bool,
    #[props(default)] autofocus: bool,
    /// A duration: typed as digits on a number pad, with its `:` put in as they're typed
    /// (number pads have none), and "HH:MM" as the hint.
    #[props(default)]
    duration: bool,
) -> Element {
    let mut value = value;
    rsx! {
        label { class: "field",
            span { class: "field-label", {label_text.unwrap_or_else(|| tr(label))} }
            input {
                class: if mono { "field-input mono" } else { "field-input" },
                r#type: kind,
                autocomplete,
                autofocus,
                spellcheck: "false",
                inputmode: duration.then_some("numeric"),
                placeholder: duration.then_some("HH:MM"),
                value: value(),
                oninput: move |event| {
                    let typed = event.value();
                    value.set(if duration { domain::quantity::duration_as_typed(&typed) } else { typed });
                },
            }
        }
    }
}

/// Type-to-confirm (phaseplan-6.md 1c, `p6m1-settings-options.svg` part 4): "To confirm, type:",
/// then the exact text in a monospace, highlighted chip (spaces and case shown as they are),
/// then the box to type it in. The chip is inside the label, so it's read out with the box.
// rsx! expands event handlers to fully qualified `dioxus_elements::events::on*` calls,
// and the prelude glob also imports those functions, so rustc flags the macro's own
// paths. Not fixable in our code (explicit imports would depend on Dioxus internals).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn TypeToConfirm(
    expected: String,
    value: Signal<String>,
    #[props(default)] autofocus: bool,
) -> Element {
    let mut value = value;
    rsx! {
        label { class: "field",
            span { class: "field-label", {tr(messages::CONFIRM_TYPE)} }
            code { class: "confirm-text", {expected} }
            input {
                class: "field-input mono",
                r#type: "text",
                autocomplete: "off",
                autocapitalize: "off",
                autofocus,
                spellcheck: "false",
                value: value(),
                oninput: move |event| value.set(event.value()),
            }
        }
    }
}

/// A form error, above the button.
#[component]
pub(crate) fn FormError(message: Option<String>) -> Element {
    rsx! {
        if let Some(message) = message {
            p { class: "form-error", role: "alert", {message} }
        }
    }
}

/// The plain page with one centred card.
#[component]
fn AuthCard(children: Element) -> Element {
    rsx! {
        div { class: "auth-page",
            div { class: "auth-card",
                crate::ui::auth::InstanceTag {}
                // A restore's temporary passwords, still shown after it signed this device out.
                crate::ui::screens::RestoredNotice {}
                {children}
            }
        }
    }
}

// --- Sign in -----------------------------------------------------------------------------

/// Where the sign-in card is: signing in, asking for recovery, entering a recovery code, or
/// choosing a new password from an emailed link.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SignInStage {
    SignIn,
    Forgot,
    /// `email`: the server sends reset links, so one may be on its way.
    Recover {
        username: String,
        email: bool,
    },
    /// From an emailed link: a reset (phaseplan-6.md 4h), or a new person's (`new_user`, 4i).
    Reset {
        token: String,
        new_user: bool,
    },
}

/// Takes an emailed link's kind and token from the address (`…/#reset=<token>` or
/// `…/#welcome=<token>`) as `reset:<token>` or `welcome:<token>`, and removes it from the
/// address bar and history, so it isn't left behind. The token is after `#`, so it never
/// reached the server or a proxy's log.
const TAKE_LINK_TOKEN: &str = r"
const hash = window.location.hash || '';
const found = hash.match(/^#(reset|welcome)=([A-Za-z0-9]+)$/);
if (!found) { return ''; }
history.replaceState(null, '', window.location.pathname + window.location.search);
return found[1] + ':' + found[2];
";

/// The token from an emailed link in the address, and whether it's a new person's, if the
/// page was opened from one.
async fn link_token() -> Option<(String, bool)> {
    let answer = document::eval(TAKE_LINK_TOKEN)
        .join::<String>()
        .await
        .ok()?;
    let (kind, token) = answer.split_once(':')?;
    Some((token.to_owned(), kind == "welcome"))
}

/// The sign-in screen, and password recovery (`docs/ui-sketches/p2m2-recovery.svg`, #047).
#[component]
pub(crate) fn SignIn() -> Element {
    let mut stage = use_signal(|| SignInStage::SignIn);
    // Opened from an emailed reset link: straight to choosing the new password.
    use_effect(move || {
        spawn(async move {
            if let Some((token, new_user)) = link_token().await {
                stage.set(SignInStage::Reset { token, new_user });
            }
        });
    });
    rsx! {
        match stage() {
            SignInStage::SignIn => rsx! { SignInForm { on_forgot: move |()| stage.set(SignInStage::Forgot) } },
            SignInStage::Forgot => rsx! {
                ForgotPassword {
                    on_asked: move |(username, email)| stage.set(SignInStage::Recover { username, email }),
                    on_back: move |()| stage.set(SignInStage::SignIn),
                }
            },
            SignInStage::Recover { username, email } => rsx! {
                RecoverWithCode { username, email, on_back: move |()| stage.set(SignInStage::SignIn) }
            },
            SignInStage::Reset { token, new_user } => rsx! {
                ResetWithLink { token, new_user, on_back: move |()| stage.set(SignInStage::SignIn) }
            },
        }
    }
}

/// "Forgot your password?": the username (or, when the server sends reset links, an email
/// address). Everyone then gets the same answer.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ForgotPassword(on_asked: EventHandler<(String, bool)>, on_back: EventHandler<()>) -> Element {
    let by_email = crate::ui::auth::EMAIL_RESET();
    let username = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        spawn(async move {
            // The answer is the same whatever happens, so failures aren't shown either.
            let email = match api::request_recovery(username()).await {
                Ok(asked) => asked.email,
                Err(error) => {
                    tracing::debug!(target: log_area::AUTH, %error, "recovery request failed");
                    by_email
                }
            };
            busy.set(false);
            on_asked.call((username(), email));
        });
    };
    rsx! {
        AuthCard {
            form { class: "auth-form", onsubmit: submit,
                h1 { class: "auth-title", {tr(messages::RECOVERY_TITLE)} }
                if by_email {
                    p { class: "auth-subtitle", {tr(messages::RECOVERY_SUBTITLE_EMAIL)} }
                    Field { label: messages::FIELD_USERNAME_OR_EMAIL, value: username, autocomplete: "username", autofocus: true }
                } else {
                    p { class: "auth-subtitle", {tr(messages::RECOVERY_SUBTITLE)} }
                    Field { label: messages::FIELD_USERNAME, value: username, autocomplete: "username", autofocus: true }
                }
                button { class: "primary-button", r#type: "submit", disabled: busy(), {tr(messages::RECOVERY_CONTINUE)} }
                button { class: "link-button", r#type: "button", onclick: move |_| on_back.call(()), {tr(messages::RECOVERY_BACK)} }
            }
        }
    }
}

/// "Ask your Admin for further instructions", and the form for a recovery code.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn RecoverWithCode(username: String, email: bool, on_back: EventHandler<()>) -> Element {
    let mut state = use_auth();
    let code = use_signal(String::new);
    let password = use_signal(String::new);
    let again = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        if password() != again() {
            error.set(Some(tr(messages::PASSWORDS_DIFFER)));
            return;
        }
        busy.set(true);
        let username = username.clone();
        spawn(async move {
            let result = api::complete_recovery(
                username,
                Secret::new(code()),
                Secret::new(password()),
                client::USES_SESSION_TOKEN,
            )
            .await;
            busy.set(false);
            match result {
                Ok(RecoveryOutcome::SignedIn { session, token }) => {
                    tracing::info!(target: log_area::AUTH, "password recovered; signed in");
                    if token.is_some() {
                        client::set_session_token(token);
                    }
                    state.set(AuthState::SignedIn(session));
                }
                Ok(RecoveryOutcome::WrongCode) => {
                    error.set(Some(tr(messages::RECOVERY_WRONG_CODE)));
                }
                Ok(RecoveryOutcome::TooManyAttempts {
                    retry_after_seconds,
                }) => {
                    error.set(Some(too_many_attempts(retry_after_seconds)));
                }
                Ok(RecoveryOutcome::InvalidPassword { reason }) => {
                    error.set(Some(tr(reason.message())));
                }
                Ok(RecoveryOutcome::Unavailable) => {
                    error.set(Some(tr(messages::SOMETHING_WENT_WRONG)));
                }
                Err(failure) => error.set(Some(transport_error(&failure))),
            }
        });
    };
    rsx! {
        AuthCard {
            form { class: "auth-form", onsubmit: submit,
                if email {
                    p { class: "auth-subtitle", role: "status",
                        {tr_with(messages::RECOVERY_EMAIL_SENT, &[("minutes", MessageArg::from(domain::email::RESET_LINK_MINUTES))])}
                    }
                }
                h1 { class: "auth-title", {tr(messages::RECOVERY_ASK_ADMIN_TITLE)} }
                p { class: "auth-subtitle", {tr(messages::RECOVERY_ASK_ADMIN_TEXT)} }
                p { class: "auth-step muted", {tr(messages::RECOVERY_HAVE_CODE)} }
                Field { label: messages::FIELD_RECOVERY_CODE, value: code, mono: true }
                Field { label: messages::FIELD_NEW_PASSWORD_LONG, value: password, kind: "password", autocomplete: "new-password" }
                Field { label: messages::FIELD_NEW_PASSWORD_AGAIN, value: again, kind: "password", autocomplete: "new-password" }
                FormError { message: error() }
                button { class: "primary-button", r#type: "submit", disabled: busy(), {tr(messages::RECOVERY_SUBMIT)} }
                button { class: "link-button", r#type: "button", onclick: move |_| on_back.call(()), {tr(messages::RECOVERY_BACK)} }
            }
        }
    }
}

/// Choosing a new password from an emailed reset link (phaseplan-6.md 4h), or a new person's first
/// one (`new_user`, 4i): then signed in here, and signed out everywhere else.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn ResetWithLink(token: String, new_user: bool, on_back: EventHandler<()>) -> Element {
    let mut state = use_auth();
    let password = use_signal(String::new);
    let again = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        if password() != again() {
            error.set(Some(tr(messages::PASSWORDS_DIFFER)));
            return;
        }
        busy.set(true);
        let token = token.clone();
        spawn(async move {
            let result = api::complete_reset(
                Secret::new(token),
                Secret::new(password()),
                client::USES_SESSION_TOKEN,
                new_user,
            )
            .await;
            busy.set(false);
            match result {
                Ok(RecoveryOutcome::SignedIn { session, token }) => {
                    tracing::info!(target: log_area::AUTH, new_user, "password set from an email link; signed in");
                    if token.is_some() {
                        client::set_session_token(token);
                    }
                    state.set(AuthState::SignedIn(session));
                }
                Ok(RecoveryOutcome::WrongCode) => error.set(Some(tr(if new_user {
                    messages::NEW_USER_LINK_WRONG
                } else {
                    messages::RESET_LINK_WRONG
                }))),
                Ok(RecoveryOutcome::TooManyAttempts {
                    retry_after_seconds,
                }) => error.set(Some(too_many_attempts(retry_after_seconds))),
                Ok(RecoveryOutcome::InvalidPassword { reason }) => {
                    error.set(Some(tr(reason.message())));
                }
                Ok(RecoveryOutcome::Unavailable) => {
                    error.set(Some(tr(messages::SOMETHING_WENT_WRONG)));
                }
                Err(failure) => error.set(Some(transport_error(&failure))),
            }
        });
    };
    rsx! {
        AuthCard {
            form { class: "auth-form", onsubmit: submit,
                if new_user {
                    h1 { class: "auth-title", {tr(messages::NEW_USER_TITLE)} }
                    p { class: "auth-subtitle", {tr(messages::NEW_USER_SUBTITLE)} }
                } else {
                    h1 { class: "auth-title", {tr(messages::RESET_TITLE)} }
                    p { class: "auth-subtitle", {tr(messages::RESET_SUBTITLE)} }
                }
                Field { label: messages::FIELD_NEW_PASSWORD_LONG, value: password, kind: "password", autocomplete: "new-password", autofocus: true }
                Field { label: messages::FIELD_NEW_PASSWORD_AGAIN, value: again, kind: "password", autocomplete: "new-password" }
                FormError { message: error() }
                button { class: "primary-button", r#type: "submit", disabled: busy(), {tr(messages::RECOVERY_SUBMIT)} }
                button { class: "link-button", r#type: "button", onclick: move |_| on_back.call(()), {tr(messages::RECOVERY_BACK)} }
            }
        }
    }
}

/// The sign-in form, with the "Forgot your password?" link.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn SignInForm(on_forgot: EventHandler<()>) -> Element {
    let mut state = use_auth();
    let username = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| match state() {
        AuthState::Unreachable(message) => Some(tr(message)),
        AuthState::Loading
        | AuthState::NeedsSetup
        | AuthState::SignedOut
        | AuthState::SignedIn(_) => None,
    });

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        spawn(async move {
            // A desktop pairs as it signs in (#073): a new key, sent with the sign-in.
            let pairing = crate::pairing::new_pairing();
            let (key, pairing) =
                pairing.map_or((None, None), |(key, pairing)| (Some(key), Some(pairing)));
            let result = api::sign_in(
                username(),
                Secret::new(password()),
                client::USES_SESSION_TOKEN,
                pairing,
            )
            .await;
            busy.set(false);
            match result {
                Ok(SignInOutcome::SignedIn { session, token }) => {
                    tracing::info!(target: log_area::AUTH, paired = key.is_some(), "signed in");
                    crate::pairing::finish_sign_in(token, key, &Secret::new(password()));
                    state.set(AuthState::SignedIn(session));
                    crate::ui::recent_servers::remember_once(crate::ui::auth::SERVER_INSTANCE())
                        .await;
                }
                Ok(SignInOutcome::InvalidCredentials) => {
                    password.set(String::new());
                    error.set(Some(tr(messages::SIGN_IN_WRONG)));
                }
                Ok(SignInOutcome::TooManyAttempts {
                    retry_after_seconds,
                }) => {
                    error.set(Some(too_many_attempts(retry_after_seconds)));
                }
                Ok(SignInOutcome::Unavailable) => {
                    error.set(Some(tr(messages::SIGN_IN_UNAVAILABLE)));
                }
                Err(failure) => error.set(Some(transport_error(&failure))),
            }
        });
    };

    rsx! {
        AuthCard {
            form { class: "auth-form", onsubmit: submit,
                h1 { class: "auth-title", {tr(messages::SIGN_IN_TITLE)} }
                p { class: "auth-subtitle", {tr(messages::SIGN_IN_SUBTITLE)} }
                SignedOutNotice {}
                crate::ui::lock::LockSignedOutNotice {}
                // The server no longer knows this computer: its copy is kept (7d).
                crate::ui::protective::ForgottenNotice {}
                crate::ui::recent_servers::ServerList {}
                Field { label: messages::FIELD_USERNAME, value: username, autocomplete: "username", autofocus: true }
                Field { label: messages::FIELD_PASSWORD, value: password, kind: "password", autocomplete: "current-password" }
                FormError { message: error() }
                button { class: "primary-button", r#type: "submit", disabled: busy(),
                    if busy() { {tr(messages::SIGN_IN_BUSY)} } else { {tr(messages::SIGN_IN_BUTTON)} }
                }
                button { class: "link-button", r#type: "button", onclick: move |_| on_forgot.call(()),
                    {tr(messages::SIGN_IN_FORGOT_LINK)}
                }
            }
        }
    }
}

// --- First-Admin setup -------------------------------------------------------------------

/// First-Admin setup: step 1 checks the code; step 2 asks for the account, or a backup to
/// restore instead.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn Setup() -> Element {
    // This computer's own server (standalone mode, phaseplan-6.md 7d): the app gave it its
    // code, so setup starts at the account.
    let standalone_code = use_hook(standalone_setup_code);
    let standalone = standalone_code.is_some();
    let step_two = use_signal(|| standalone);
    let mut restoring = use_signal(|| false);
    let code = use_signal(|| standalone_code.unwrap_or_default());
    let error = use_signal(|| None::<String>);
    // After a standalone setup: the backups note, then the app.
    let signed_in = use_signal(|| None::<SessionInfo>);
    let mut state = use_auth();
    if let Some(session) = signed_in() {
        return rsx! {
            AuthCard {
                BackupsNote { on_done: move |()| state.set(AuthState::SignedIn(session.clone())) }
            }
        };
    }
    rsx! {
        AuthCard {
            // A fresh server, and this computer has a copy: rebuild from it (7d, 3B).
            if !standalone {
                crate::ui::protective::RebuildOffer {}
            }
            if step_two() && restoring() {
                // Or restore a backup onto it (phaseplan-6.md 6e, sketch part 5).
                crate::ui::screens::SetupRestore { code, on_back: move |()| restoring.set(false) }
            } else if step_two() {
                SetupAccount { code, step_two, error, standalone, signed_in }
                button {
                    class: "link-button",
                    r#type: "button",
                    onclick: move |_| restoring.set(true),
                    {tr(messages::SETUP_RESTORE_LINK)}
                }
            } else {
                SetupCode { code, step_two, error }
            }
        }
    }
}

/// Setup step 1: the code.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn SetupCode(
    code: Signal<String>,
    step_two: Signal<bool>,
    error: Signal<Option<String>>,
) -> Element {
    let state = use_auth();
    let mut step_two = step_two;
    let mut error = error;
    let mut busy = use_signal(|| false);

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        spawn(async move {
            let result = api::check_setup_code(Secret::new(code())).await;
            busy.set(false);
            match result {
                Ok(CheckSetupCodeOutcome::Valid) => {
                    error.set(None);
                    step_two.set(true);
                }
                Ok(CheckSetupCodeOutcome::WrongCode) => {
                    error.set(Some(tr(messages::SETUP_WRONG_CODE)));
                }
                Ok(CheckSetupCodeOutcome::TooManyAttempts {
                    retry_after_seconds,
                }) => {
                    error.set(Some(too_many_attempts(retry_after_seconds)));
                }
                // Someone else finished setup: show sign-in.
                Ok(CheckSetupCodeOutcome::AlreadySetUp) => refresh(state).await,
                Err(failure) => error.set(Some(transport_error(&failure))),
            }
        });
    };

    rsx! {
        form { class: "auth-form", onsubmit: submit,
            p { class: "auth-step", {tr_with(messages::SETUP_STEP, &[("step", MessageArg::from(1))])} }
            h1 { class: "auth-title", {tr(messages::SETUP_TITLE)} }
            p { class: "auth-subtitle", {tr(messages::SETUP_SUBTITLE)} }
            p { class: "auth-help", {tr(messages::SETUP_CODE_HELP)} }
            Field { label: messages::FIELD_SETUP_CODE, value: code, mono: true, autofocus: true }
            FormError { message: error() }
            button { class: "primary-button", r#type: "submit", disabled: busy(),
                if busy() { {tr(messages::SETUP_CHECKING)} } else { {tr(messages::SETUP_NEXT)} }
            }
        }
    }
}

/// Setup step 2: the Admin's account.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn SetupAccount(
    code: Signal<String>,
    step_two: Signal<bool>,
    error: Signal<Option<String>>,
    /// This computer's own server: no code step to go back to, and its own words.
    standalone: bool,
    /// Where a standalone setup's session waits while the backups note shows.
    signed_in: Signal<Option<SessionInfo>>,
) -> Element {
    let mut state = use_auth();
    let mut signed_in = signed_in;
    let mut step_two = step_two;
    let mut error = error;
    let username = use_signal(String::new);
    let display_name = use_signal(String::new);
    let password = use_signal(String::new);
    let again = use_signal(String::new);
    let mut busy = use_signal(|| false);

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        if password() != again() {
            error.set(Some(tr(messages::PASSWORDS_DIFFER)));
            return;
        }
        busy.set(true);
        spawn(async move {
            let result = api::setup(
                Secret::new(code()),
                username(),
                display_name(),
                Secret::new(password()),
                client::USES_SESSION_TOKEN,
            )
            .await;
            busy.set(false);
            match result {
                Ok(SetupOutcome::SignedIn { session, token }) => {
                    tracing::info!(target: log_area::AUTH, "first Admin created and signed in");
                    if token.is_some() {
                        client::set_session_token(token);
                    }
                    if standalone {
                        signed_in.set(Some(session));
                    } else {
                        state.set(AuthState::SignedIn(session));
                    }
                }
                Ok(SetupOutcome::WrongCode) => {
                    error.set(Some(tr(messages::SETUP_WRONG_CODE)));
                    step_two.set(false);
                }
                Ok(SetupOutcome::TooManyAttempts {
                    retry_after_seconds,
                }) => {
                    error.set(Some(too_many_attempts(retry_after_seconds)));
                }
                Ok(SetupOutcome::InvalidUsername { reason }) => {
                    error.set(Some(tr(reason.message())));
                }
                Ok(SetupOutcome::InvalidDisplayName { reason }) => {
                    error.set(Some(tr(reason.message())));
                }
                Ok(SetupOutcome::InvalidPassword { reason }) => {
                    error.set(Some(tr(reason.message())));
                }
                Ok(SetupOutcome::AlreadySetUp) => refresh(state).await,
                Ok(SetupOutcome::Unavailable) => {
                    error.set(Some(tr(messages::SOMETHING_WENT_WRONG)));
                }
                Err(failure) => error.set(Some(transport_error(&failure))),
            }
        });
    };

    rsx! {
        form { class: "auth-form", onsubmit: submit,
            if standalone {
                h1 { class: "auth-title", {tr(messages::STANDALONE_SETUP_TITLE)} }
                p { class: "auth-subtitle", {tr(messages::STANDALONE_SETUP_SUBTITLE)} }
                p { class: "auth-help", {tr(messages::STANDALONE_SETUP_ENCRYPTION)} }
            } else {
                p { class: "auth-step", {tr_with(messages::SETUP_STEP, &[("step", MessageArg::from(2))])} }
                h1 { class: "auth-title", {tr(messages::SETUP_ACCOUNT_TITLE)} }
                p { class: "auth-subtitle", {tr(messages::SETUP_CODE_ACCEPTED)} }
            }
            Field { label: messages::FIELD_USERNAME, value: username, autocomplete: "username", autofocus: true }
            Field { label: messages::FIELD_DISPLAY_NAME, value: display_name, autocomplete: "name" }
            Field { label: messages::FIELD_NEW_PASSWORD, value: password, kind: "password", autocomplete: "new-password" }
            Field { label: messages::FIELD_PASSWORD_AGAIN, value: again, kind: "password", autocomplete: "new-password" }
            FormError { message: error() }
            button { class: "primary-button", r#type: "submit", disabled: busy(),
                if busy() { {tr(messages::SETUP_CREATING)} } else { {tr(messages::SETUP_CREATE)} }
            }
            if !standalone {
                button {
                    class: "link-button",
                    r#type: "button",
                    onclick: move |_| {
                        error.set(None);
                        step_two.set(false);
                    },
                    {tr(messages::ACTION_BACK)}
                }
            }
        }
    }
}

/// The note after setting up this computer (sketch part 2): there's no second copy, what the
/// snapshots do, and Export backup…. Shown once, since setup happens once.
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
fn BackupsNote(on_done: EventHandler<()>) -> Element {
    rsx! {
        div { class: "auth-form",
            h1 { class: "auth-title", {tr(messages::STANDALONE_BACKUPS_TITLE)} }
            p { class: "auth-help", {tr(messages::STANDALONE_BACKUPS_SNAPSHOTS)} }
            p { class: "auth-help", {tr(messages::STANDALONE_BACKUPS_EXPORT)} }
            button { class: "primary-button", r#type: "button", autofocus: true, onclick: move |_| on_done.call(()),
                {tr(messages::STANDALONE_BACKUPS_OK)}
            }
        }
    }
}

/// The setup code this app gave its own server, when this run uses it (desktop only).
#[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
fn standalone_setup_code() -> Option<String> {
    use dioxus::prelude::dioxus_fullstack;
    crate::standalone::setup_code_for(dioxus_fullstack::get_server_url())
        .map(|code| code.expose().to_owned())
}

/// No standalone mode on the web or the server.
#[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
fn standalone_setup_code() -> Option<String> {
    None
}

// --- Changing a password -----------------------------------------------------------------

/// The change-password form: current, new, and new again. `on_done` runs after a change;
/// `on_cancel` shows a Cancel button (the dialog has one; the forced screen doesn't).
#[expect(
    unused_qualifications,
    reason = "false positive in rsx! event-handler expansion"
)]
#[component]
pub(crate) fn ChangePasswordForm(
    on_done: EventHandler<()>,
    #[props(default)] on_cancel: Option<EventHandler<()>>,
) -> Element {
    let current = use_signal(String::new);
    let new = use_signal(String::new);
    let again = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        if new() != again() {
            error.set(Some(tr(messages::PASSWORDS_DIFFER)));
            return;
        }
        busy.set(true);
        spawn(async move {
            let result = api::change_password(Secret::new(current()), Secret::new(new())).await;
            busy.set(false);
            match result {
                Ok(ChangePasswordOutcome::Changed) => {
                    tracing::info!(target: log_area::AUTH, "password changed");
                    on_done.call(());
                }
                Ok(ChangePasswordOutcome::WrongPassword) => {
                    error.set(Some(tr(messages::PASSWORD_CURRENT_WRONG)));
                }
                Ok(ChangePasswordOutcome::InvalidNewPassword { reason }) => {
                    error.set(Some(tr(reason.message())));
                }
                Ok(ChangePasswordOutcome::NotSignedIn) => {
                    error.set(Some(tr(messages::API_ERROR_MISSING_CREDENTIAL)));
                }
                Ok(ChangePasswordOutcome::Unavailable) => {
                    error.set(Some(tr(messages::SOMETHING_WENT_WRONG)));
                }
                Err(failure) => error.set(Some(transport_error(&failure))),
            }
        });
    };

    rsx! {
        form { class: "auth-form", onsubmit: submit,
            Field { label: messages::FIELD_CURRENT_PASSWORD, value: current, kind: "password", autocomplete: "current-password", autofocus: true }
            Field { label: messages::FIELD_NEW_PASSWORD_LONG, value: new, kind: "password", autocomplete: "new-password" }
            Field { label: messages::FIELD_NEW_PASSWORD_AGAIN, value: again, kind: "password", autocomplete: "new-password" }
            FormError { message: error() }
            div { class: "form-buttons",
                if let Some(on_cancel) = on_cancel {
                    button { class: "secondary-button", r#type: "button", onclick: move |_| on_cancel.call(()),
                        {tr(messages::ACTION_CANCEL)}
                    }
                }
                button { class: "primary-button", r#type: "submit", disabled: busy(),
                    {tr(messages::PASSWORD_SAVE)}
                }
            }
        }
    }
}

/// After an Admin set a temporary password: choose your own before anything else.
#[component]
pub(crate) fn ForcedPasswordChange() -> Element {
    let state = use_auth();
    rsx! {
        AuthCard {
            h1 { class: "auth-title", {tr(messages::PASSWORD_MUST_CHANGE_TITLE)} }
            p { class: "auth-subtitle", {tr(messages::PASSWORD_MUST_CHANGE_TEXT)} }
            ChangePasswordForm { on_done: move |()| { spawn(refresh(state)); } }
        }
    }
}
