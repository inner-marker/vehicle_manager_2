//! Email for people (phase-6.md 4h; sub-plan 03): their optional addresses, the password reset
//! link, and the Admin's test email.
//!
//! **Reset by email:** someone on the sign-in card types a username or email address
//! ([`send_reset_link`]). Only for an enabled person with an address, and only when the server
//! sends links, a link is made and emailed: `<base URL>/#reset=<token>` (after `#`, so the
//! token never reaches a proxy's log). The answer is the same whatever happens. The server
//! keeps only the token's SHA-256; the link works **once**, for **30 minutes**; a new one
//! replaces the old, and at most one is sent a minute. Following it ([`complete_reset`]) sets
//! the new password, ends every session of the person's, and signs them in on that browser.
//! Wrong links count toward the sign-in limit for the client.

use std::fmt::Write as _;

use domain::access::{AdminAction, permits_admin};
use domain::api::{EmailAddressOutcome, EmailOutcome};
use domain::email::{EmailAddress, EmailError};
use domain::i18n::{MessageArg, Translator, messages};
use domain::log_area;
use domain::secret::Secret;
use domain::time::UnixMillis;
use domain::user::{UserId, Username, check_new_password};
use sha2::{Digest, Sha256};
use storage::Database;
use storage::emails::{LinkPurpose, StoredEmailLink};

use crate::codes::random_code;
use crate::email::Email;
use crate::login_limiter::LoginLimiter;
use crate::passwords::hash_password;
use crate::recovery::RecoveryError;
use crate::sessions::{SessionToken, SignedIn, sign_in};

pub use domain::email::RESET_LINK_MINUTES;

/// At most one reset email a minute per person.
const RESEND_GAP_MILLIS: i64 = 60_000;

/// Characters in a link's token: 32 from a 32-character alphabet, 160 random bits.
const TOKEN_CHARS: usize = 32;

/// The SHA-256 of a link's token, in hex: all the server keeps.
fn token_hash(token: &str) -> String {
    Sha256::digest(token.trim().as_bytes()).iter().fold(
        String::with_capacity(64),
        |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        },
    )
}

/// The person `typed` names (a username, or an address with `@`), if they're enabled and have
/// an address: their ID, username, display name, and address.
async fn person_with_address(
    database: &Database,
    typed: &str,
) -> Option<(UserId, Username, String, String)> {
    let user = if typed.contains('@') {
        let address = EmailAddress::parse(typed).ok()?;
        database.user_with_email(&address).await.ok()??
    } else {
        let username = Username::parse(typed).ok()?;
        database.user_by_username(&username).await.ok()??.id
    };
    let stored = database.user(user).await.ok()??;
    if stored.user.disabled {
        return None;
    }
    let address = database.user_email(user).await.ok()??;
    Some((
        user,
        stored.user.username,
        stored.user.display_name,
        address,
    ))
}

/// Emails a reset link to the person `typed` names, if there is one with an address and the
/// server sends links. Says nothing either way (the caller gives everyone the same answer);
/// the log says what happened, without the token.
pub async fn send_reset_link(database: &Database, email: &Email, typed: &str, now: UnixMillis) {
    let Some(base_url) = email.base_url() else {
        return;
    };
    let Some((user, username, name, address)) = person_with_address(database, typed).await else {
        tracing::debug!(target: log_area::AUTH, "reset asked for no one with an email address; nothing sent");
        return;
    };
    let Some(token) = new_reset_link(database, user, now).await else {
        return;
    };
    let english = Translator::english();
    let body = english.tr_with(
        messages::EMAIL_RESET_BODY,
        &[
            ("name", MessageArg::from(name.as_str())),
            ("username", MessageArg::from(username.as_str())),
            ("minutes", MessageArg::from(RESET_LINK_MINUTES)),
            (
                "link",
                MessageArg::from(format!("{base_url}/#reset={token}")),
            ),
        ],
    );
    let sent = email
        .send(&address, &english.tr(messages::EMAIL_RESET_SUBJECT), &body)
        .await;
    tracing::info!(target: log_area::AUTH, %user, sent = sent.is_ok(), "reset link emailed");
}

