//! Server functions: the app's HTTP API, all under `/api/` (`domain::api::API_PATH_PREFIX`).
//!
//! Every function here is guarded by the auth layer from `server::auth`, which checks
//! the signed-in session and API version before the body runs; only the few public paths
//! (`server::auth::PUBLIC_API_PATHS`) work without a session. Tests prove no other
//! function escapes it. Keep these thin: authenticate (done by the layer), call into
//! `server`/`domain`, respond (AGENTS.md §3).
//!
//! **Never call a server function during server-side rendering.** On the server such
//! a call runs in-process and skips the HTTP layer (and so the auth check); call them
//! from event handlers or effects, which only run in the browser or app.

use dioxus::prelude::*;
use domain::api::{
    AssetsOutcome, AttachmentsOutcome, ChangePasswordOutcome, CheckSetupCodeOutcome,
    DevicesOutcome, DocumentsOutcome, DueOutcome, EventsOutcome, FleetOutcome, FuelOutcome,
    Handshake, InboxOutcome, MarkMessage, PlacesOutcome, Pong, PreferencesOutcome,
    ReadinessOutcome, RecoveryOutcome, ReferencesOutcome, ReportOutcome, ScheduleOutcome,
    SessionState, SetupOutcome, SignInOutcome, SquawksOutcome, SwitchModeOutcome, TemplatesOutcome,
    UserAdminOutcome,
};
use domain::secret::Secret;
use domain::sync::{PullOutcome, PushOutcome};

// Imports used only inside function bodies are declared there: the `#[get]` macro
// keeps bodies in the server build only, so top-level imports would be unused on web.

/// Liveness check: answers with the server's clock.
///
/// # Errors
///
/// Refused by the auth layer (401 / 400 / 426 / 503 with an `ApiError` reason) without a
/// valid session or with a wrong API version; otherwise never fails.
#[get("/api/v1/ping")]
// Server functions must be async; these two don't await anything yet. The lint fires
// on the server-side wrapper `#[get]` generates, so it applies to the server build only.
#[cfg_attr(
    feature = "server",
    expect(
        clippy::unused_async,
        reason = "server functions must be async; no awaits yet"
    )
)]
pub(crate) async fn ping() -> ServerFnResult<Pong> {
    use crate::logging::SystemClock;
    use domain::time::Clock;

    Ok(Pong {
        server_time_ms: SystemClock.now().as_millis(),
    })
}

/// What the server is: app version, API versions it speaks and accepts, and its clock.
///
/// # Errors
///
/// Refused by the auth layer like [`ping`]; otherwise never fails.
#[get("/api/v1/handshake")]
// Server functions must be async; these two don't await anything yet. The lint fires
// on the server-side wrapper `#[get]` generates, so it applies to the server build only.
#[cfg_attr(
    feature = "server",
    expect(
        clippy::unused_async,
        reason = "server functions must be async; no awaits yet"
    )
)]
pub(crate) async fn handshake() -> ServerFnResult<Handshake> {
    use crate::logging::SystemClock;
    use domain::api::{API_VERSION, MIN_SUPPORTED_API_VERSION};
    use domain::time::Clock;

    Ok(Handshake {
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        api_version: API_VERSION,
        min_supported_api_version: MIN_SUPPORTED_API_VERSION,
        server_time_ms: SystemClock.now().as_millis(),
        healthy: ::server::health::current().is_healthy(),
        build: crate::build_info::this_build(),
        database_id: ::server::startup::database_id().map(|id| id.to_string()),
    })
}

/// Signs in. On success the web app gets an `HttpOnly` session cookie; `want_token` (the
/// desktop app) also returns the token, to send as `Authorization: Bearer`.
///
/// A public path ([`::server::auth::PUBLIC_API_PATHS`]): it works without a session.
///
/// # Errors
///
/// Only transport errors; refusals are [`SignInOutcome`] values.
#[post("/api/v1/sign-in")]
pub(crate) async fn sign_in(
    username: String,
    password: Secret,
    want_token: bool,
    pairing: Option<domain::api::Pairing>,
) -> ServerFnResult<SignInOutcome> {
    use ::server::sessions::{SignInError, SigningInDevice};

    let Some(database) = ::server::startup::database() else {
        return Ok(SignInOutcome::Unavailable);
    };
    // A desktop pairs with its key (#073); one too old to (API version 1) still gets a token.
    let device = match pairing {
        Some(pairing) => {
            let Some(public_key) = domain::device_signature::parse_public_key(&pairing.public_key)
            else {
                tracing::warn!(target: domain::log_area::AUTH, "sign-in refused: the pairing key isn't usable");
                return Ok(SignInOutcome::Unavailable);
            };
            SigningInDevice::Desktop {
                public_key,
                name: pairing
                    .name
                    .as_deref()
                    .and_then(domain::device::DeviceName::tidy),
            }
        }
        None if want_token => SigningInDevice::OlderDesktop,
        None => SigningInDevice::Browser {
            name: server_side::user_agent()
                .as_deref()
                .and_then(domain::device::browser_label),
        },
    };
    let now = server_side::now();
    let client = server_side::client_key();
    match ::server::sessions::sign_in_from(
        database,
        ::server::startup::login_limiter(),
        &username,
        password,
        &client,
        now,
        device,
    )
    .await
    {
        Ok((token, signed_in)) => {
            server_side::set_session_cookie(Some(token.as_str()));
            Ok(SignInOutcome::SignedIn {
                session: server_side::session_info(&signed_in),
                token: want_token.then(|| Secret::new(token.as_str())),
            })
        }
        Err(SignInError::InvalidCredentials) => Ok(SignInOutcome::InvalidCredentials),
        Err(SignInError::RateLimited { retry_after_millis }) => {
            Ok(SignInOutcome::TooManyAttempts {
                // Rounded up, so "try again in 0 seconds" never appears.
                retry_after_seconds: (retry_after_millis + 999) / 1000,
            })
        }
        Err(SignInError::Unavailable) => Ok(SignInOutcome::Unavailable),
    }
}

/// Who is signed in on this session (if anyone), and whether the server still needs its first
/// Admin. A public path, so the app can ask before signing in.
///
/// # Errors
///
/// Only transport errors.
#[get("/api/v1/session")]
#[cfg_attr(
    feature = "server",
    expect(
        clippy::unused_async,
        reason = "server functions must be async; this one only reads the request"
    )
)]
pub(crate) async fn session() -> ServerFnResult<SessionState> {
    Ok(SessionState {
        signed_in: server_side::signed_in().map(|signed_in| server_side::session_info(&signed_in)),
        setup_needed: ::server::setup::is_open(),
        instance: ::server::startup::instance().map(|instance| instance.as_str().to_owned()),
        email_reset: ::server::startup::email().base_url().is_some(),
    })
}

/// Creates the first Admin with the setup code from the server log, and signs them in.
/// A public path; it works only while the server has no users.
///
/// # Errors
///
/// Only transport errors; refusals are [`SetupOutcome`] values.
#[post("/api/v1/setup")]
pub(crate) async fn setup(
    code: Secret,
    username: String,
    display_name: String,
    password: Secret,
    want_token: bool,
) -> ServerFnResult<SetupOutcome> {
    use ::server::setup::SetupError;

    let (Some(database), Some(device)) = (
        ::server::startup::database(),
        ::server::startup::server_device(),
    ) else {
        return Ok(SetupOutcome::Unavailable);
    };
    let now = server_side::now();
    // Wrong codes count against the same limit as wrong passwords, by client.
    let client_key = format!("setup:{}", server_side::client_key());
    if let Err(retry_after_millis) = ::server::startup::login_limiter().check(&[&client_key], now) {
        return Ok(SetupOutcome::TooManyAttempts {
            retry_after_seconds: (retry_after_millis + 999) / 1000,
        });
    }
    let request = ::server::setup::SetupRequest {
        code,
        username: username.clone(),
        display_name,
        password: password.clone(),
    };
    let created = ::server::setup::create_first_admin(
        database,
        device,
        ::server::health::current(),
        &crate::logging::SystemClock,
        request,
    )
    .await;
    match created {
        Ok(_) => {}
        Err(SetupError::WrongCode) => {
            ::server::startup::login_limiter()
                .record_failure(&[&client_key], now)
                .await;
            return Ok(SetupOutcome::WrongCode);
        }
        Err(SetupError::AlreadySetUp) => return Ok(SetupOutcome::AlreadySetUp),
        Err(SetupError::InvalidUsername(reason)) => {
            return Ok(SetupOutcome::InvalidUsername { reason });
        }
        Err(SetupError::InvalidDisplayName(reason)) => {
            return Ok(SetupOutcome::InvalidDisplayName { reason });
        }
        Err(SetupError::InvalidPassword(reason)) => {
            return Ok(SetupOutcome::InvalidPassword { reason });
        }
        Err(SetupError::Unavailable) => return Ok(SetupOutcome::Unavailable),
    }
    // Signed straight in, so the new Admin doesn't have to type it all again.
    Ok(match sign_in(username, password, want_token, None).await? {
        SignInOutcome::SignedIn { session, token } => SetupOutcome::SignedIn { session, token },
        SignInOutcome::InvalidCredentials
        | SignInOutcome::TooManyAttempts { .. }
        | SignInOutcome::Unavailable => SetupOutcome::Unavailable,
    })
}

/// Starts rebuilding this fresh server from the copy of the server `from` (phaseplan-3.md 7b,
/// decision #078), proved by the setup code (from the server's log). A public path; wrong
/// codes count toward the same limit as in [`setup`].
///
/// # Errors
///
/// Only transport errors.
#[post("/api/v1/rebuild/begin")]
pub(crate) async fn rebuild_begin(
    code: Secret,
    from: domain::id::DatabaseId,
) -> ServerFnResult<domain::sync::RebuildOutcome> {
    use domain::sync::RebuildOutcome;
    let Some(database) = ::server::startup::database() else {
        return Ok(RebuildOutcome::Unavailable);
    };
    let now = server_side::now();
    let client_key = format!("setup:{}", server_side::client_key());
    if let Err(retry_after_millis) = ::server::startup::login_limiter().check(&[&client_key], now) {
        return Ok(RebuildOutcome::TooManyAttempts {
            retry_after_seconds: (retry_after_millis + 999) / 1000,
        });
    }
    let outcome = ::server::rebuild::begin(
        database,
        ::server::health::current(),
        &crate::logging::SystemClock,
        code.expose(),
        from,
    )
    .await;
    if outcome == RebuildOutcome::WrongCode {
        ::server::startup::login_limiter()
            .record_failure(&[&client_key], now)
            .await;
    }
    Ok(outcome)
}

/// One page of the copy's records for the rebuild with `token`. A public path (the token,
/// from the setup code, is the proof).
///
/// # Errors
///
/// Only transport errors.
#[post("/api/v1/rebuild/page")]
pub(crate) async fn rebuild_page(
    token: Secret,
    page: domain::sync::PullPage,
) -> ServerFnResult<domain::sync::RebuildOutcome> {
    let Some(database) = ::server::startup::database() else {
        return Ok(domain::sync::RebuildOutcome::Unavailable);
    };
    Ok(::server::rebuild::page(database, token.expose(), &page).await)
}

/// Finishes the rebuild with `token`: the household Admin `admin`'s password set, and
/// everyone else's new temporary passwords returned once. A public path (the token is the
/// proof).
///
/// # Errors
///
/// Only transport errors.
#[post("/api/v1/rebuild/finish")]
pub(crate) async fn rebuild_finish(
    token: Secret,
    admin: String,
    password: Secret,
) -> ServerFnResult<domain::sync::RebuildOutcome> {
    let (Some(database), Some(device)) = (
        ::server::startup::database(),
        ::server::startup::server_device(),
    ) else {
        return Ok(domain::sync::RebuildOutcome::Unavailable);
    };
    Ok(::server::rebuild::finish(
        database,
        device,
        ::server::health::current(),
        &crate::logging::SystemClock,
        token.expose(),
        &admin,
        password,
    )
    .await)
}

