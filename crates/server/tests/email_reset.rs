//! Optional email (phaseplan-6.md 4h; sub-plan 03): people's addresses, the reset link (once, for 30
//! minutes, never saying who exists), the Admin's test email, and nothing at all without email.

mod common;

// In a `#[cfg(test)]` module so clippy treats the helpers as test code too (unwrap allowed).
#[cfg(test)]
mod email_reset {
    use std::sync::{Arc, Mutex};

    use crate::common::{NOW, setup};
    use domain::access::ActiveMode;
    use domain::api::{EmailAddressOutcome, EmailOutcome};
    use domain::email::{EmailError, EmailSetup, SmtpSecurity};
    use domain::secret::Secret;
    use domain::time::UnixMillis;
    use domain::user::PasswordError;
    use server::email::{Email, EmailSettings, SentEmail};
    use server::email_links::{
        LinkContext, NEW_USER_LINK_MINUTES, RESET_LINK_MINUTES, add_user_by_email, complete_link,
        resend_new_user_link, send_reset_link, send_test, set_address, status,
    };
    use server::login_limiter::LoginLimiter;
    use server::recovery::RecoveryError;
    use server::sessions::SessionToken;
    use server::sessions::{SignInError, SignedIn, sign_in};
    use server::user_admin::AdminContext;
    use storage::Database;
    use storage::emails::LinkPurpose;

    const OLD_PASSWORD: &str = "a long password";
    const NEW_PASSWORD: &str = "a new long password";
    const MINUTE: i64 = 60_000;

    fn at(offset: i64) -> UnixMillis {
        UnixMillis::from_millis(NOW.as_millis() + offset)
    }

    fn settings(base_url: Option<&str>) -> EmailSettings {
        EmailSettings {
            host: "smtp.example.com".into(),
            port: 587,
            security: SmtpSecurity::StartTls,
            credentials: None,
            from: "Vehicle Manager <cars@example.com>".into(),
            base_url: base_url.map(Into::into),
        }
    }

