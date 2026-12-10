//! Sign-in lockouts kept in the database (phaseplan-6.md 4f): they survive a restart, a good
//! sign-in clears them, and old ones are forgotten.

#[cfg(test)]
mod lockouts {
    use domain::test_support::test_id;
    use domain::time::UnixMillis;
    use server::login_limiter::{FIRST_LOCKOUT_MILLIS, LONGEST_LOCKOUT_MILLIS, LoginLimiter};
    use storage::{Database, NewDatabaseIds};

    const NOW: UnixMillis = UnixMillis::from_millis(1_700_000_000_000);

    fn at(offset: i64) -> UnixMillis {
        UnixMillis::from_millis(NOW.as_millis() + offset)
    }

    async fn database(temp: &tempfile::TempDir) -> Database {
        let ids = NewDatabaseIds {
            database_id: test_id(900),
            server_device_id: test_id(901),
        };
        Database::open(temp.path(), NOW, ids).await.unwrap().0
    }

    #[tokio::test]
    async fn a_lockout_survives_a_restart_until_cleared_and_old_ones_are_forgotten() {
        let temp = tempfile::tempdir().unwrap();
        let keys = ["user:jordan", "client:203.0.113.7"];
        {
            let limiter = LoginLimiter::load(database(&temp).await, NOW).await;
            for _ in 0..5 {
                limiter.record_failure(&keys, NOW).await;
            }
            limiter.record_failure(&["client:198.51.100.2"], NOW).await;
        }

        // The server restarts: still locked, with what's left of the 15 minutes.
        let database = database(&temp).await;
        let limiter = LoginLimiter::load(database.clone(), at(60_000)).await;
        assert_eq!(
            limiter.check(&["user:jordan"], at(60_000)),
            Err(FIRST_LOCKOUT_MILLIS - 60_000)
        );
        assert_eq!(database.lockouts().await.unwrap().len(), 3);

        // A good sign-in clears the person's key, here and in the database.
        limiter.clear("user:jordan").await;
        assert_eq!(limiter.check(&["user:jordan"], at(60_000)), Ok(()));
        assert!(
            limiter.check(&["client:203.0.113.7"], at(60_000)).is_err(),
            "the client stays locked"
        );
        assert_eq!(database.lockouts().await.unwrap().len(), 2);

        // A day after the lockout ended, nothing is left to remember.
        let later = at(FIRST_LOCKOUT_MILLIS + LONGEST_LOCKOUT_MILLIS);
        let limiter = LoginLimiter::load(database.clone(), later).await;
        assert_eq!(limiter.check(&keys, later), Ok(()));
        assert!(database.lockouts().await.unwrap().is_empty());
    }
}