/// After a rebuild, once the files are uploaded: leaves out the attachments whose files never
/// came (the household Admin, signed in).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `RebuildOutcome` values.
#[post("/api/v1/rebuild/settle")]
pub(crate) async fn rebuild_settle() -> ServerFnResult<domain::sync::RebuildOutcome> {
    let (Some(database), Some(signed_in)) =
        (::server::startup::database(), server_side::signed_in())
    else {
        return Ok(domain::sync::RebuildOutcome::NotAllowed);
    };
    Ok(::server::rebuild::settle(database, &signed_in, &crate::logging::SystemClock).await)
}

/// Setup step 1: checks the setup code before the person types their account details.
/// A public path; wrong codes count toward the same limit as in [`setup`].
///
/// # Errors
///
/// Only transport errors.
#[post("/api/v1/setup/code")]
pub(crate) async fn check_setup_code(code: Secret) -> ServerFnResult<CheckSetupCodeOutcome> {
    if !::server::setup::is_open() {
        return Ok(CheckSetupCodeOutcome::AlreadySetUp);
    }
    let now = server_side::now();
    let client_key = format!("setup:{}", server_side::client_key());
    if let Err(retry_after_millis) = ::server::startup::login_limiter().check(&[&client_key], now) {
        return Ok(CheckSetupCodeOutcome::TooManyAttempts {
            retry_after_seconds: (retry_after_millis + 999) / 1000,
        });
    }
    if ::server::setup::code_is_valid(code.expose()) {
        Ok(CheckSetupCodeOutcome::Valid)
    } else {
        ::server::startup::login_limiter()
            .record_failure(&[&client_key], now)
            .await;
        Ok(CheckSetupCodeOutcome::WrongCode)
    }
}

/// Changes the signed-in user's password; their other sessions are signed out.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ChangePasswordOutcome`] values.
#[post("/api/v1/password")]
pub(crate) async fn change_password(
    current: Secret,
    new: Secret,
) -> ServerFnResult<ChangePasswordOutcome> {
    use ::server::sessions::ChangePasswordError;

    let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
    else {
        return Ok(ChangePasswordOutcome::NotSignedIn);
    };
    Ok(
        match ::server::sessions::change_password(
            database,
            &signed_in,
            current,
            new,
            ::server::health::current(),
            &crate::logging::SystemClock,
        )
        .await
        {
            Ok(()) => ChangePasswordOutcome::Changed,
            Err(ChangePasswordError::WrongPassword) => ChangePasswordOutcome::WrongPassword,
            Err(ChangePasswordError::Invalid(reason)) => {
                ChangePasswordOutcome::InvalidNewPassword { reason }
            }
            Err(ChangePasswordError::Unavailable) => ChangePasswordOutcome::Unavailable,
        },
    )
}

/// Signs out: ends this session and clears the cookie.
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/sign-out")]
pub(crate) async fn sign_out() -> ServerFnResult<()> {
    if let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
        && let Err(error) = ::server::sessions::sign_out(database, signed_in.token_hash).await
    {
        tracing::error!(target: domain::log_area::AUTH, %error, "sign-out failed");
    }
    server_side::set_session_cookie(None);
    Ok(())
}

/// Switches this session's mode. Admin mode needs `password`, or the person's PIN if they
/// chose one (phaseplan-6.md 4e); wrong ones count toward the sign-in limit.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`SwitchModeOutcome`] values.
#[post("/api/v1/mode")]
pub(crate) async fn switch_mode(
    mode: domain::access::ActiveMode,
    password: Option<Secret>,
) -> ServerFnResult<SwitchModeOutcome> {
    use ::server::sessions::SwitchModeError;

    let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
    else {
        return Ok(SwitchModeOutcome::NotSignedIn);
    };
    Ok(
        match ::server::sessions::switch_mode_limited(
            database,
            ::server::startup::login_limiter(),
            &signed_in,
            mode,
            password,
            &server_side::client_key(),
            server_side::now(),
        )
        .await
        {
            Ok(mode) => SwitchModeOutcome::Switched { mode },
            Err(SwitchModeError::NotAllowed) => SwitchModeOutcome::NotAllowed,
            Err(SwitchModeError::WrongPassword) => SwitchModeOutcome::WrongPassword,
            Err(SwitchModeError::WrongPin) => SwitchModeOutcome::WrongPin,
            Err(SwitchModeError::RateLimited { retry_after_millis }) => {
                SwitchModeOutcome::TooManyAttempts {
                    retry_after_seconds: (retry_after_millis + 999) / 1000,
                }
            }
            Err(SwitchModeError::Unavailable) => SwitchModeOutcome::Unavailable,
        },
    )
}

/// Whether the signed-in person enters Admin mode with a PIN (phaseplan-6.md 4e).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[get("/api/v1/me/admin-pin")]
pub(crate) async fn admin_pin_status() -> ServerFnResult<domain::api::AdminPinOutcome> {
    use domain::api::AdminPinOutcome;
    let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
    else {
        return Ok(AdminPinOutcome::NotSignedIn);
    };
    Ok(
        match ::server::admin_pin::has_admin_pin(database, &signed_in).await {
            Ok(has_pin) => AdminPinOutcome::Status { has_pin },
            Err(error) => server_side::admin_pin_outcome(error),
        },
    )
}

/// Sets the signed-in Admin's PIN for Admin mode, or with `None` goes back to the password,
/// after checking `password` (phaseplan-6.md 4e).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `AdminPinOutcome` values.
#[post("/api/v1/me/admin-pin/set")]
pub(crate) async fn set_admin_pin(
    password: Secret,
    pin: Option<Secret>,
) -> ServerFnResult<domain::api::AdminPinOutcome> {
    use domain::api::AdminPinOutcome;
    let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
    else {
        return Ok(AdminPinOutcome::NotSignedIn);
    };
    Ok(
        match ::server::admin_pin::set_admin_pin(database, &signed_in, password, pin).await {
            Ok(()) => AdminPinOutcome::Done,
            Err(error) => server_side::admin_pin_outcome(error),
        },
    )
}

/// Asks for a password-recovery code (decision #047). Always answers the same way; only for an
/// Admin does the server write a code to its log. A public path.
///
/// # Errors
///
/// Only transport errors.
///
/// When the server sends links by email (phaseplan-6.md 4h), `username` may also be an email
/// address, and a reset link goes to the person's address if they have one.
#[post("/api/v1/recovery/request")]
pub(crate) async fn request_recovery(
    username: String,
) -> ServerFnResult<domain::api::RecoveryAsked> {
    let email = ::server::startup::email();
    if let Some(database) = ::server::startup::database() {
        let now = server_side::now();
        // A rate-limited request gets the same answer: it must reveal nothing.
        let allowed = ::server::recovery::request_code(
            database,
            ::server::startup::login_limiter(),
            &username,
            &server_side::client_key(),
            now,
            ::server::startup::timers(),
        )
        .await
        .is_ok();
        if allowed {
            ::server::email_links::send_reset_link(database, email, &username, now).await;
        }
    }
    Ok(domain::api::RecoveryAsked {
        email: email.base_url().is_some(),
    })
}

/// Completes a password reset from its emailed link (phaseplan-6.md 4h): sets the new password,
/// signs the person out everywhere, and signs them in here. A public path.
///
/// # Errors
///
/// Only transport errors; refusals are [`RecoveryOutcome`] values (`WrongCode` for a wrong,
/// used, or expired link).
///
/// `new_user`: a new person's "Create your password" link (4i, #072) rather than a reset.
#[post("/api/v1/recovery/reset")]
pub(crate) async fn complete_reset(
    token: Secret,
    new_password: Secret,
    want_token: bool,
    new_user: bool,
) -> ServerFnResult<RecoveryOutcome> {
    use ::server::email_links::{LinkContext, complete_link};
    use ::storage::emails::LinkPurpose;
    let Some(database) = ::server::startup::database() else {
        return Ok(RecoveryOutcome::Unavailable);
    };
    let client = server_side::client_key();
    let context = LinkContext {
        limiter: ::server::startup::login_limiter(),
        client: &client,
        health: ::server::health::current(),
        clock: &crate::logging::SystemClock,
    };
    let purpose = if new_user {
        LinkPurpose::NewUser
    } else {
        LinkPurpose::Reset
    };
    let result = complete_link(database, &context, purpose, &token, new_password).await;
    Ok(server_side::recovery_outcome(result, want_token))
}

/// How the server's email is set up (Settings → Household; the household's Admin, in Admin
/// mode; phaseplan-6.md 4h). Never the password.
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[get("/api/v1/email")]
pub(crate) async fn email_status() -> ServerFnResult<domain::api::EmailOutcome> {
    let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
    else {
        return Ok(domain::api::EmailOutcome::NotSignedIn);
    };
    Ok(::server::email_links::status(database, ::server::startup::email(), &signed_in).await)
}

/// Sends the signed-in Admin a test email at their own address (phaseplan-6.md 4h).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/email/test")]
pub(crate) async fn send_test_email() -> ServerFnResult<domain::api::EmailOutcome> {
    let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
    else {
        return Ok(domain::api::EmailOutcome::NotSignedIn);
    };
    Ok(::server::email_links::send_test(database, ::server::startup::email(), &signed_in).await)
}

/// A person's email address: the signed-in person's own (`user` `None`), or anyone's for the
/// household's Admin in Admin mode (phaseplan-6.md 4h).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/email/address")]
pub(crate) async fn email_address(
    user: Option<domain::user::UserId>,
) -> ServerFnResult<domain::api::EmailAddressOutcome> {
    let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
    else {
        return Ok(domain::api::EmailAddressOutcome::NotSignedIn);
    };
    Ok(::server::email_links::address(database, &signed_in, user).await)
}

/// Sets or clears (empty) a person's email address: the signed-in person's own (`user`
/// `None`), or anyone's for the household's Admin in Admin mode (phaseplan-6.md 4h).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/email/address/set")]
pub(crate) async fn set_email_address(
    user: Option<domain::user::UserId>,
    address: String,
) -> ServerFnResult<domain::api::EmailAddressOutcome> {
    let (Some(signed_in), Some(database)) =
        (server_side::signed_in(), ::server::startup::database())
    else {
        return Ok(domain::api::EmailAddressOutcome::NotSignedIn);
    };
    Ok(::server::email_links::set_address(database, &signed_in, user, &address).await)
}

/// Completes a password recovery with the code from the server log and a new password, and
/// signs in. A public path.
///
/// # Errors
///
/// Only transport errors; refusals are [`RecoveryOutcome`] values.
#[post("/api/v1/recovery/complete")]
pub(crate) async fn complete_recovery(
    username: String,
    code: Secret,
    new_password: Secret,
    want_token: bool,
) -> ServerFnResult<RecoveryOutcome> {
    let Some(database) = ::server::startup::database() else {
        return Ok(RecoveryOutcome::Unavailable);
    };
    let result = ::server::recovery::complete(
        database,
        ::server::startup::login_limiter(),
        &username,
        &code,
        new_password,
        &server_side::client_key(),
        &crate::logging::SystemClock,
    )
    .await;
    Ok(server_side::recovery_outcome(result, want_token))
}

/// The signed-in user's display preferences: theirs, the household's, and the ones in effect.
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[get("/api/v1/preferences")]
pub(crate) async fn get_preferences() -> ServerFnResult<PreferencesOutcome> {
    Ok(
        server_side::with_preferences(async |context| ::server::preferences::view(&context).await)
            .await,
    )
}

/// Changes the signed-in user's own preferences.
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/preferences/mine")]
pub(crate) async fn set_my_preferences(
    patch: domain::preferences::PreferencesPatch,
) -> ServerFnResult<PreferencesOutcome> {
    Ok(server_side::with_preferences(async |context| {
        ::server::preferences::set_mine(&context, patch).await
    })
    .await)
}