/// Makes and keeps a new reset link for `user`, replacing their old one, and returns its token;
/// `None` if one was made less than a minute ago, or it couldn't be made (the log says).
async fn new_reset_link(database: &Database, user: UserId, now: UnixMillis) -> Option<String> {
    if let Ok(Some(made)) = database.email_link_made(user, LinkPurpose::Reset).await
        && now.as_millis() - made < RESEND_GAP_MILLIS
    {
        tracing::info!(target: log_area::AUTH, %user, "reset link not sent: one was sent less than a minute ago");
        return None;
    }
    let token = random_code(TOKEN_CHARS)
        .map_err(|error| tracing::error!(target: log_area::AUTH, %error, "can't make a reset link"))
        .ok()?;
    let link = StoredEmailLink {
        token_hash: token_hash(&token),
        user,
        purpose: LinkPurpose::Reset,
        created_ms: now.as_millis(),
        expires_ms: now.as_millis() + RESET_LINK_MINUTES * 60_000,
    };
    database
        .replace_email_link(&link)
        .await
        .map_err(|error| tracing::error!(target: log_area::AUTH, %error, "can't keep a reset link"))
        .ok()?;
    let _ = database.delete_expired_email_links(now.as_millis()).await;
    Some(token)
}

/// Completes a reset from its link: sets `new_password`, ends every session of the person's,
/// and signs them in. The link is used up once it matches, even if signing in then fails.
///
/// # Errors
///
/// [`RecoveryError`]: `WrongCode` for a wrong, used, or expired link.
pub async fn complete_reset(
    database: &Database,
    limiter: &LoginLimiter,
    token: &Secret,
    new_password: Secret,
    client: &str,
    now: UnixMillis,
) -> Result<(SessionToken, SignedIn), RecoveryError> {
    let client_key = format!("client:{client}");
    let keys = [client_key.as_str()];
    limiter
        .check(&keys, now)
        .map_err(RecoveryError::RateLimited)?;
    // Before the link is used up, so a password that breaks a rule can be fixed and tried again.
    check_new_password(new_password.expose()).map_err(RecoveryError::InvalidPassword)?;
    let found = database
        .take_email_link(&token_hash(token.expose()), LinkPurpose::Reset)
        .await
        .map_err(|_| RecoveryError::Unavailable)?;
    let Some((user, expires_ms)) = found else {
        limiter.record_failure(&keys, now).await;
        tracing::info!(target: log_area::AUTH, client, "reset refused: wrong or used link");
        return Err(RecoveryError::WrongCode);
    };
    if now.as_millis() >= expires_ms {
        tracing::info!(target: log_area::AUTH, %user, "reset refused: the link has expired");
        return Err(RecoveryError::WrongCode);
    }
    let Some(stored) = database
        .user(user)
        .await
        .map_err(|_| RecoveryError::Unavailable)?
        .filter(|stored| !stored.user.disabled)
    else {
        return Err(RecoveryError::WrongCode);
    };
    let hash = hash_password(new_password.clone())
        .await
        .map_err(|_| RecoveryError::Unavailable)?;
    database
        .set_password_hash(user, &hash, now)
        .await
        .map_err(|_| RecoveryError::Unavailable)?;
    let ended = database
        .delete_sessions_of(user)
        .await
        .map_err(|_| RecoveryError::Unavailable)?;
    tracing::info!(target: log_area::AUTH, %user, sessions_ended = ended, "password reset by email link");
    sign_in(
        database,
        limiter,
        stored.user.username.as_str(),
        new_password,
        client,
        now,
    )
    .await
    .map_err(|_| RecoveryError::Unavailable)
}

/// Whether `signed_in` is the household's Admin, in Admin mode.
fn is_admin(signed_in: &SignedIn) -> bool {
    permits_admin(
        &signed_in.grants,
        signed_in.mode,
        AdminAction::ManageServerSettings,
    )
}

/// How email is set up, for Settings → Household (the household's Admin, in Admin mode).
pub async fn status(database: &Database, email: &Email, signed_in: &SignedIn) -> EmailOutcome {
    if !is_admin(signed_in) {
        return EmailOutcome::NotAllowed;
    }
    match database.user_email(signed_in.user).await {
        Ok(your_address) => EmailOutcome::Status {
            setup: email.setup().clone(),
            your_address,
        },
        Err(error) => {
            tracing::error!(target: log_area::AUTH, %error, "can't read an email address");
            EmailOutcome::Unavailable
        }
    }
}

