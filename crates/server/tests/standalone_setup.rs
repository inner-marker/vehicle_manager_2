//! Standalone mode's setup (phaseplan-6.md 7b): the code comes from the app that started the
//! server. One test, because the setup code is one per process.

// In a `#[cfg(test)]` module so clippy treats the helpers as test code too (unwrap allowed).
#[cfg(test)]
mod given_code {
    use std::io::Cursor;

    use domain::test_support::{ManualClock, test_id};
    use domain::time::UnixMillis;
    use server::health::Health;
    use server::setup::{SetupError, SetupRequest, create_first_admin, is_open, open_if_needed};
    use server::standalone::take_setup_code;
    use storage::{Database, NewDatabaseIds};

    const NOW: UnixMillis = UnixMillis::from_millis(1_700_000_000_000);

    fn request(code: &str) -> SetupRequest {
        SetupRequest {
            code: code.into(),
            username: "jordan".to_owned(),
            display_name: "Jordan".to_owned(),
            password: "correct horse battery".into(),
        }
    }

    #[tokio::test]
    async fn the_app_s_code_sets_up_the_server_and_no_other_does() {
        let temp = tempfile::tempdir().unwrap();
        let ids = NewDatabaseIds {
            database_id: test_id(900),
            server_device_id: test_id(901),
        };
        let (database, _) = Database::open(temp.path(), NOW, ids).await.unwrap();
        let clock = ManualClock::new(NOW);

        // The first line from the app; the rest is left for the input watcher.
        take_setup_code(&mut Cursor::new("k7qm-4xrt-9pwd-h2cn\nmore\n")).unwrap();
        let shown = open_if_needed(database.user_count().await.unwrap()).unwrap();
        assert_eq!(shown, "K7QM-4XRT-9PWD-H2CN");
        assert!(is_open());

        let wrong = create_first_admin(
            &database,
            test_id(901),
            Health::Healthy,
            &clock,
            request("K7QM-4XRT-9PWD-H2CP"),
        )
        .await;
        assert!(matches!(wrong, Err(SetupError::WrongCode)), "{wrong:?}");

        create_first_admin(
            &database,
            test_id(901),
            Health::Healthy,
            &clock,
            request("K7QM4XRT9PWDH2CN"),
        )
        .await
        .unwrap();
        assert!(!is_open());
    }
}