/// Changes the household defaults (the household's Admin, in Admin mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PreferencesOutcome`] values.
#[post("/api/v1/preferences/household")]
pub(crate) async fn set_household_preferences(
    patch: domain::preferences::PreferencesPatch,
) -> ServerFnResult<PreferencesOutcome> {
    Ok(server_side::with_preferences(async |context| {
        ::server::preferences::set_household(&context, patch).await
    })
    .await)
}

/// The signed-in person's messages: what they can see in their mode, unread first (#050), with
/// what's due in their `zone` (#083).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/messages")]
pub(crate) async fn get_messages(zone: domain::location::TimeZone) -> ServerFnResult<InboxOutcome> {
    Ok(
        server_side::with_messages(async |context| ::server::messages::view(&context, &zone).await)
            .await,
    )
}

/// Marks one of the signed-in person's messages read, dismisses it, snoozes it, or wakes it
/// (#083), in their `zone`.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`InboxOutcome`] values.
#[post("/api/v1/messages/mark")]
pub(crate) async fn mark_message(
    key: String,
    action: MarkMessage,
    zone: domain::location::TimeZone,
) -> ServerFnResult<InboxOutcome> {
    let Some(key) = domain::inbox::MessageKey::parse(&key) else {
        return Ok(InboxOutcome::NotFound);
    };
    Ok(server_side::with_messages(async |context| {
        ::server::messages::mark(&context, &zone, key, action).await
    })
    .await)
}

/// The Garage: the groups and vehicles the signed-in person can see (#052), each with its most
/// urgent due step in the person's `zone` (#082).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/assets/garage")]
pub(crate) async fn get_garage(zone: domain::location::TimeZone) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| ::server::assets::garage(&context, &zone).await)
            .await,
    )
}

/// What comes due on one vehicle, most urgent first, in the person's `zone` (#082).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DueOutcome`] values.
#[post("/api/v1/due")]
pub(crate) async fn vehicle_due(
    asset: domain::asset::AssetId,
    zone: domain::location::TimeZone,
) -> ServerFnResult<DueOutcome> {
    Ok(
        server_side::with_due(async |context| ::server::due::list(&context, asset, &zone).await)
            .await,
    )
}

/// A vehicle's fuel economy (#085).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`FuelOutcome`] values.
#[post("/api/v1/fuel")]
pub(crate) async fn vehicle_fuel(asset: domain::asset::AssetId) -> ServerFnResult<FuelOutcome> {
    Ok(
        server_side::with_fuel(async |context| ::server::fuel::summary(&context, asset).await)
            .await,
    )
}

/// Household costs: each vehicle's running costs in `year` (this year in `zone` if `None`),
/// for the vehicles the person can see (#092).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ReportOutcome`] values.
#[post("/api/v1/reports/costs")]
pub(crate) async fn household_costs(
    year: Option<i32>,
    zone: domain::location::TimeZone,
) -> ServerFnResult<ReportOutcome> {
    Ok(server_side::with_report(async |context| {
        ::server::reports::household_costs(&context, year, &zone).await
    })
    .await)
}

/// Due & squawks: what comes due and the open squawks across the person's vehicles, in their
/// `zone` (#083).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/due/fleet")]
pub(crate) async fn fleet_due(zone: domain::location::TimeZone) -> ServerFnResult<FleetOutcome> {
    Ok(server_side::with_fleet(async |context| ::server::due::fleet(&context, &zone).await).await)
}

/// One vehicle's page: details, meters, custom fields, and what the person may do.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/assets/page")]
pub(crate) async fn vehicle_page(id: domain::asset::AssetId) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| ::server::assets::view(&context, id).await).await)
}

/// Saves the signed-in person's custom Garage order (#056).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/assets/order")]
pub(crate) async fn set_garage_order(
    order: Vec<domain::asset::AssetId>,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| {
            ::server::assets::set_order(&context, order).await
        })
        .await,
    )
}

/// Saves the vehicles the signed-in person has pinned in the Garage (#090).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[post("/api/v1/assets/pins")]
pub(crate) async fn set_garage_pins(
    pinned: Vec<domain::asset::AssetId>,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| {
            ::server::assets::set_pins(&context, pinned).await
        })
        .await,
    )
}

/// Adds a vehicle, with copies of its profile's meters and fields (the household's Admin).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/assets/add")]
pub(crate) async fn add_vehicle(
    form: domain::asset_form::AssetForm,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| ::server::assets::add(&context, &form).await)
            .await,
    )
}

/// Changes a vehicle's details or lifecycle status (not its kind or group).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/assets/edit")]
pub(crate) async fn edit_vehicle(
    id: domain::asset::AssetId,
    form: domain::asset_form::AssetForm,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| ::server::assets::edit(&context, id, &form).await)
            .await,
    )
}

/// Makes one of a vehicle's own photos its main photo, or leaves it with none (#24,
/// phaseplan-6.md 2h). Server only, as the vehicle's setup is.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/assets/main-photo")]
pub(crate) async fn set_main_photo(
    id: domain::asset::AssetId,
    photo: Option<domain::attachment::AttachmentId>,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::assets::set_main_photo(&context, id, photo).await
    })
    .await)
}

/// Who gains, loses, or changes access if a vehicle moves to another group.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/assets/move-preview")]
pub(crate) async fn preview_vehicle_move(
    id: domain::asset::AssetId,
    to: domain::group::GroupId,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::assets::preview_move(&context, id, to).await
    })
    .await)
}

/// Moves a vehicle to another group (the household's Admin).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/assets/move")]
pub(crate) async fn move_vehicle(
    id: domain::asset::AssetId,
    to: domain::group::GroupId,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| ::server::assets::move_to(&context, id, to).await)
            .await,
    )
}

/// Deletes a vehicle added by mistake, if `typed_name` is its name (the household's Admin).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/assets/delete")]
pub(crate) async fn delete_vehicle(
    id: domain::asset::AssetId,
    typed_name: String,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::assets::delete(&context, id, &typed_name).await
    })
    .await)
}

/// Adds a meter to a vehicle (Maintainer work).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/meters/add")]
pub(crate) async fn add_vehicle_meter(
    asset: domain::asset::AssetId,
    form: domain::asset_form::MeterForm,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::assets::add_meter(&context, asset, &form).await
    })
    .await)
}

/// Changes a meter's settings (not what it measures).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/meters/edit")]
pub(crate) async fn edit_vehicle_meter(
    id: domain::meter::MeterId,
    form: domain::asset_form::MeterForm,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::assets::edit_meter(&context, id, &form).await
    })
    .await)
}

/// Removes a meter.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/meters/delete")]
pub(crate) async fn delete_vehicle_meter(
    id: domain::meter::MeterId,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| {
            ::server::assets::delete_meter(&context, id).await
        })
        .await,
    )
}

/// Adds a custom field to a vehicle (Maintainer work).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/fields/add")]
pub(crate) async fn add_vehicle_field(
    asset: domain::asset::AssetId,
    form: domain::asset_form::FieldForm,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::assets::add_field(&context, asset, &form).await
    })
    .await)
}

/// Adds a field, a set, or the Tires set from the catalogue (#090; Maintainer work).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/fields/catalogue")]
pub(crate) async fn add_catalogue_fields(
    asset: domain::asset::AssetId,
    choice: domain::catalogue::CatalogueChoice,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::assets::add_from_catalogue(&context, asset, &choice).await
    })
    .await)
}

/// Changes a custom field's label, on/off, or range.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/fields/edit")]
pub(crate) async fn edit_vehicle_field(
    id: domain::custom_field::CustomFieldId,
    form: domain::asset_form::FieldForm,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::assets::edit_field(&context, id, &form).await
    })
    .await)
}

/// Removes a custom field.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/fields/delete")]
pub(crate) async fn delete_vehicle_field(
    id: domain::custom_field::CustomFieldId,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| {
            ::server::assets::delete_field(&context, id).await
        })
        .await,
    )
}

/// Adds a group (the household's Admin).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/groups/add")]
pub(crate) async fn add_vehicle_group(
    form: domain::asset_form::GroupForm,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| {
            ::server::groups::add_group(&context, &form).await
        })
        .await,
    )
}

/// Changes a group's name or icon.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/groups/edit")]
pub(crate) async fn edit_vehicle_group(
    id: domain::group::GroupId,
    form: domain::asset_form::GroupForm,
) -> ServerFnResult<AssetsOutcome> {
    Ok(server_side::with_assets(async |context| {
        ::server::groups::edit_group(&context, id, &form).await
    })
    .await)
}

/// Removes an empty group (never the last).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AssetsOutcome`] values.
#[post("/api/v1/groups/delete")]
pub(crate) async fn delete_vehicle_group(
    id: domain::group::GroupId,
) -> ServerFnResult<AssetsOutcome> {
    Ok(
        server_side::with_assets(async |context| {
            ::server::groups::delete_group(&context, id).await
        })
        .await,
    )
}

/// The signed-in person's saved places (#059).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PlacesOutcome`] values.
#[get("/api/v1/places")]
pub(crate) async fn get_places() -> ServerFnResult<PlacesOutcome> {
    Ok(server_side::with_places(async |context| ::server::places::list(&context).await).await)
}

/// Adds a saved place for the signed-in person.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PlacesOutcome`] values.
#[post("/api/v1/places/add")]
pub(crate) async fn add_place(
    form: domain::location::SavedPlaceForm,
) -> ServerFnResult<PlacesOutcome> {
    Ok(
        server_side::with_places(async |context| ::server::places::add(&context, &form).await)
            .await,
    )
}

/// Changes one of the signed-in person's saved places.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PlacesOutcome`] values.
#[post("/api/v1/places/edit")]
pub(crate) async fn edit_place(
    id: domain::location::SavedPlaceId,
    form: domain::location::SavedPlaceForm,
) -> ServerFnResult<PlacesOutcome> {
    Ok(
        server_side::with_places(async |context| ::server::places::edit(&context, id, &form).await)
            .await,
    )
}

/// Removes one of the signed-in person's saved places.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PlacesOutcome`] values.
#[post("/api/v1/places/delete")]
pub(crate) async fn delete_place(
    id: domain::location::SavedPlaceId,
) -> ServerFnResult<PlacesOutcome> {
    Ok(
        server_side::with_places(async |context| ::server::places::delete(&context, id).await)
            .await,
    )
}

/// What's known about a point: the person's saved place it's in, and the suggested city,
/// state, country, and time zone (#038, #059).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PlacesOutcome`] values.
#[post("/api/v1/places/locate")]
pub(crate) async fn locate(
    coordinates: domain::location::Coordinates,
) -> ServerFnResult<PlacesOutcome> {
    Ok(server_side::with_places(async |context| {
        ::server::places::locate(&context, coordinates).await
    })
    .await)
}

/// Every country, by name, for typing a place by hand.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PlacesOutcome`] values.
#[get("/api/v1/places/countries")]
pub(crate) async fn get_countries() -> ServerFnResult<PlacesOutcome> {
    Ok(server_side::with_places(async |context| ::server::places::countries(&context).await).await)
}

/// About the place data: its version and credit (for About on Diagnostics).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PlacesOutcome`] values.
#[get("/api/v1/places/data")]
pub(crate) async fn get_place_data() -> ServerFnResult<PlacesOutcome> {
    Ok(
        server_side::with_places(async |context| ::server::places::data_info(context.geocoder))
            .await,
    )
}

/// One vehicle's fuel-ups and readings, newest first (milestone 6).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events")]
pub(crate) async fn vehicle_events(asset: domain::asset::AssetId) -> ServerFnResult<EventsOutcome> {
    Ok(
        server_side::with_events(async |context| ::server::events::list(&context, asset).await)
            .await,
    )
}

/// One event, and what the person may do with it.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events/view")]
pub(crate) async fn event_view(id: domain::event::EventId) -> ServerFnResult<EventsOutcome> {
    Ok(server_side::with_events(async |context| ::server::events::view(&context, id).await).await)
}