/// Sends the Admin a test email at their own address.
pub async fn send_test(database: &Database, email: &Email, signed_in: &SignedIn) -> EmailOutcome {
    if !is_admin(signed_in) {
        return EmailOutcome::NotAllowed;
    }
    if !matches!(email.setup(), domain::email::EmailSetup::On { .. }) {
        return EmailOutcome::Off;
    }
    let address = match database.user_email(signed_in.user).await {
        Ok(Some(address)) => address,
        Ok(None) => return EmailOutcome::NoAddress,
        Err(_) => return EmailOutcome::Unavailable,
    };
    let english = Translator::english();
    let body = english.tr_with(
        messages::EMAIL_TEST_BODY,
        &[("name", MessageArg::from(signed_in.display_name.as_str()))],
    );
    match email
        .send(&address, &english.tr(messages::EMAIL_TEST_SUBJECT), &body)
        .await
    {
        Ok(()) => {
            tracing::info!(target: log_area::APP, "test email sent");
            EmailOutcome::Sent
        }
        Err(error) => {
            tracing::warn!(target: log_area::APP, ?error, "test email not sent");
            EmailOutcome::Failed
        }
    }
}

/// A person's address: the signed-in person's own (`whose` `None`), or anyone's for the
/// household's Admin in Admin mode.
pub async fn address(
    database: &Database,
    signed_in: &SignedIn,
    whose: Option<UserId>,
) -> EmailAddressOutcome {
    let user = match whose {
        None => signed_in.user,
        Some(user) if user == signed_in.user || may_manage(signed_in) => user,
        Some(_) => return EmailAddressOutcome::NotAllowed,
    };
    match database.user_email(user).await {
        Ok(address) => EmailAddressOutcome::Current { address },
        Err(_) => EmailAddressOutcome::Unavailable,
    }
}

fn may_manage(signed_in: &SignedIn) -> bool {
    permits_admin(&signed_in.grants, signed_in.mode, AdminAction::ManageUsers)
}

/// Sets or clears (an empty `typed`) a person's address: the signed-in person's own (`whose`
/// `None`), or anyone's for the household's Admin in Admin mode. Unique, ignoring case.
pub async fn set_address(
    database: &Database,
    signed_in: &SignedIn,
    whose: Option<UserId>,
    typed: &str,
) -> EmailAddressOutcome {
    let user = match whose {
        None => signed_in.user,
        Some(user) if may_manage(signed_in) => user,
        Some(_) => return EmailAddressOutcome::NotAllowed,
    };
    match database.user(user).await {
        Ok(Some(_)) => {}
        Ok(None) => return EmailAddressOutcome::NotFound,
        Err(_) => return EmailAddressOutcome::Unavailable,
    }
    let address = if typed.trim().is_empty() {
        None
    } else {
        match EmailAddress::parse(typed) {
            Ok(address) => Some(address),
            Err(reason) => return EmailAddressOutcome::Invalid { reason },
        }
    };
    if let Some(address) = &address {
        match database.user_with_email(address).await {
            Ok(Some(other)) if other != user => {
                return EmailAddressOutcome::Invalid {
                    reason: EmailError::Taken,
                };
            }
            Ok(_) => {}
            Err(_) => return EmailAddressOutcome::Unavailable,
        }
    }
    match database.set_user_email(user, address.as_ref()).await {
        Ok(()) => {
            tracing::info!(target: log_area::AUTH, %user, by = %signed_in.user, has_address = address.is_some(), "email address changed");
            EmailAddressOutcome::Current {
                address: address.map(|address| address.as_str().to_owned()),
            }
        }
        Err(error) => {
            tracing::error!(target: log_area::AUTH, %error, "can't save an email address");
            EmailAddressOutcome::Unavailable
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_hash_of_a_token_is_kept() {
        let hash = token_hash("K7QM4XRT9PWDH2CNK7QM4XRT9PWDH2CN");
        assert_eq!(hash.len(), 64);
        assert!(!hash.contains("K7QM"));
        assert_eq!(hash, token_hash(" K7QM4XRT9PWDH2CNK7QM4XRT9PWDH2CN\n"));
    }

    #[test]
    fn the_reset_email_has_the_link_and_its_lifetime() {
        let body = Translator::english().tr_with(
            messages::EMAIL_RESET_BODY,
            &[
                ("name", MessageArg::from("Sam")),
                ("username", MessageArg::from("sam")),
                ("minutes", MessageArg::from(RESET_LINK_MINUTES)),
                (
                    "link",
                    MessageArg::from("https://nas.example.ts.net/#reset=ABC"),
                ),
            ],
        );
        assert!(body.starts_with("Hello Sam,\n\n"), "{body}");
        assert!(body.contains("account, sam."), "{body}");
        assert!(
            body.contains("for 30 minutes:\n\nhttps://nas.example.ts.net/#reset=ABC\n\n"),
            "{body}"
        );
    }
}