    /// Email kept in a list, with links to the tailnet address.
    fn email() -> (Email, Arc<Mutex<Vec<SentEmail>>>) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        (
            Email::memory(
                &settings(Some("https://nas.example.ts.net")),
                Arc::clone(&sent),
            ),
            sent,
        )
    }

    fn sent(list: &Arc<Mutex<Vec<SentEmail>>>) -> Vec<SentEmail> {
        list.lock().unwrap().clone()
    }

    /// The token in an emailed link.
    fn token_in(email: &SentEmail) -> Secret {
        let start = email.body.find("#reset=").unwrap() + "#reset=".len();
        let token: String = email.body[start..]
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        Secret::new(token)
    }

    /// Completes a link of this kind from `client` at `now`.
    async fn complete(
        database: &Database,
        limiter: &LoginLimiter,
        purpose: LinkPurpose,
        token: &Secret,
        password: Secret,
        now: UnixMillis,
    ) -> Result<(SessionToken, SignedIn), RecoveryError> {
        let clock = domain::test_support::ManualClock::new(now);
        let context = LinkContext {
            limiter,
            client: "phone",
            health: server::health::Health::Healthy,
            clock: &clock,
        };
        complete_link(database, &context, purpose, token, password).await
    }

    /// Completes a reset link (as the sign-in card does).
    async fn complete_reset(
        database: &Database,
        limiter: &LoginLimiter,
        token: &Secret,
        password: Secret,
        _client: &str,
        now: UnixMillis,
    ) -> Result<(SessionToken, SignedIn), RecoveryError> {
        complete(database, limiter, LinkPurpose::Reset, token, password, now).await
    }

    /// The token in an emailed new-user link.
    fn welcome_token_in(email: &SentEmail) -> Secret {
        let start = email.body.find("#welcome=").unwrap() + "#welcome=".len();
        Secret::new(
            email.body[start..]
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect::<String>(),
        )
    }

    fn admin_mode(mut signed_in: SignedIn) -> SignedIn {
        signed_in.mode = ActiveMode::Admin;
        signed_in
    }

    async fn give_address(database: &Database, signed_in: &SignedIn, address: &str) {
        assert!(matches!(
            set_address(database, signed_in, None, address).await,
            EmailAddressOutcome::Current { address: Some(_) }
        ));
    }

    #[tokio::test]
    async fn without_email_nothing_is_sent_and_the_app_says_so() {
        let (_temp, database, jordan, sam) = setup().await;
        give_address(&database, &sam, "sam@example.com").await;
        let off = Email::off();
        send_reset_link(&database, &off, "sam", NOW).await;
        assert_eq!(
            database
                .email_link_made(sam.user, LinkPurpose::Reset)
                .await
                .unwrap(),
            None,
            "no link made"
        );
        let jordan = admin_mode(jordan);
        assert_eq!(
            status(&database, &off, &jordan).await,
            EmailOutcome::Status {
                setup: EmailSetup::Off,
                your_address: None
            }
        );
        assert_eq!(send_test(&database, &off, &jordan).await, EmailOutcome::Off);
        // Set up but without a base URL: the test works, reset links don't.
        let sent_list = Arc::new(Mutex::new(Vec::new()));
        let no_links = Email::memory(&settings(None), Arc::clone(&sent_list));
        send_reset_link(&database, &no_links, "sam", NOW).await;
        assert!(sent(&sent_list).is_empty());
    }

    #[tokio::test]
    async fn a_reset_link_works_once_and_ends_the_old_sessions() {
        let (_temp, database, _jordan, sam) = setup().await;
        let limiter = LoginLimiter::new();
        let (email, list) = email();
        give_address(&database, &sam, "Sam@Example.com").await;

        // By email address, ignoring case.
        send_reset_link(&database, &email, "sam@example.COM", NOW).await;
        let emails = sent(&list);
        assert_eq!(emails.len(), 1);
        assert_eq!(emails[0].to, "Sam@Example.com");
        assert!(
            emails[0]
                .body
                .contains("https://nas.example.ts.net/#reset=")
        );
        let token = token_in(&emails[0]);

        let reset = async |token: &Secret, password: &str, now: UnixMillis| {
            complete_reset(
                &database,
                &limiter,
                token,
                Secret::new(password),
                "phone",
                now,
            )
            .await
        };
        assert_eq!(
            reset(&Secret::new("WRONG"), NEW_PASSWORD, NOW).await.err(),
            Some(RecoveryError::WrongCode)
        );
        assert_eq!(
            reset(&token, "short", NOW).await.err(),
            Some(RecoveryError::InvalidPassword(PasswordError::TooShort)),
            "a password that breaks a rule doesn't use the link up"
        );
        let (_, signed_in) = reset(&token, NEW_PASSWORD, at(MINUTE)).await.unwrap();
        assert_eq!(signed_in.user, sam.user);
        assert_eq!(
            reset(&token, NEW_PASSWORD, at(MINUTE)).await.err(),
            Some(RecoveryError::WrongCode),
            "used"
        );
        assert!(matches!(
            sign_in(
                &database,
                &limiter,
                "sam",
                OLD_PASSWORD.into(),
                "laptop",
                at(MINUTE)
            )
            .await,
            Err(SignInError::InvalidCredentials)
        ));
        assert!(
            server::sessions::resolve(
                &database,
                sam.token_hash,
                at(MINUTE),
                domain::timers::Timers::NORMAL
            )
            .await
            .unwrap()
            .is_none(),
            "the old session ended"
        );
        assert!(
            sign_in(
                &database,
                &limiter,
                "sam",
                NEW_PASSWORD.into(),
                "laptop",
                at(MINUTE)
            )
            .await
            .is_ok()
        );
    }

    #[tokio::test]
    async fn a_link_expires_after_30_minutes_and_a_new_one_replaces_the_old() {
        let (_temp, database, _jordan, sam) = setup().await;
        let limiter = LoginLimiter::new();
        let (email, list) = email();
        give_address(&database, &sam, "sam@example.com").await;
        send_reset_link(&database, &email, "sam", NOW).await;
        send_reset_link(&database, &email, "sam", at(30_000)).await;
        assert_eq!(sent(&list).len(), 1, "at most one a minute");
        send_reset_link(&database, &email, "sam", at(2 * MINUTE)).await;
        let emails = sent(&list);
        assert_eq!(emails.len(), 2);
        let (first, second) = (token_in(&emails[0]), token_in(&emails[1]));
        let reset = async |token: &Secret, now: UnixMillis| {
            complete_reset(
                &database,
                &limiter,
                token,
                Secret::new(NEW_PASSWORD),
                "phone",
                now,
            )
            .await
        };
        assert_eq!(
            reset(&first, at(3 * MINUTE)).await.err(),
            Some(RecoveryError::WrongCode),
            "replaced"
        );
        let expired = at(2 * MINUTE + RESET_LINK_MINUTES * MINUTE);
        assert_eq!(
            reset(&second, expired).await.err(),
            Some(RecoveryError::WrongCode),
            "expired"
        );
    }

    #[tokio::test]
    async fn the_answer_never_says_who_exists_and_wrong_links_count() {
        let (_temp, database, _jordan, sam) = setup().await;
        let limiter = LoginLimiter::new();
        let (email, list) = email();
        give_address(&database, &sam, "sam@example.com").await;
        // Nobody by that name or address, and jordan has no address: nothing sent, and the
        // functions give nothing back to tell them apart.
        for typed in [
            "nobody",
            "nobody@example.com",
            "jordan",
            "",
            "not an address@",
        ] {
            send_reset_link(&database, &email, typed, NOW).await;
        }
        assert!(sent(&list).is_empty());

        for _ in 0..server::login_limiter::MAX_FAILURES {
            let _ = complete_reset(
                &database,
                &limiter,
                &Secret::new("GUESS"),
                Secret::new(NEW_PASSWORD),
                "phone",
                NOW,
            )
            .await;
        }
        assert!(matches!(
            complete_reset(
                &database,
                &limiter,
                &Secret::new("GUESS"),
                Secret::new(NEW_PASSWORD),
                "phone",
                NOW,
            )
            .await,
            Err(RecoveryError::RateLimited(_))
        ));
        let _ = sam;
    }

    #[tokio::test]
    async fn addresses_are_optional_unique_and_set_by_the_person_or_the_admin() {
        let (_temp, database, jordan, sam) = setup().await;
        assert_eq!(
            set_address(&database, &sam, None, "not an address").await,
            EmailAddressOutcome::Invalid {
                reason: EmailError::NotAnAddress
            }
        );
        give_address(&database, &sam, "sam@example.com").await;
        assert_eq!(
            set_address(&database, &jordan, None, "SAM@example.com").await,
            EmailAddressOutcome::Invalid {
                reason: EmailError::Taken
            },
            "unique, ignoring case"
        );
        assert_eq!(
            set_address(&database, &sam, Some(jordan.user), "x@example.com").await,
            EmailAddressOutcome::NotAllowed
        );
        assert_eq!(
            set_address(&database, &jordan, Some(sam.user), "x@example.com").await,
            EmailAddressOutcome::NotAllowed,
            "the Admin, but not in Admin mode"
        );
        let jordan = admin_mode(jordan);
        assert_eq!(
            set_address(&database, &jordan, Some(sam.user), "sam@example.org").await,
            EmailAddressOutcome::Current {
                address: Some("sam@example.org".into())
            }
        );
        assert_eq!(
            set_address(&database, &sam, None, "  ").await,
            EmailAddressOutcome::Current { address: None },
            "cleared"
        );
        assert_eq!(database.user_email(sam.user).await.unwrap(), None);
    }

    #[tokio::test]
    async fn the_test_email_goes_to_the_admins_own_address() {
        let (_temp, database, jordan, sam) = setup().await;
        let (email, list) = email();
        assert_eq!(
            send_test(&database, &email, &sam).await,
            EmailOutcome::NotAllowed
        );
        let jordan = admin_mode(jordan);
        assert_eq!(
            send_test(&database, &email, &jordan).await,
            EmailOutcome::NoAddress
        );
        give_address(&database, &jordan, "jordan@example.com").await;
        assert_eq!(
            send_test(&database, &email, &jordan).await,
            EmailOutcome::Sent
        );
        assert_eq!(sent(&list)[0].to, "jordan@example.com");
        assert!(matches!(
            status(&database, &email, &jordan).await,
            EmailOutcome::Status {
                setup: EmailSetup::On { .. },
                your_address: Some(_)
            }
        ));
    }

    #[tokio::test]
    async fn a_new_person_gets_a_link_instead_of_a_temporary_password() {
        let (_temp, database, jordan, _sam) = setup().await;
        let limiter = LoginLimiter::new();
        let (email, list) = email();
        let jordan = admin_mode(jordan);
        let clock = domain::test_support::ManualClock::new(NOW);
        let admin = AdminContext {
            database: &database,
            admin: &jordan,
            health: server::health::Health::Healthy,
            clock: &clock,
        };
        assert_eq!(
            add_user_by_email(
                &admin,
                &email,
                "alex",
                "Alex",
                domain::access::Role::Driver,
                "alex@example.com"
            )
            .await,
            domain::api::UserAdminOutcome::LinkSent {
                address: "alex@example.com".into()
            }
        );
        let emails = sent(&list);
        assert_eq!(emails.len(), 1);
        assert!(
            emails[0].body.contains("Your username is alex."),
            "{}",
            emails[0].body
        );
        assert!(
            emails[0]
                .body
                .contains(&format!("for {NEW_USER_LINK_MINUTES} minutes"))
        );
        let token = welcome_token_in(&emails[0]);
        assert_eq!(
            complete(
                &database,
                &limiter,
                LinkPurpose::Reset,
                &token,
                Secret::new(NEW_PASSWORD),
                NOW
            )
            .await
            .err(),
            Some(RecoveryError::WrongCode),
            "not a reset link"
        );
        let (_, signed_in) = complete(
            &database,
            &limiter,
            LinkPurpose::NewUser,
            &token,
            Secret::new(NEW_PASSWORD),
            at(MINUTE),
        )
        .await
        .unwrap();
        assert_eq!(signed_in.username.as_str(), "alex");
        assert!(!signed_in.must_change_password, "they just chose one");
        let stored = database.user(signed_in.user).await.unwrap().unwrap();
        assert!(!stored.user.must_change_password);
        assert_eq!(
            resend_new_user_link(&admin, &email, signed_in.user).await,
            domain::api::UserAdminOutcome::LinkNotSent,
            "they've chosen a password: no more links"
        );
    }

    #[tokio::test]
    async fn a_new_persons_link_expires_after_10_minutes_and_can_be_sent_again() {
        let (_temp, database, jordan, sam) = setup().await;
        let limiter = LoginLimiter::new();
        let (email, list) = email();
        let jordan = admin_mode(jordan);
        let clock = domain::test_support::ManualClock::new(NOW);
        let admin = AdminContext {
            database: &database,
            admin: &jordan,
            health: server::health::Health::Healthy,
            clock: &clock,
        };
        add_user_by_email(
            &admin,
            &email,
            "pat",
            "Pat",
            domain::access::Role::Driver,
            "pat@example.com",
        )
        .await;
        let pat = database
            .user_by_username(&domain::user::Username::parse("pat").unwrap())
            .await
            .unwrap()
            .unwrap()
            .id;
        assert_eq!(
            resend_new_user_link(&admin, &email, pat).await,
            domain::api::UserAdminOutcome::LinkNotSent,
            "less than a minute after the first"
        );
        let first = welcome_token_in(&sent(&list)[0]);
        let expired = at(NEW_USER_LINK_MINUTES * MINUTE);
        assert_eq!(
            complete(
                &database,
                &limiter,
                LinkPurpose::NewUser,
                &first,
                Secret::new(NEW_PASSWORD),
                expired
            )
            .await
            .err(),
            Some(RecoveryError::WrongCode)
        );
        clock.advance(2 * MINUTE);
        assert_eq!(
            resend_new_user_link(&admin, &email, pat).await,
            domain::api::UserAdminOutcome::LinkSent {
                address: "pat@example.com".into()
            }
        );
        let sam_admin = AdminContext {
            database: &database,
            admin: &sam,
            health: server::health::Health::Healthy,
            clock: &clock,
        };
        assert_eq!(
            resend_new_user_link(&sam_admin, &email, pat).await,
            domain::api::UserAdminOutcome::NotAllowed
        );
        let second = welcome_token_in(&sent(&list)[1]);
        assert!(
            complete(
                &database,
                &limiter,
                LinkPurpose::NewUser,
                &second,
                Secret::new(NEW_PASSWORD),
                at(3 * MINUTE)
            )
            .await
            .is_ok()
        );
    }

    #[tokio::test]
    async fn a_bad_address_is_refused_and_without_email_a_temporary_password_is_shown() {
        let (_temp, database, jordan, _sam) = setup().await;
        let jordan = admin_mode(jordan);
        let clock = domain::test_support::ManualClock::new(NOW);
        let admin = AdminContext {
            database: &database,
            admin: &jordan,
            health: server::health::Health::Healthy,
            clock: &clock,
        };
        assert_eq!(
            add_user_by_email(
                &admin,
                &Email::off(),
                "alex",
                "Alex",
                domain::access::Role::Driver,
                "nope"
            )
            .await,
            domain::api::UserAdminOutcome::InvalidEmail {
                reason: EmailError::NotAnAddress
            }
        );
        assert!(matches!(
            add_user_by_email(
                &admin,
                &Email::off(),
                "alex",
                "Alex",
                domain::access::Role::Driver,
                "alex@example.com"
            )
            .await,
            domain::api::UserAdminOutcome::TemporaryPassword { .. }
        ));
    }
}