/// What the log form needs: each meter's latest reading, and whether the person may keep a
/// reading that doesn't fit.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events/log-context")]
pub(crate) async fn event_log_context(
    asset: domain::asset::AssetId,
) -> ServerFnResult<EventsOutcome> {
    Ok(server_side::with_events(async |context| {
        ::server::events::log_context(&context, asset).await
    })
    .await)
}

/// Logs a fuel-up or reading, as a draft.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events/add")]
pub(crate) async fn add_event(input: domain::event::EventInput) -> ServerFnResult<EventsOutcome> {
    Ok(
        server_side::with_events(async |context| ::server::events::add(&context, input).await)
            .await,
    )
}

/// Changes a draft.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events/edit")]
pub(crate) async fn edit_event(
    id: domain::event::EventId,
    input: domain::event::EventInput,
) -> ServerFnResult<EventsOutcome> {
    Ok(
        server_side::with_events(async |context| ::server::events::edit(&context, id, input).await)
            .await,
    )
}

/// **Finalize now**: locks a draft.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events/finalize")]
pub(crate) async fn finalize_event(id: domain::event::EventId) -> ServerFnResult<EventsOutcome> {
    Ok(
        server_side::with_events(async |context| {
            ::server::events::finalize_now(&context, id).await
        })
        .await,
    )
}

/// Deletes a draft.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events/delete")]
pub(crate) async fn delete_event(id: domain::event::EventId) -> ServerFnResult<EventsOutcome> {
    Ok(
        server_side::with_events(async |context| ::server::events::delete(&context, id).await)
            .await,
    )
}

/// Corrects a finalized event with a new one, and a reason.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events/correct")]
pub(crate) async fn correct_event(
    original: domain::event::EventId,
    input: domain::event::EventInput,
    reason: String,
) -> ServerFnResult<EventsOutcome> {
    Ok(server_side::with_events(async |context| {
        ::server::events::correct(&context, original, input, &reason).await
    })
    .await)
}

/// **Finish**: locks a maintenance or repair draft once it passes Finish's checks (every
/// outstanding squawk signed off or deferred in it).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`EventsOutcome`] values.
#[post("/api/v1/events/finish")]
pub(crate) async fn finish_event(id: domain::event::EventId) -> ServerFnResult<EventsOutcome> {
    Ok(
        server_side::with_events(async |context| ::server::events::finish(&context, id).await)
            .await,
    )
}

/// One vehicle's squawks, newest first (milestone 7).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`SquawksOutcome`] values.
#[post("/api/v1/squawks")]
pub(crate) async fn vehicle_squawks(
    asset: domain::asset::AssetId,
) -> ServerFnResult<SquawksOutcome> {
    Ok(
        server_side::with_squawks(async |context| ::server::squawks::list(&context, asset).await)
            .await,
    )
}

/// One squawk, with its history.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`SquawksOutcome`] values.
#[post("/api/v1/squawks/view")]
pub(crate) async fn squawk_view(id: domain::squawk::SquawkId) -> ServerFnResult<SquawksOutcome> {
    Ok(
        server_side::with_squawks(async |context| ::server::squawks::view(&context, id).await)
            .await,
    )
}

/// Opens a squawk.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`SquawksOutcome`] values.
#[post("/api/v1/squawks/open")]
pub(crate) async fn open_squawk(input: domain::api::SquawkInput) -> ServerFnResult<SquawksOutcome> {
    Ok(
        server_side::with_squawks(async |context| ::server::squawks::open(&context, input).await)
            .await,
    )
}

/// Changes a squawk no job has dealt with yet.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`SquawksOutcome`] values.
#[post("/api/v1/squawks/edit")]
pub(crate) async fn edit_squawk(
    id: domain::squawk::SquawkId,
    input: domain::api::SquawkInput,
) -> ServerFnResult<SquawksOutcome> {
    Ok(server_side::with_squawks(async |context| {
        ::server::squawks::edit(&context, id, input).await
    })
    .await)
}

/// Removes a squawk opened by mistake (no job has dealt with it yet).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`SquawksOutcome`] values.
#[post("/api/v1/squawks/delete")]
pub(crate) async fn delete_squawk(id: domain::squawk::SquawkId) -> ServerFnResult<SquawksOutcome> {
    Ok(
        server_side::with_squawks(async |context| ::server::squawks::delete(&context, id).await)
            .await,
    )
}

/// What's attached to something on a vehicle (an event's includes its tasks'), oldest first.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AttachmentsOutcome`] values.
#[post("/api/v1/attachments")]
pub(crate) async fn attachments(
    asset: domain::asset::AssetId,
    owner: domain::attachment::AttachmentOwner,
) -> ServerFnResult<AttachmentsOutcome> {
    Ok(server_side::with_attachments(async |context, _| {
        ::server::attachments::list(&context, asset, owner).await
    })
    .await)
}

/// Adds an attachment from files already uploaded (`domain::api::UPLOAD_PATH`).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AttachmentsOutcome`] values.
#[post("/api/v1/attachments/add")]
pub(crate) async fn add_attachment(
    input: domain::api::AttachmentInput,
) -> ServerFnResult<AttachmentsOutcome> {
    Ok(server_side::with_attachments(async |context, store| {
        ::server::attachments::add(
            &context,
            &storage::files::Files::Folder(store.clone()),
            input,
        )
        .await
    })
    .await)
}

/// Moves an attachment to another task of its event (or to the event itself).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AttachmentsOutcome`] values.
#[post("/api/v1/attachments/move")]
pub(crate) async fn move_attachment(
    id: domain::attachment::AttachmentId,
    task: Option<u16>,
) -> ServerFnResult<AttachmentsOutcome> {
    Ok(server_side::with_attachments(async |context, _| {
        ::server::attachments::move_to(&context, id, task).await
    })
    .await)
}

/// Removes an attachment.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`AttachmentsOutcome`] values.
#[post("/api/v1/attachments/delete")]
pub(crate) async fn remove_attachment(
    id: domain::attachment::AttachmentId,
) -> ServerFnResult<AttachmentsOutcome> {
    Ok(server_side::with_attachments(async |context, _| {
        ::server::attachments::remove(&context, id).await
    })
    .await)
}

/// One vehicle's official documents and license plates, each document's status as of `today`
/// (the person's date).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DocumentsOutcome`] values.
#[post("/api/v1/documents")]
pub(crate) async fn documents(
    asset: domain::asset::AssetId,
    today: domain::dates::CalendarDate,
) -> ServerFnResult<DocumentsOutcome> {
    Ok(server_side::with_documents(async |context| {
        ::server::documents::list(&context, asset, &today).await
    })
    .await)
}

/// Adds an official document.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DocumentsOutcome`] values.
#[post("/api/v1/documents/add")]
pub(crate) async fn add_document(
    input: domain::api::DocumentInput,
) -> ServerFnResult<DocumentsOutcome> {
    Ok(server_side::with_documents(async |context| {
        ::server::documents::add_document(&context, input).await
    })
    .await)
}

/// Renews an official document: a new one that supersedes it.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DocumentsOutcome`] values.
#[post("/api/v1/documents/renew")]
pub(crate) async fn renew_document(
    previous: domain::document::AssetDocumentId,
    input: domain::api::DocumentInput,
) -> ServerFnResult<DocumentsOutcome> {
    Ok(server_side::with_documents(async |context| {
        ::server::documents::renew(&context, previous, input).await
    })
    .await)
}

/// Changes an official document.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DocumentsOutcome`] values.
#[post("/api/v1/documents/edit")]
pub(crate) async fn edit_document(
    id: domain::document::AssetDocumentId,
    input: domain::api::DocumentInput,
) -> ServerFnResult<DocumentsOutcome> {
    Ok(server_side::with_documents(async |context| {
        ::server::documents::edit_document(&context, id, input).await
    })
    .await)
}

/// Removes an official document (and its scans) that nothing renews.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DocumentsOutcome`] values.
#[post("/api/v1/documents/delete")]
pub(crate) async fn remove_document(
    id: domain::document::AssetDocumentId,
) -> ServerFnResult<DocumentsOutcome> {
    Ok(server_side::with_documents(async |context| {
        ::server::documents::remove_document(&context, id).await
    })
    .await)
}

/// Adds a license plate, retiring the current one.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DocumentsOutcome`] values.
#[post("/api/v1/plates/add")]
pub(crate) async fn add_plate(
    input: domain::api::PlateInput,
    today: domain::dates::CalendarDate,
) -> ServerFnResult<DocumentsOutcome> {
    Ok(server_side::with_documents(async |context| {
        ::server::documents::add_plate(&context, input, &today).await
    })
    .await)
}

/// Changes a license plate.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DocumentsOutcome`] values.
#[post("/api/v1/plates/edit")]
pub(crate) async fn edit_plate(
    id: domain::plate::LicensePlateId,
    input: domain::api::PlateInput,
) -> ServerFnResult<DocumentsOutcome> {
    Ok(server_side::with_documents(async |context| {
        ::server::documents::edit_plate(&context, id, input).await
    })
    .await)
}

/// Removes a license plate no registration names.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DocumentsOutcome`] values.
#[post("/api/v1/plates/delete")]
pub(crate) async fn remove_plate(
    id: domain::plate::LicensePlateId,
) -> ServerFnResult<DocumentsOutcome> {
    Ok(server_side::with_documents(async |context| {
        ::server::documents::remove_plate(&context, id).await
    })
    .await)
}

/// The reference documents (recalls and bulletins) the person can read, to link one to another
/// vehicle (#068).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ReferencesOutcome`] values.
#[post("/api/v1/references")]
pub(crate) async fn references() -> ServerFnResult<ReferencesOutcome> {
    Ok(
        server_side::with_references(async |context| ::server::references::list(&context).await)
            .await,
    )
}

/// One reference document.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ReferencesOutcome`] values.
#[post("/api/v1/references/one")]
pub(crate) async fn reference(
    id: domain::reference::ReferenceDocumentId,
) -> ServerFnResult<ReferencesOutcome> {
    Ok(
        server_side::with_references(async |context| {
            ::server::references::view(&context, id).await
        })
        .await,
    )
}

/// Adds a reference document, with its first vehicle's requirement for it.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ReferencesOutcome`] values.
#[post("/api/v1/references/add")]
pub(crate) async fn add_reference(
    input: domain::api::ReferenceInput,
    link: domain::api::ReferenceLink,
) -> ServerFnResult<ReferencesOutcome> {
    Ok(server_side::with_references(async |context| {
        ::server::references::add(&context, input, link).await
    })
    .await)
}

/// Changes a reference document.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ReferencesOutcome`] values.
#[post("/api/v1/references/edit")]
pub(crate) async fn edit_reference(
    id: domain::reference::ReferenceDocumentId,
    input: domain::api::ReferenceInput,
) -> ServerFnResult<ReferencesOutcome> {
    Ok(server_side::with_references(async |context| {
        ::server::references::edit(&context, id, input).await
    })
    .await)
}

/// Removes a reference document no requirement links (and its attachments).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ReferencesOutcome`] values.
#[post("/api/v1/references/delete")]
pub(crate) async fn remove_reference(
    id: domain::reference::ReferenceDocumentId,
) -> ServerFnResult<ReferencesOutcome> {
    Ok(server_side::with_references(async |context| {
        ::server::references::remove(&context, id).await
    })
    .await)
}

/// One vehicle's maintenance schedule: its requirements (each with when it was last done, and
/// when it comes due in the person's `zone`) and bundles.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/requirements")]
pub(crate) async fn vehicle_schedule(
    asset: domain::asset::AssetId,
    zone: domain::location::TimeZone,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::view(&context, asset, &zone).await
    })
    .await)
}

/// Adds a requirement.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/requirements/add")]
pub(crate) async fn add_requirement(
    requirement: domain::requirement::Requirement,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::add_requirement(&context, requirement).await
    })
    .await)
}

/// Changes a requirement.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/requirements/edit")]
pub(crate) async fn edit_requirement(
    id: domain::requirement::RequirementId,
    requirement: domain::requirement::Requirement,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::edit_requirement(&context, id, requirement).await
    })
    .await)
}

/// Removes a requirement no task has done.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/requirements/delete")]
pub(crate) async fn delete_requirement(
    id: domain::requirement::RequirementId,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::delete_requirement(&context, id).await
    })
    .await)
}

/// Adds a service bundle.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/requirements/bundles/add")]
pub(crate) async fn add_bundle(
    bundle: domain::requirement::Bundle,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::add_bundle(&context, bundle).await
    })
    .await)
}

/// Changes a service bundle.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/requirements/bundles/edit")]
pub(crate) async fn edit_bundle(
    id: domain::requirement::BundleId,
    bundle: domain::requirement::Bundle,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::edit_bundle(&context, id, bundle).await
    })
    .await)
}

/// Removes a service bundle.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/requirements/bundles/delete")]
pub(crate) async fn delete_bundle(
    id: domain::requirement::BundleId,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::delete_bundle(&context, id).await
    })
    .await)
}

/// Copies another vehicle's schedule onto one that has none yet (#031).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/requirements/copy")]
pub(crate) async fn copy_schedule(
    from: domain::asset::AssetId,
    to: domain::asset::AssetId,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::copy(&context, from, to).await
    })
    .await)
}

/// Adds a spec to its vehicle (#084).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/specs/add")]
pub(crate) async fn add_spec(spec: domain::spec::Spec) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::add_spec(&context, spec).await
    })
    .await)
}

/// Changes a spec, from its dialog or after a job (#084).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/specs/edit")]
pub(crate) async fn edit_spec(
    id: domain::spec::SpecId,
    spec: domain::spec::Spec,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::edit_spec(&context, id, spec).await
    })
    .await)
}

/// Removes a spec, unticking it on its vehicle's requirements (#084).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/specs/delete")]
pub(crate) async fn delete_spec(id: domain::spec::SpecId) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::schedule::delete_spec(&context, id).await
    })
    .await)
}

/// Adds a usage to its vehicle (#086).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/usages/add")]
pub(crate) async fn add_usage(usage: domain::usage::Usage) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::usages::add_usage(&context, usage).await
    })
    .await)
}

/// Changes a usage's name and the documents it needs (#086).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/usages/edit")]
pub(crate) async fn edit_usage(
    id: domain::usage::UsageId,
    usage: domain::usage::Usage,
) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::usages::edit_usage(&context, id, usage).await
    })
    .await)
}

/// Removes a usage (not the default), unticking it on requirements (#086).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ScheduleOutcome`] values.
#[post("/api/v1/usages/delete")]
pub(crate) async fn delete_usage(id: domain::usage::UsageId) -> ServerFnResult<ScheduleOutcome> {
    Ok(server_side::with_schedule(async |context| {
        ::server::usages::delete_usage(&context, id).await
    })
    .await)
}

/// A vehicle's readiness for each of its usages, in the person's `zone` (#086).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`ReadinessOutcome`] values.
#[post("/api/v1/readiness")]
pub(crate) async fn vehicle_readiness(
    asset: domain::asset::AssetId,
    zone: domain::location::TimeZone,
) -> ServerFnResult<ReadinessOutcome> {
    Ok(server_side::with_readiness(async |context| {
        ::server::readiness::view(&context, asset, &zone).await
    })
    .await)
}

/// The Templates screen (#084).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[get("/api/v1/templates")]
pub(crate) async fn list_templates() -> ServerFnResult<TemplatesOutcome> {
    Ok(
        server_side::with_templates(async |context| ::server::templates::list(&context).await)
            .await,
    )
}

/// Saves a vehicle's schedule as a template named `name` (#084).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`TemplatesOutcome`] values.
#[post("/api/v1/templates/save")]
pub(crate) async fn save_template(
    from: domain::asset::AssetId,
    name: domain::label::Label,
) -> ServerFnResult<TemplatesOutcome> {
    Ok(server_side::with_templates(async |context| {
        ::server::templates::save(&context, from, name).await
    })
    .await)
}

/// Applies a template to a vehicle with no schedule yet (#084).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`TemplatesOutcome`] values.
#[post("/api/v1/templates/apply")]
pub(crate) async fn apply_template(
    id: domain::template::TemplateId,
    to: domain::asset::AssetId,
) -> ServerFnResult<TemplatesOutcome> {
    Ok(server_side::with_templates(async |context| {
        ::server::templates::apply(&context, id, to).await
    })
    .await)
}

/// Renames a template (the household's Admin).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`TemplatesOutcome`] values.
#[post("/api/v1/templates/rename")]
pub(crate) async fn rename_template(
    id: domain::template::TemplateId,
    name: domain::label::Label,
) -> ServerFnResult<TemplatesOutcome> {
    Ok(server_side::with_templates(async |context| {
        ::server::templates::rename(&context, id, name).await
    })
    .await)
}

/// Removes a template (the household's Admin).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`TemplatesOutcome`] values.
#[post("/api/v1/templates/delete")]
pub(crate) async fn delete_template(
    id: domain::template::TemplateId,
) -> ServerFnResult<TemplatesOutcome> {
    Ok(
        server_side::with_templates(async |context| {
            ::server::templates::delete(&context, id).await
        })
        .await,
    )
}

/// Manage → Vehicle types: the household's types and templates (phaseplan-6.md 3e, #090).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[get("/api/v1/vehicle-types")]
pub(crate) async fn list_vehicle_types() -> ServerFnResult<domain::api::TypesOutcome> {
    Ok(
        server_side::with_types(async |context| ::server::vehicle_types::list(&context).await)
            .await,
    )
}

/// Adds a vehicle type (the household's Admin, in Admin mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `TypesOutcome` values.
#[post("/api/v1/vehicle-types/add")]
pub(crate) async fn add_vehicle_type(
    kept: domain::vehicle_type::VehicleType,
) -> ServerFnResult<domain::api::TypesOutcome> {
    Ok(
        server_side::with_types(async |context| ::server::vehicle_types::add(&context, kept).await)
            .await,
    )
}

/// Changes a vehicle type (the household's Admin, in Admin mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `TypesOutcome` values.
#[post("/api/v1/vehicle-types/edit")]
pub(crate) async fn edit_vehicle_type(
    id: domain::vehicle_type::VehicleTypeId,
    kept: domain::vehicle_type::VehicleType,
) -> ServerFnResult<domain::api::TypesOutcome> {
    Ok(server_side::with_types(async |context| {
        ::server::vehicle_types::edit(&context, id, kept).await
    })
    .await)
}

/// Removes a vehicle type (the household's Admin, in Admin mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `TypesOutcome` values.
#[post("/api/v1/vehicle-types/delete")]
pub(crate) async fn delete_vehicle_type(
    id: domain::vehicle_type::VehicleTypeId,
) -> ServerFnResult<domain::api::TypesOutcome> {
    Ok(
        server_side::with_types(async |context| {
            ::server::vehicle_types::delete(&context, id).await
        })
        .await,
    )
}

/// Settings → Labor rates: the household's rate and shops (phaseplan-6.md 2f).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[get("/api/v1/shops")]
pub(crate) async fn list_shops() -> ServerFnResult<domain::api::ShopsOutcome> {
    Ok(server_side::with_shops(async |context| ::server::shops::list(&context).await).await)
}

/// Adds a shop (a Maintainer or higher, in that mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `ShopsOutcome` values.
#[post("/api/v1/shops/add")]
pub(crate) async fn add_shop(
    shop: domain::shop::Shop,
) -> ServerFnResult<domain::api::ShopsOutcome> {
    Ok(server_side::with_shops(async |context| ::server::shops::add(&context, shop).await).await)
}

/// Changes a shop (a Maintainer or higher, in that mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `ShopsOutcome` values.
#[post("/api/v1/shops/edit")]
pub(crate) async fn edit_shop(
    id: domain::shop::ShopId,
    shop: domain::shop::Shop,
) -> ServerFnResult<domain::api::ShopsOutcome> {
    Ok(
        server_side::with_shops(async |context| ::server::shops::edit(&context, id, shop).await)
            .await,
    )
}

/// Removes a shop (a Maintainer or higher, in that mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `ShopsOutcome` values.
#[post("/api/v1/shops/delete")]
pub(crate) async fn delete_shop(
    id: domain::shop::ShopId,
) -> ServerFnResult<domain::api::ShopsOutcome> {
    Ok(server_side::with_shops(async |context| ::server::shops::delete(&context, id).await).await)
}

/// Sets the household's labor rate, or clears it (a Maintainer or higher, in that mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `ShopsOutcome` values.
#[post("/api/v1/shops/rate")]
pub(crate) async fn set_labor_rate(
    rate: Option<domain::shop::LaborRate>,
) -> ServerFnResult<domain::api::ShopsOutcome> {
    Ok(server_side::with_shops(async |context| {
        ::server::shops::set_household_rate(&context, rate).await
    })
    .await)
}

/// Everyone, for the Users screen (Admin mode only).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[get("/api/v1/users")]
pub(crate) async fn list_users() -> ServerFnResult<UserAdminOutcome> {
    Ok(
        server_side::with_admin(async |context| ::server::user_admin::list_users(&context).await)
            .await,
    )
}

/// Adds a user with `role` on all vehicles; answers with their temporary password.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/users/add")]
pub(crate) async fn add_user(
    username: String,
    display_name: String,
    role: domain::access::Role,
) -> ServerFnResult<UserAdminOutcome> {
    Ok(server_side::with_admin(async |context| {
        ::server::user_admin::add_user(&context, &username, &display_name, role).await
    })
    .await)
}

/// Adds a user with an email address (phaseplan-6.md 4i, #072): they're emailed a "Create your
/// password" link instead of a temporary password (which is the answer if the link can't be
/// sent).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/users/add-by-email")]
pub(crate) async fn add_user_by_email(
    username: String,
    display_name: String,
    role: domain::access::Role,
    address: String,
) -> ServerFnResult<UserAdminOutcome> {
    Ok(server_side::with_admin(async |context| {
        ::server::email_links::add_user_by_email(
            &context,
            ::server::startup::email(),
            &username,
            &display_name,
            role,
            &address,
        )
        .await
    })
    .await)
}

/// Sends a new person another "Create your password" link (phaseplan-6.md 4i).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/users/send-link")]
pub(crate) async fn send_new_user_link(
    user: domain::user::UserId,
) -> ServerFnResult<UserAdminOutcome> {
    Ok(server_side::with_admin(async |context| {
        ::server::email_links::resend_new_user_link(&context, ::server::startup::email(), user)
            .await
    })
    .await)
}

/// Sets a user's role on all vehicles (`None` removes it).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/users/role")]
pub(crate) async fn set_user_role(
    user: domain::user::UserId,
    target: domain::access::GrantTarget,
    role: Option<domain::access::Role>,
) -> ServerFnResult<UserAdminOutcome> {
    Ok(server_side::with_admin(async |context| {
        ::server::user_admin::set_role(&context, user, target, role).await
    })
    .await)
}

/// Disables a user (signing them out everywhere) or enables them again.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/users/disabled")]
pub(crate) async fn set_user_disabled(
    user: domain::user::UserId,
    disabled: bool,
) -> ServerFnResult<UserAdminOutcome> {
    Ok(server_side::with_admin(async |context| {
        ::server::user_admin::set_disabled(&context, user, disabled).await
    })
    .await)
}

/// Gives a user a new temporary password and signs them out everywhere.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/users/reset-password")]
pub(crate) async fn reset_user_password(
    user: domain::user::UserId,
) -> ServerFnResult<UserAdminOutcome> {
    Ok(server_side::with_admin(async |context| {
        ::server::user_admin::reset_password(&context, user).await
    })
    .await)
}

/// Changes a person's username and display name (the household's Admin, in Admin mode; #44).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/users/rename")]
pub(crate) async fn rename_user(
    user: domain::user::UserId,
    username: String,
    display_name: String,
) -> ServerFnResult<UserAdminOutcome> {
    Ok(server_side::with_admin(async |context| {
        ::server::user_admin::rename(&context, user, &username, &display_name).await
    })
    .await)
}

/// Changes the signed-in person's own username and display name, when the household lets
/// people change their own (#091).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/me/rename")]
pub(crate) async fn rename_me(
    username: String,
    display_name: String,
) -> ServerFnResult<UserAdminOutcome> {
    let Some(database_id) = ::server::startup::database_id() else {
        return Ok(UserAdminOutcome::Unavailable);
    };
    Ok(server_side::with_admin(async |context| {
        ::server::user_admin::rename_me(&context, database_id.cast(), &username, &display_name)
            .await
    })
    .await)
}

/// Gives a person the household's custom role on all vehicles, a group, or one vehicle, in
/// place of what they had there (#091).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`UserAdminOutcome`] values.
#[post("/api/v1/users/custom-role")]
pub(crate) async fn set_user_custom_role(
    user: domain::user::UserId,
    target: domain::access::GrantTarget,
    custom: domain::custom_role::CustomRoleId,
) -> ServerFnResult<UserAdminOutcome> {
    Ok(server_side::with_admin(async |context| {
        ::server::user_admin::set_custom_role(&context, user, target, custom).await
    })
    .await)
}

/// Manage → Roles: the household's custom roles (phaseplan-6.md 4c, #091).
///
/// # Errors
///
/// Refused by the auth layer without a session; otherwise only transport errors.
#[get("/api/v1/roles")]
pub(crate) async fn list_custom_roles() -> ServerFnResult<domain::api::RolesOutcome> {
    Ok(server_side::with_roles(async |context| ::server::custom_roles::list(&context).await).await)
}

/// Imports an uploaded vehicle file with the choices made (phaseplan-6.md 6d; the household's
/// Admin, in Admin mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `ImportOutcome` values.
#[post("/api/v1/archive/import")]
pub(crate) async fn import_vehicle(
    upload: domain::api::UploadToken,
    choices: domain::archive::import::ImportChoices,
) -> ServerFnResult<domain::api::ImportOutcome> {
    Ok(server_side::with_import(async |context, store| {
        ::server::archive::import::import_vehicle(&context, store, &upload, choices).await
    })
    .await)
}

/// Reads another sheet of an uploaded workbook of fuel-ups (phaseplan-6.md 8d; a Maintainer on
/// the vehicle, in Maintainer mode or above).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `FuelImportOutcome` values.
#[post("/api/v1/fuel-import/read")]
pub(crate) async fn read_fuel_import(
    upload: domain::api::UploadToken,
    asset: domain::asset::AssetId,
    sheet: usize,
) -> ServerFnResult<domain::api::FuelImportOutcome> {
    Ok(server_side::with_fuel_import(async |context| {
        ::server::fuel_import::read(context, &upload, asset, sheet).await
    })
    .await)
}

/// What importing an uploaded file of fuel-ups with these settings would do.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `FuelImportOutcome` values.
#[post("/api/v1/fuel-import/check")]
pub(crate) async fn check_fuel_import(
    upload: domain::api::UploadToken,
    settings: domain::api::FuelImportSettings,
) -> ServerFnResult<domain::api::FuelImportOutcome> {
    Ok(server_side::with_fuel_import(async |context| {
        ::server::fuel_import::check(context, &upload, &settings).await
    })
    .await)
}

/// Imports an uploaded file's ready fuel-ups with these settings, together.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `FuelImportOutcome` values.
#[post("/api/v1/fuel-import/import")]
pub(crate) async fn import_fuel_ups(
    upload: domain::api::UploadToken,
    settings: domain::api::FuelImportSettings,
) -> ServerFnResult<domain::api::FuelImportOutcome> {
    Ok(server_side::with_fuel_import(async |context| {
        ::server::fuel_import::import(context, &upload, &settings).await
    })
    .await)
}

/// Cancels an uploaded file waiting to be imported (removes it).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `ImportOutcome` values.
#[post("/api/v1/archive/cancel")]
pub(crate) async fn cancel_import(
    upload: domain::api::UploadToken,
) -> ServerFnResult<domain::api::ImportOutcome> {
    Ok(server_side::with_import(async |context, store| {
        ::server::archive::import::cancel(&context, store, &upload)
    })
    .await)
}

/// Where making a household backup stands (phaseplan-6.md 6e; the household's Admin, in Admin
/// mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `BackupOutcome` values.
#[get("/api/v1/archive/backup-status")]
pub(crate) async fn backup_status() -> ServerFnResult<domain::api::BackupOutcome> {
    Ok(server_side::with_admin_files(
        domain::api::BackupOutcome::Unavailable,
        async |context, store| ::server::archive::backup::status(&context, store),
    )
    .await)
}

/// Starts making a household backup (in the background), its name dated in `zone`.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `BackupOutcome` values.
#[post("/api/v1/archive/backup")]
pub(crate) async fn start_backup(
    originals: bool,
    zone: domain::location::TimeZone,
) -> ServerFnResult<domain::api::BackupOutcome> {
    Ok(server_side::with_admin_files(
        domain::api::BackupOutcome::Unavailable,
        async |context, store| {
            let Some(database_id) = ::server::startup::database_id() else {
                return domain::api::BackupOutcome::Unavailable;
            };
            let request = ::server::archive::backup::BackupRequest {
                database_id,
                originals,
                zone: &zone,
                app: env!("CARGO_PKG_VERSION"),
                for_restore: None,
            };
            ::server::archive::backup::start(&context, store, request)
        },
    )
    .await)
}

/// Starts making the backup of what's here that must be downloaded before the backup
/// uploaded as `upload` replaces it (step ②).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `BackupOutcome` values.
#[post("/api/v1/archive/restore-prepare")]
pub(crate) async fn prepare_restore(
    upload: domain::api::UploadToken,
    zone: domain::location::TimeZone,
) -> ServerFnResult<domain::api::BackupOutcome> {
    Ok(server_side::with_admin_files(
        domain::api::BackupOutcome::Unavailable,
        async |context, store| {
            let Some(database_id) = ::server::startup::database_id() else {
                return domain::api::BackupOutcome::Unavailable;
            };
            let request = ::server::archive::backup::BackupRequest {
                database_id,
                originals: true,
                zone: &zone,
                app: env!("CARGO_PKG_VERSION"),
                for_restore: None,
            };
            ::server::archive::restore::prepare(&context, store, &upload, &request)
        },
    )
    .await)
}

/// Replaces everything here with the backup uploaded as `upload`, once its backup of now has
/// been downloaded and both sentences typed (`first`, `second`): starts it in the background.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `RestoreOutcome` values.
#[post("/api/v1/archive/restore")]
pub(crate) async fn replace_with_backup(
    upload: domain::api::UploadToken,
    first: String,
    second: String,
) -> ServerFnResult<domain::api::RestoreOutcome> {
    Ok(server_side::with_admin_files(
        domain::api::RestoreOutcome::Unavailable,
        async |context, store| {
            let actor = domain::access::Actor {
                user: context.admin.user,
                mode: context.admin.mode,
            };
            let Some(restore) = server_side::restore_context(store, Some(actor)) else {
                return domain::api::RestoreOutcome::Unavailable;
            };
            ::server::archive::restore::replace(&context, restore, &upload, &first, &second)
        },
    )
    .await)
}

/// Restores the backup uploaded as `upload` onto this fresh server, proved by the setup
/// `code` (wrong codes count against the sign-in limit, as for setup). A public path.
///
/// # Errors
///
/// Only transport errors.
#[post("/api/v1/archive/restore-at-setup")]
pub(crate) async fn restore_at_setup(
    code: Secret,
    upload: domain::api::UploadToken,
) -> ServerFnResult<domain::api::RestoreOutcome> {
    use domain::api::RestoreOutcome;
    let Some(store) = ::server::startup::file_store() else {
        return Ok(RestoreOutcome::Unavailable);
    };
    let now = server_side::now();
    let client_key = format!("setup:{}", server_side::client_key());
    if let Err(retry_after_millis) = ::server::startup::login_limiter().check(&[&client_key], now) {
        return Ok(RestoreOutcome::TooManyAttempts {
            retry_after_seconds: (retry_after_millis + 999) / 1000,
        });
    }
    let Some(restore) = server_side::restore_context(store, None) else {
        return Ok(RestoreOutcome::Unavailable);
    };
    let outcome = ::server::archive::restore::at_setup(restore, code.expose(), &upload).await;
    if outcome == RestoreOutcome::WrongCode {
        ::server::startup::login_limiter()
            .record_failure(&[&client_key], now)
            .await;
    }
    Ok(outcome)
}

/// How the restore of `upload` is going; its result is given once. A public path: the
/// restore ends every session, the asker's too, and the upload's token is the proof.
///
/// # Errors
///
/// Only transport errors.
#[post("/api/v1/archive/restore-status")]
#[cfg_attr(
    feature = "server",
    expect(
        clippy::unused_async,
        reason = "server functions must be async; this one only reads where the restore is"
    )
)]
pub(crate) async fn restore_status(
    upload: domain::api::UploadToken,
) -> ServerFnResult<domain::api::RestoreOutcome> {
    Ok(::server::archive::restore::status(&upload))
}

/// Adds a custom role (the household's Admin, in Admin mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `RolesOutcome` values.
#[post("/api/v1/roles/add")]
pub(crate) async fn add_custom_role(
    role: domain::custom_role::CustomRole,
) -> ServerFnResult<domain::api::RolesOutcome> {
    Ok(
        server_side::with_roles(async |context| ::server::custom_roles::add(&context, role).await)
            .await,
    )
}

/// Changes a custom role (the household's Admin, in Admin mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `RolesOutcome` values.
#[post("/api/v1/roles/edit")]
pub(crate) async fn edit_custom_role(
    id: domain::custom_role::CustomRoleId,
    role: domain::custom_role::CustomRole,
) -> ServerFnResult<domain::api::RolesOutcome> {
    Ok(server_side::with_roles(async |context| {
        ::server::custom_roles::edit(&context, id, role).await
    })
    .await)
}

/// Removes a custom role and its grants (the household's Admin, in Admin mode).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are `RolesOutcome` values.
#[post("/api/v1/roles/delete")]
pub(crate) async fn delete_custom_role(
    id: domain::custom_role::CustomRoleId,
) -> ServerFnResult<domain::api::RolesOutcome> {
    Ok(
        server_side::with_roles(async |context| ::server::custom_roles::delete(&context, id).await)
            .await,
    )
}

// --- Devices (phaseplan-3.md 2e, #073) ------------------------------------------------------

/// Your signed-in devices and browsers, this one marked.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DevicesOutcome`] values.
#[get("/api/v1/devices")]
pub(crate) async fn devices() -> ServerFnResult<DevicesOutcome> {
    Ok(
        server_side::with_signed_in_devices(async |database, signed_in, now| {
            ::server::devices::my_devices(database, signed_in, now).await
        })
        .await,
    )
}

/// Renames one of your devices.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DevicesOutcome`] values.
#[post("/api/v1/devices/rename")]
pub(crate) async fn rename_device(
    device: domain::id::DeviceId,
    name: String,
) -> ServerFnResult<DevicesOutcome> {
    Ok(
        server_side::with_signed_in_devices(async |database, signed_in, now| {
            ::server::devices::rename(database, signed_in, device, &name, now).await
        })
        .await,
    )
}

/// Signs out one of your devices (not this one).
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DevicesOutcome`] values.
#[post("/api/v1/devices/sign-out")]
pub(crate) async fn sign_out_device(
    device: domain::id::DeviceId,
) -> ServerFnResult<DevicesOutcome> {
    Ok(
        server_side::with_signed_in_devices(async |database, signed_in, now| {
            ::server::devices::sign_out(database, signed_in, device, now).await
        })
        .await,
    )
}

/// Signs out all your devices except this one.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DevicesOutcome`] values.
#[post("/api/v1/devices/sign-out-others")]
pub(crate) async fn sign_out_other_devices() -> ServerFnResult<DevicesOutcome> {
    Ok(
        server_side::with_signed_in_devices(async |database, signed_in, now| {
            ::server::devices::sign_out_others(database, signed_in, now).await
        })
        .await,
    )
}

/// This desktop was just unlocked after `count` wrong PINs or passwords, the last at `last_at`
/// (phaseplan-3.md 3d): the household Admin sees it in Messages.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DevicesOutcome`] values.
#[post("/api/v1/devices/failed-unlocks")]
pub(crate) async fn report_failed_unlocks(
    count: u32,
    last_at: domain::time::UnixMillis,
) -> ServerFnResult<DevicesOutcome> {
    Ok(
        server_side::with_signed_in_devices(async |database, signed_in, now| {
            ::server::devices::report_failed_unlocks(database, signed_in, count, last_at, now).await
        })
        .await,
    )
}

/// The next page of changes after `cursor` for this desktop's copy (phaseplan-3.md 4b, decision
/// #075): paired desktops only, and only if `schema` is the server's schema version.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PullOutcome`] values.
#[post("/api/v1/sync/pull")]
pub(crate) async fn pull(cursor: u64, schema: i64) -> ServerFnResult<PullOutcome> {
    Ok(
        server_side::with_pull(async |database, database_id, signed_in| {
            ::server::sync::pull(database, database_id, signed_in, cursor, schema).await
        })
        .await,
    )
}

/// Sends this desktop's outbox, oldest first (phaseplan-3.md 5c, decision #076): paired desktops
/// only, and only if `schema` is the server's schema version. Each operation runs through the
/// same server function as an online save; the answer says which were applied, which were
/// refused and why, and why the server stopped early, if it did.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`PushOutcome`] values.
#[post("/api/v1/sync/push")]
pub(crate) async fn push(
    schema: i64,
    operations: Vec<domain::operation::Operation>,
) -> ServerFnResult<PushOutcome> {
    Ok(server_side::with_push(async |context| {
        ::server::sync::push(&context, schema, &operations).await
    })
    .await)
}

/// A person's signed-in devices: the household Admin, in Admin mode.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DevicesOutcome`] values.
#[post("/api/v1/users/devices")]
pub(crate) async fn user_devices(user: domain::user::UserId) -> ServerFnResult<DevicesOutcome> {
    Ok(server_side::with_admin_devices(async |context| {
        ::server::devices::devices_of(&context, user).await
    })
    .await)
}

/// Signs out one of a person's devices, or all of them (`device` `None`): the household
/// Admin, in Admin mode.
///
/// # Errors
///
/// Refused by the auth layer without a session; refusals are [`DevicesOutcome`] values.
#[post("/api/v1/users/devices/sign-out")]
pub(crate) async fn sign_out_user_devices(
    user: domain::user::UserId,
    device: Option<domain::id::DeviceId>,
) -> ServerFnResult<DevicesOutcome> {
    Ok(server_side::with_admin_devices(async |context| {
        ::server::devices::admin_sign_out(&context, user, device).await
    })
    .await)
}

/// Server-side helpers for the server functions above: the current request's signed-in
/// user and client, and the session cookie.
#[cfg(feature = "server")]
mod server_side {
    use dioxus::prelude::dioxus_fullstack::FullstackContext;
    use dioxus::prelude::dioxus_server::http::HeaderValue;
    use dioxus::prelude::dioxus_server::http::header::SET_COOKIE;
    use domain::api::SessionInfo;
    use domain::time::{Clock, UnixMillis};
    use server::sessions::{IDLE_LIFETIME_MILLIS, SignedIn};

    use crate::logging::SystemClock;

    pub(super) fn now() -> UnixMillis {
        SystemClock.now()
    }

    /// The signed-in user the auth layer attached to this request.
    pub(super) fn signed_in() -> Option<SignedIn> {
        FullstackContext::current()?.extension::<SignedIn>()
    }

    /// A recovery's or reset's answer; signed in, it sets the session cookie.
    pub(super) fn recovery_outcome(
        result: Result<(server::sessions::SessionToken, SignedIn), server::recovery::RecoveryError>,
        want_token: bool,
    ) -> domain::api::RecoveryOutcome {
        use domain::api::RecoveryOutcome;
        use server::recovery::RecoveryError;
        match result {
            Ok((token, signed_in)) => {
                set_session_cookie(Some(token.as_str()));
                RecoveryOutcome::SignedIn {
                    session: session_info(&signed_in),
                    token: want_token.then(|| domain::secret::Secret::new(token.as_str())),
                }
            }
            Err(RecoveryError::WrongCode) => RecoveryOutcome::WrongCode,
            Err(RecoveryError::RateLimited(millis)) => RecoveryOutcome::TooManyAttempts {
                retry_after_seconds: (millis + 999) / 1000,
            },
            Err(RecoveryError::InvalidPassword(reason)) => {
                RecoveryOutcome::InvalidPassword { reason }
            }
            Err(RecoveryError::Unavailable) => RecoveryOutcome::Unavailable,
        }
    }

    /// Where the request came from, for the login limit: the address the trusted proxies
    /// (`tailscale serve`) put in `X-Forwarded-For`, never one the client wrote itself
    /// (`server::client_address`, decision #071).
    pub(super) fn client_key() -> String {
        let forwarded_for = FullstackContext::current().and_then(|context| {
            context
                .parts_mut()
                .headers
                .get_all("x-forwarded-for")
                .iter()
                .filter_map(|value| value.to_str().ok())
                .map(str::to_owned)
                .reduce(|all, next| format!("{all},{next}"))
        });
        server::client_address::client_from_forwarded(
            forwarded_for.as_deref(),
            server::client_address::proxy_hops(),
        )
    }

    /// The request's `User-Agent`, if it sent one (to name a browser; phaseplan-3.md 2e).
    pub(super) fn user_agent() -> Option<String> {
        FullstackContext::current().and_then(|context| {
            context
                .parts_mut()
                .headers
                .get("user-agent")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        })
    }

    /// Sets the session cookie to `token`, or clears it with `None`.
    pub(super) fn set_session_cookie(token: Option<&str>) {
        let name = server::auth::session_cookie_name();
        // HttpOnly: scripts can't read it. Secure: HTTPS only (tailscale serve; browsers also
        // allow it on localhost). SameSite=Strict: never sent from other sites' pages.
        let cookie = match token {
            Some(token) => format!(
                "{name}={token}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age={}",
                IDLE_LIFETIME_MILLIS / 1000
            ),
            None => format!("{name}=; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=0"),
        };
        if let (Some(context), Ok(value)) =
            (FullstackContext::current(), HeaderValue::from_str(&cookie))
        {
            context.add_response_header(SET_COOKIE, value);
        }
    }

    /// Runs `action` as the signed-in user in an Admin context, or answers that it's
    /// unavailable (no database) or not allowed (not signed in).
    pub(super) async fn with_admin(
        action: impl AsyncFnOnce(server::user_admin::AdminContext<'_>) -> domain::api::UserAdminOutcome,
    ) -> domain::api::UserAdminOutcome {
        let Some(database) = server::startup::database() else {
            return domain::api::UserAdminOutcome::Unavailable;
        };
        let Some(admin) = signed_in() else {
            return domain::api::UserAdminOutcome::NotAllowed;
        };
        let context = server::user_admin::AdminContext {
            database,
            admin: &admin,
            health: server::health::current(),
            clock: &SystemClock,
        };
        action(context).await
    }

    /// Runs `action` as the signed-in user, with the file store and the place data, for
    /// importing fuel-ups, or answers that it's unavailable.
    pub(super) async fn with_fuel_import(
        action: impl AsyncFnOnce(
            server::fuel_import::FuelImportContext<'_>,
        ) -> domain::api::FuelImportOutcome,
    ) -> domain::api::FuelImportOutcome {
        let (Some(database), Some(database_id), Some(store), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            server::startup::file_store(),
            signed_in(),
        ) else {
            return domain::api::FuelImportOutcome::Unavailable;
        };
        let assets = assets_context(database, database_id, &user);
        let context = server::fuel_import::FuelImportContext {
            assets: &assets,
            store,
            geocoder: server::places::geocoder(),
        };
        action(context).await
    }

    /// Runs `action` as the signed-in user, with the file store, for an import, or answers
    /// that it's unavailable.
    pub(super) async fn with_import(
        action: impl AsyncFnOnce(
            server::user_admin::AdminContext<'_>,
            &storage::files::FileStore,
        ) -> domain::api::ImportOutcome,
    ) -> domain::api::ImportOutcome {
        let (Some(database), Some(store), Some(person)) = (
            server::startup::database(),
            server::startup::file_store(),
            signed_in(),
        ) else {
            return domain::api::ImportOutcome::Unavailable;
        };
        let context = server::user_admin::AdminContext {
            database,
            admin: &person,
            health: server::health::current(),
            clock: &SystemClock,
        };
        action(context, store).await
    }

    /// Runs `action` as the signed-in user, with the file store, for a backup or restore, or
    /// answers `unavailable`.
    pub(super) async fn with_admin_files<T>(
        unavailable: T,
        action: impl AsyncFnOnce(server::user_admin::AdminContext<'_>, &storage::files::FileStore) -> T,
    ) -> T {
        let (Some(database), Some(store), Some(person)) = (
            server::startup::database(),
            server::startup::file_store(),
            signed_in(),
        ) else {
            return unavailable;
        };
        let context = server::user_admin::AdminContext {
            database,
            admin: &person,
            health: server::health::current(),
            clock: &SystemClock,
        };
        action(context, store).await
    }

    /// What a restore runs with (it runs in the background), as `actor`.
    pub(super) fn restore_context(
        store: &storage::files::FileStore,
        actor: Option<domain::access::Actor>,
    ) -> Option<server::archive::restore::RestoreContext> {
        Some(server::archive::restore::RestoreContext {
            database: server::startup::database()?.clone(),
            store: store.clone(),
            health: server::health::current(),
            clock: std::sync::Arc::new(SystemClock),
            device: server::startup::server_device()?,
            actor,
        })
    }

    /// Runs `action` as the signed-in user for a custom roles request, or answers that it's
    /// unavailable (no database, or nobody signed in).
    pub(super) async fn with_roles(
        action: impl AsyncFnOnce(server::user_admin::AdminContext<'_>) -> domain::api::RolesOutcome,
    ) -> domain::api::RolesOutcome {
        let (Some(database), Some(person)) = (server::startup::database(), signed_in()) else {
            return domain::api::RolesOutcome::Unavailable;
        };
        let context = server::user_admin::AdminContext {
            database,
            admin: &person,
            health: server::health::current(),
            clock: &SystemClock,
        };
        action(context).await
    }

    /// Runs `action` with the database, the signed-in user, and now, or answers that it's
    /// unavailable or not signed in (phaseplan-3.md 2e).
    pub(super) async fn with_signed_in_devices(
        action: impl AsyncFnOnce(
            &storage::Database,
            &SignedIn,
            UnixMillis,
        ) -> domain::api::DevicesOutcome,
    ) -> domain::api::DevicesOutcome {
        let Some(database) = server::startup::database() else {
            return domain::api::DevicesOutcome::Unavailable;
        };
        let Some(signed_in) = signed_in() else {
            return domain::api::DevicesOutcome::NotSignedIn;
        };
        action(database, &signed_in, now()).await
    }

    /// For a pull: the database, its ID, and who's asking (refusals as [`PullOutcome`]).
    pub(super) async fn with_pull(
        action: impl AsyncFnOnce(
            &storage::Database,
            domain::id::DatabaseId,
            &SignedIn,
        ) -> domain::sync::PullOutcome,
    ) -> domain::sync::PullOutcome {
        let (Some(database), Some(database_id)) =
            (server::startup::database(), server::startup::database_id())
        else {
            return domain::sync::PullOutcome::Unavailable;
        };
        let Some(signed_in) = signed_in() else {
            return domain::sync::PullOutcome::NotSignedIn;
        };
        // An unhealthy server serves no pages (7b, #078): what it has may be damaged.
        if !server::health::current().is_healthy() {
            return domain::sync::PullOutcome::Unhealthy;
        }
        action(database, database_id, &signed_in).await
    }

    /// Runs `action` with what a push needs, or answers why it can't (no database, or nobody
    /// signed in).
    pub(super) async fn with_push(
        action: impl AsyncFnOnce(server::sync::PushContext<'_>) -> domain::sync::PushOutcome,
    ) -> domain::sync::PushOutcome {
        let (Some(database), Some(database_id)) =
            (server::startup::database(), server::startup::database_id())
        else {
            return domain::sync::PushOutcome::Unavailable;
        };
        let Some(user) = signed_in() else {
            return domain::sync::PushOutcome::NotSignedIn;
        };
        // Adding a photo or document needs the server's files.
        let files = server::startup::file_store()
            .cloned()
            .map(storage::files::Files::Folder);
        let context = server::sync::PushContext {
            database,
            database_id,
            user: &user,
            health: server::health::current(),
            clock: &SystemClock,
            files: files.as_ref(),
        };
        action(context).await
    }

    /// As [`with_admin`], for the Admin's view of a person's devices.
    pub(super) async fn with_admin_devices(
        action: impl AsyncFnOnce(server::user_admin::AdminContext<'_>) -> domain::api::DevicesOutcome,
    ) -> domain::api::DevicesOutcome {
        let Some(database) = server::startup::database() else {
            return domain::api::DevicesOutcome::Unavailable;
        };
        let Some(admin) = signed_in() else {
            return domain::api::DevicesOutcome::NotAllowed;
        };
        let context = server::user_admin::AdminContext {
            database,
            admin: &admin,
            health: server::health::current(),
            clock: &SystemClock,
        };
        action(context).await
    }

    /// Runs `action` with the signed-in user's preferences context, or answers that it's
    /// unavailable (no database, or not signed in).
    pub(super) async fn with_preferences(
        action: impl AsyncFnOnce(
            server::preferences::PreferencesContext<'_>,
        ) -> domain::api::PreferencesOutcome,
    ) -> domain::api::PreferencesOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::PreferencesOutcome::Unavailable;
        };
        let context = server::preferences::PreferencesContext {
            database,
            database_id,
            user: &user,
            health: server::health::current(),
            clock: &SystemClock,
            origin: ::server::origin::Origin::Online,
        };
        action(context).await
    }

    /// Runs `action` with the signed-in person's message center context, or answers that it's
    /// unavailable (no database, or nobody signed in).
    pub(super) async fn with_messages(
        action: impl AsyncFnOnce(server::messages::MessagesContext<'_>) -> domain::api::InboxOutcome,
    ) -> domain::api::InboxOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::InboxOutcome::Unavailable;
        };
        let context = server::messages::MessagesContext {
            database,
            database_id,
            user: &user,
            health: server::health::current(),
            problem: server::health::unhealthy_since(),
            clock: &SystemClock,
            timers: server::startup::timers(),
        };
        action(context).await
    }

    /// Runs `action` with the signed-in person's vehicles context, or answers that it's
    /// unavailable (no database, or nobody signed in).
    pub(super) async fn with_assets(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::AssetsOutcome,
    ) -> domain::api::AssetsOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::AssetsOutcome::Unavailable;
        };
        let context = server::assets::AssetsContext {
            database,
            database_id,
            user: &user,
            health: server::health::current(),
            clock: &SystemClock,
            origin: ::server::origin::Origin::Online,
        };
        action(context).await
    }

    /// Runs `action` with the signed-in person's vehicles context for an events request, or
    /// answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_events(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::EventsOutcome,
    ) -> domain::api::EventsOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::EventsOutcome::Unavailable;
        };
        let context = server::assets::AssetsContext {
            database,
            database_id,
            user: &user,
            health: server::health::current(),
            clock: &SystemClock,
            origin: ::server::origin::Origin::Online,
        };
        action(context).await
    }

    /// The signed-in person's vehicles context.
    fn assets_context<'a>(
        database: &'a storage::Database,
        database_id: domain::id::DatabaseId,
        user: &'a SignedIn,
    ) -> server::assets::AssetsContext<'a> {
        server::assets::AssetsContext {
            database,
            database_id,
            user,
            health: server::health::current(),
            clock: &SystemClock,
            origin: ::server::origin::Origin::Online,
        }
    }

    /// Runs `action` with the signed-in person's vehicles context for a squawks request, or
    /// answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_squawks(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::SquawksOutcome,
    ) -> domain::api::SquawksOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::SquawksOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context and the file store for an
    /// attachments request, or answers that it's unavailable (no database or files folder, or
    /// nobody signed in).
    pub(super) async fn with_attachments(
        action: impl AsyncFnOnce(
            server::assets::AssetsContext<'_>,
            &'static storage::files::FileStore,
        ) -> domain::api::AttachmentsOutcome,
    ) -> domain::api::AttachmentsOutcome {
        let (Some(database), Some(database_id), Some(user), Some(store)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
            server::startup::file_store(),
        ) else {
            return domain::api::AttachmentsOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user), store).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a documents request, or
    /// answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_documents(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::DocumentsOutcome,
    ) -> domain::api::DocumentsOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::DocumentsOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a reference documents
    /// request, or answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_references(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::ReferencesOutcome,
    ) -> domain::api::ReferencesOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::ReferencesOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a schedule request, or
    /// answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_schedule(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::ScheduleOutcome,
    ) -> domain::api::ScheduleOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::ScheduleOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a fuel economy request,
    /// or answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_fuel(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::FuelOutcome,
    ) -> domain::api::FuelOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::FuelOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a report, or answers that
    /// it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_report(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::ReportOutcome,
    ) -> domain::api::ReportOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::ReportOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a readiness request, or
    /// answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_readiness(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::ReadinessOutcome,
    ) -> domain::api::ReadinessOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::ReadinessOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a templates request, or
    /// answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_templates(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::TemplatesOutcome,
    ) -> domain::api::TemplatesOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::TemplatesOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a shops or labor rate
    /// request, or answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_shops(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::ShopsOutcome,
    ) -> domain::api::ShopsOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::ShopsOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a vehicle types request,
    /// or answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_types(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::TypesOutcome,
    ) -> domain::api::TypesOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::TypesOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for a "what's due" request,
    /// or answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_due(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::DueOutcome,
    ) -> domain::api::DueOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::DueOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's vehicles context for Due & squawks, or
    /// answers that it's unavailable (no database, or nobody signed in).
    pub(super) async fn with_fleet(
        action: impl AsyncFnOnce(server::assets::AssetsContext<'_>) -> domain::api::FleetOutcome,
    ) -> domain::api::FleetOutcome {
        let (Some(database), Some(database_id), Some(user)) = (
            server::startup::database(),
            server::startup::database_id(),
            signed_in(),
        ) else {
            return domain::api::FleetOutcome::Unavailable;
        };
        action(assets_context(database, database_id, &user)).await
    }

    /// Runs `action` with the signed-in person's places context, or answers that it's
    /// unavailable (no database, or nobody signed in).
    pub(super) async fn with_places(
        action: impl AsyncFnOnce(server::places::PlacesContext<'_>) -> domain::api::PlacesOutcome,
    ) -> domain::api::PlacesOutcome {
        let (Some(database), Some(user)) = (server::startup::database(), signed_in()) else {
            return domain::api::PlacesOutcome::Unavailable;
        };
        let context = server::places::PlacesContext {
            database,
            user: &user,
            health: server::health::current(),
            clock: &SystemClock,
            origin: ::server::origin::Origin::Online,
            geocoder: server::places::geocoder(),
        };
        action(context).await
    }

    /// An Admin-mode PIN refusal as the app sees it.
    pub(super) const fn admin_pin_outcome(
        error: server::admin_pin::AdminPinError,
    ) -> domain::api::AdminPinOutcome {
        use domain::api::AdminPinOutcome;
        use server::admin_pin::AdminPinError;
        match error {
            AdminPinError::NotAllowed => AdminPinOutcome::NotAllowed,
            AdminPinError::WrongPassword => AdminPinOutcome::WrongPassword,
            AdminPinError::Invalid(reason) => AdminPinOutcome::Invalid { reason },
            AdminPinError::Unavailable => AdminPinOutcome::Unavailable,
        }
    }

    pub(super) fn session_info(signed_in: &SignedIn) -> SessionInfo {
        SessionInfo {
            username: signed_in.username.clone(),
            display_name: signed_in.display_name.clone(),
            must_change_password: signed_in.must_change_password,
            mode: signed_in.mode,
            available_modes: signed_in.available_modes(),
            timers: server::startup::timers(),
        }
    }
}

/// Tests of the auth coverage guarantee: every registered server function is under
/// `/api/` and refuses unauthenticated requests. Server-only (the registry and router
/// exist only with the `server` feature); CI runs them with `--features server`.
#[cfg(all(test, feature = "server"))]
mod tests {
    use dioxus::prelude::dioxus_server::FullstackState;
    use dioxus::prelude::dioxus_server::axum::Router;
    use dioxus::prelude::dioxus_server::axum::body::Body;
    use dioxus::prelude::dioxus_server::http::{Request, StatusCode};
    use dioxus::prelude::{DioxusRouterExt, ServeConfig, ServerFunction};
    use domain::api::API_PATH_PREFIX;
    use tower::ServiceExt;

    use crate::ui::App;

    #[test]
    fn every_server_function_is_under_api_prefix() {
        let functions = ServerFunction::collect();
        assert!(!functions.is_empty(), "no server functions registered");
        for function in functions {
            assert!(
                function.path().starts_with(API_PATH_PREFIX),
                "{} {} is outside {API_PATH_PREFIX}, so the auth layer wouldn't guard it",
                function.method(),
                function.path()
            );
        }
    }

    #[test]
    fn every_public_path_is_a_real_server_function() {
        // A typo in the public list would silently leave a function protected, or worse,
        // name a path that a future function could take over unprotected.
        let registered: Vec<&str> = ServerFunction::collect()
            .into_iter()
            .map(ServerFunction::path)
            .collect();
        for public in ::server::auth::PUBLIC_API_PATHS {
            assert!(
                registered.contains(public),
                "{public} isn't a registered server function"
            );
        }
    }

    #[tokio::test]
    async fn every_server_function_rejects_unauthenticated_requests() {
        // The real server-function routes, behind the real auth layer.
        let server_functions =
            Router::<FullstackState>::new().serve_api_application(ServeConfig::new(), App);
        let guarded = ::server::auth::protect(
            server_functions,
            // A session source with no database: nothing can be signed in.
            ::server::auth::AuthConfig::new(::server::auth::SessionSource::new(
                || None,
                std::sync::Arc::new(crate::logging::SystemClock),
            )),
        );

        let protected = ServerFunction::collect()
            .into_iter()
            .filter(|function| !::server::auth::PUBLIC_API_PATHS.contains(&function.path()));
        for function in protected {
            let unauthenticated = Request::builder()
                .method(function.method())
                .uri(function.path())
                .body(Body::empty())
                .unwrap();
            let response = guarded.clone().oneshot(unauthenticated).await.unwrap();
            // 503 here (no database, so no session can be valid); 401 with one.
            assert!(
                matches!(
                    response.status(),
                    StatusCode::UNAUTHORIZED | StatusCode::SERVICE_UNAVAILABLE
                ),
                "{} {} answered without a session",
                function.method(),
                function.path()
            );
        }
    }
}
