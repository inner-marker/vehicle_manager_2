//! Backing up and restoring the household (phaseplan-6.md 6e, decision #093): a backup's
//! contents, a round trip onto a fresh server, replacing a server in use through every gate
//! (passwords kept and made, every session ended, a new database ID), only the household's
//! Admin in Admin mode, and nothing changed when the backup is damaged.

mod common;

// In a `#[cfg(test)]` module so clippy treats the helpers as test code too (unwrap allowed).
#[cfg(test)]
mod backup {
    use std::io::Read;
    use std::sync::Arc;
    use std::time::Duration;

    use axum::body::Body;
    use http_body_util::BodyExt;

    use crate::common::{NOW, setup};
    use domain::access::ActiveMode;
    use domain::api::{
        AssetsOutcome, AttachmentInput, BackupOutcome, BackupSummary, ImportOutcome, ImportProblem,
        RestoreOutcome, RestoreProblem, UploadOutcome, UploadPurpose, UploadToken,
    };
    use domain::archive::restore::{FIRST_SENTENCE, SECOND_SENTENCE};
    use domain::archive::{ArchiveKind, DATA_FILE, ExportOptions, MANIFEST_FILE};
    use domain::asset::AssetId;
    use domain::asset_form::AssetForm;
    use domain::attachment::{AttachmentOwner, Content, FileName, PhotoMetadata, PhotoSize};
    use domain::email::EmailAddress;
    use domain::id::DatabaseId;
    use domain::location::TimeZone;
    use domain::test_support::{ManualClock, test_id};
    use image::{ImageBuffer, Rgb};
    use server::archive::backup::{self, BackupRequest};
    use server::archive::import::receive;
    use server::archive::restore::{self, RestoreContext};
    use server::assets::{AssetsContext, add as add_vehicle};
    use server::attachments::{UploadContext, upload};
    use server::groups::ensure_default_group;
    use server::health::Health;
    use server::sessions::SignedIn;
    use server::user_admin::AdminContext;
    use storage::files::{FileStore, Files};
    use storage::{Database, NewDatabaseIds};

    /// The database the tests' first server is (`common::setup`).
    const FIRST: u32 = 900;

    fn in_mode(user: &SignedIn, mode: ActiveMode) -> SignedIn {
        SignedIn {
            mode,
            ..user.clone()
        }
    }

    fn assets<'a>(
        database: &'a Database,
        user: &'a SignedIn,
        clock: &'a ManualClock,
    ) -> AssetsContext<'a> {
        AssetsContext {
            database,
            database_id: test_id(FIRST),
            user,
            health: Health::Healthy,
            clock,
            origin: server::origin::Origin::Online,
        }
    }

    fn office<'a>(
        database: &'a Database,
        admin: &'a SignedIn,
        clock: &'a ManualClock,
    ) -> AdminContext<'a> {
        AdminContext {
            database,
            admin,
            health: Health::Healthy,
            clock,
        }
    }

    fn restorer(
        database: &Database,
        store: &FileStore,
        actor: Option<&SignedIn>,
    ) -> RestoreContext {
        RestoreContext {
            database: database.clone(),
            store: store.clone(),
            health: Health::Healthy,
            clock: Arc::new(ManualClock::new(NOW)),
            device: test_id(951),
            actor: actor.map(|person| domain::access::Actor {
                user: person.user,
                mode: person.mode,
            }),
        }
    }

    /// A vehicle named `name`, added by `admin`.
    async fn vehicle(database: &Database, admin: &SignedIn, name: &str) -> AssetId {
        let clock = ManualClock::new(NOW);
        let group = database.groups().await.unwrap()[0].0;
        let form = AssetForm {
            name: name.into(),
            ..AssetForm::new("truck", group)
        };
        let AssetsOutcome::Added { id, .. } =
            add_vehicle(&assets(database, admin, &clock), &form).await
        else {
            panic!("{name} wasn't added");
        };
        id
    }

    /// The household: Jordan (Admin, in Admin mode) and Sam, Sam's email address, and the test
    /// truck with a photo.
    async fn household() -> (
        tempfile::TempDir,
        Database,
        FileStore,
        SignedIn,
        SignedIn,
        AssetId,
    ) {
        let (temp, database, jordan, sam) = setup().await;
        let store = FileStore::open(temp.path()).unwrap();
        let clock = ManualClock::new(NOW);
        ensure_default_group(&database, test_id(901), Health::Healthy, &clock)
            .await
            .unwrap();
        let admin = in_mode(&jordan, ActiveMode::Admin);
        let truck = vehicle(&database, &admin, "Test truck").await;
        database
            .set_user_email(
                sam.user,
                Some(&EmailAddress::parse("sam@example.com").unwrap()),
            )
            .await
            .unwrap();
        let image = ImageBuffer::from_fn(64, 48, |_, _| Rgb([10_u8, 120, 200]));
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
        let files = Files::Folder(store.clone());
        let UploadOutcome::Uploaded { uploaded } = upload(
            &UploadContext {
                database: &database,
                files: &files,
                user: &admin,
                health: Health::Healthy,
                now: NOW,
            },
            UploadPurpose::Photo {
                size: PhotoSize::Small,
            },
            jpeg.into_inner(),
        )
        .await
        else {
            panic!("the photo wasn't uploaded");
        };
        let added = server::attachments::add(
            &assets(&database, &admin, &clock),
            &files,
            AttachmentInput {
                asset: truck,
                owner: AttachmentOwner::Vehicle,
                name: FileName::from_upload("truck.jpg").unwrap(),
                file: uploaded.file,
                thumbnail: uploaded.thumbnail,
                content: Content::Photo {
                    size: PhotoSize::Small,
                    width: 1,
                    height: 1,
                    metadata: PhotoMetadata::default(),
                    original: None,
                },
            },
        )
        .await;
        assert!(
            matches!(added, domain::api::AttachmentsOutcome::Saved { .. }),
            "{added:?}"
        );
        (temp, database, store, admin, sam, truck)
    }

    /// The household's backup, made on its server: the `.zip`'s bytes.
    async fn backup_of(database: &Database, store: &FileStore) -> Vec<u8> {
        let (path, bytes) = backup::make(
            database,
            store,
            test_id(FIRST),
            ExportOptions::BACKUP,
            NOW,
            "0.6.0",
        )
        .await
        .unwrap();
        let read = std::fs::read(&path).unwrap();
        assert_eq!(read.len() as u64, bytes);
        read
    }

    /// `bytes` waiting on `store`'s server as an upload, as if just sent.
    fn waiting(store: &FileStore, bytes: &[u8]) -> UploadToken {
        let token = UploadToken::from_bytes(rand_bytes());
        std::fs::write(
            store
                .imports_dir()
                .unwrap()
                .join(format!("{}.zip", token.as_str())),
            bytes,
        )
        .unwrap();
        token
    }

    fn rand_bytes() -> [u8; 16] {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        bytes
    }

    /// A fresh server: no people, no vehicles.
    async fn fresh() -> (tempfile::TempDir, Database, FileStore) {
        let temp = tempfile::tempdir().unwrap();
        let ids = NewDatabaseIds {
            database_id: test_id(800),
            server_device_id: test_id(801),
        };
        let (database, _) = Database::open(temp.path(), NOW, ids).await.unwrap();
        let store = FileStore::open(temp.path()).unwrap();
        (temp, database, store)
    }

    async fn database_id(database: &Database) -> DatabaseId {
        let bytes: Vec<u8> = sqlx::query_scalar("SELECT database_id FROM database_meta")
            .fetch_one(database.pool())
            .await
            .unwrap();
        DatabaseId::from_bytes(bytes.try_into().unwrap()).unwrap()
    }

    async fn count(database: &Database, table: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
            .fetch_one(database.pool())
            .await
            .unwrap()
    }

    fn entry(bytes: &[u8], name: &str) -> Vec<u8> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut found = zip.by_name(name).unwrap();
        let mut contents = Vec::new();
        found.read_to_end(&mut contents).unwrap();
        contents
    }

    #[tokio::test]
    async fn a_backup_holds_the_whole_household_but_never_a_password() {
        let (_temp, database, store, _, sam, truck) = household().await;
        let bytes = backup_of(&database, &store).await;
        let manifest = domain::archive::read_manifest(&entry(&bytes, MANIFEST_FILE)).unwrap();
        assert_eq!(manifest.kind, ArchiveKind::Backup);
        assert_eq!(manifest.from, test_id(FIRST));
        let data_json = entry(&bytes, DATA_FILE);
        let data = domain::archive::read_data(&manifest, &data_json).unwrap();
        assert_eq!(data.vehicles.len(), 1);
        assert_eq!(data.vehicles[0].id, truck);
        assert_eq!(data.vehicles[0].attachments.len(), 1);
        assert_eq!(data.people.len(), 2);
        let household = data.household.unwrap();
        assert_eq!(household.grants.len(), 2);
        assert_eq!(household.groups.len(), 1);
        let sams = household
            .accounts
            .iter()
            .find(|account| account.user == sam.user)
            .unwrap();
        assert_eq!(sams.email.as_ref().unwrap().as_str(), "sam@example.com");
        // Every file the records name is in it.
        for hash in
            domain::archive::files(&domain::archive::read_data(&manifest, &data_json).unwrap())
        {
            assert!(
                (0..zip::ZipArchive::new(std::io::Cursor::new(&bytes))
                    .unwrap()
                    .len())
                    .any(|index| zip::ZipArchive::new(std::io::Cursor::new(&bytes))
                        .unwrap()
                        .by_index(index)
                        .unwrap()
                        .name()
                        .unwrap()
                        .contains(hash.as_str())),
                "{hash:?} isn't in the backup"
            );
        }
        let text = String::from_utf8(data_json).unwrap();
        assert!(!text.contains("argon2"), "no password hash");
        assert!(!text.contains("password_hash"), "no password field");
    }

    #[tokio::test]
    async fn only_the_newest_three_backups_are_kept() {
        let (_temp, database, store, ..) = household().await;
        let mut made = Vec::new();
        for second in 0..4 {
            let (path, _) = backup::make(
                &database,
                &store,
                test_id(FIRST),
                ExportOptions::BACKUP,
                domain::time::UnixMillis::from_millis(NOW.as_millis() + second * 1000),
                "0.6.0",
            )
            .await
            .unwrap();
            made.push(path);
        }
        assert!(!made[0].exists(), "the oldest is removed");
        assert!(made[1..].iter().all(|path| path.exists()));
    }

    #[test]
    fn the_last_download_is_noted_and_survives_a_restart() {
        let temp = tempfile::tempdir().unwrap();
        let store = FileStore::open(temp.path()).unwrap();
        assert_eq!(backup::last_downloaded(&store), None, "never downloaded");
        backup::note_downloaded(&store.backups_dir().unwrap(), NOW);
        // Read from the folder, as after a restart; not counted as a backup to keep.
        let again = FileStore::open(temp.path()).unwrap();
        assert_eq!(backup::last_downloaded(&again), Some(NOW));
        let later = domain::time::UnixMillis::from_millis(NOW.as_millis() + 5_000);
        backup::note_downloaded(&again.backups_dir().unwrap(), later);
        assert_eq!(backup::last_downloaded(&again), Some(later));
    }

    #[tokio::test]
    async fn a_backup_restores_onto_a_fresh_server() {
        let (_from_temp, from, from_store, _, sam, truck) = household().await;
        let bytes = backup_of(&from, &from_store).await;

        let (_temp, database, store) = fresh().await;
        let before = database_id(&database).await;
        let upload = waiting(&store, &bytes);
        let RestoreOutcome::Restored {
            passwords,
            left_out,
        } = restore::restore_now(&restorer(&database, &store, None), &upload).await
        else {
            panic!("not restored");
        };
        assert_eq!(left_out, 0);
        // No one here had a password: everyone gets a temporary one.
        let mut names: Vec<_> = passwords.iter().map(|made| made.username.clone()).collect();
        names.sort();
        assert_eq!(names, ["jordan", "sam"]);
        let users = database.users().await.unwrap();
        assert_eq!(users.len(), 2);
        assert!(users.iter().all(|stored| stored.user.must_change_password));
        assert_eq!(database.assets().await.unwrap()[0].0, truck);
        assert_eq!(database.all_grants().await.unwrap().len(), 2);
        assert_eq!(
            database.user_email(sam.user).await.unwrap().as_deref(),
            Some("sam@example.com")
        );
        for (_, attachment) in database.attachments_of(truck).await.unwrap() {
            assert!(database.is_stored(&attachment.file.hash).await.unwrap());
            assert!(store.path(&attachment.file.hash).is_file());
        }
        let after = database_id(&database).await;
        assert_ne!(after, before, "a new database ID");
        assert_ne!(after, test_id(FIRST));
        assert!(database.people_with_passwords().await.unwrap().len() == 2);
        assert_eq!(count(&database, "archive_imports").await, 1);
        // The upload is gone, and a snapshot of what was there kept.
        assert!(
            !store
                .imports_dir()
                .unwrap()
                .join(format!("{}.zip", upload.as_str()))
                .exists()
        );
        assert!(
            std::fs::read_dir(store.backups_dir().unwrap())
                .unwrap()
                .any(|entry| entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("snapshot-"))
        );
    }

    #[tokio::test]
    async fn a_damaged_backup_changes_nothing() {
        let (_temp, database, store, ..) = household().await;
        let bytes = backup_of(&database, &store).await;
        let before = database_id(&database).await;
        let changed = {
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
            let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for index in 0..zip.len() {
                let mut found = zip.by_index(index).unwrap();
                let name = found.name().unwrap().into_owned();
                let mut contents = Vec::new();
                found.read_to_end(&mut contents).unwrap();
                if name == DATA_FILE {
                    contents = String::from_utf8(contents)
                        .unwrap()
                        .replace("Test truck", "Test truc")
                        .into_bytes();
                }
                out.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                std::io::Write::write_all(&mut out, &contents).unwrap();
            }
            out.finish().unwrap().into_inner()
        };
        let upload = waiting(&store, &changed);
        assert_eq!(
            restore::restore_now(&restorer(&database, &store, None), &upload).await,
            RestoreOutcome::Refused {
                problem: RestoreProblem::File {
                    problem: ImportProblem::Damaged
                }
            }
        );
        assert_eq!(database_id(&database).await, before);
        assert_eq!(database.users().await.unwrap().len(), 2);
        assert_eq!(database.assets().await.unwrap().len(), 1);
        assert_eq!(count(&database, "sessions").await, 2);
    }

    #[tokio::test]
    async fn only_the_household_admin_in_admin_mode_backs_up_or_restores() {
        let (_temp, database, store, admin, sam, _) = household().await;
        let clock = ManualClock::new(NOW);
        let in_driver_mode = in_mode(&admin, ActiveMode::Driver);
        for person in [&sam, &in_driver_mode] {
            let context = office(&database, person, &clock);
            assert_eq!(backup::status(&context, &store), BackupOutcome::NotAllowed);
            let request = BackupRequest {
                database_id: test_id(FIRST),
                originals: true,
                zone: &TimeZone::utc(),
                app: "0.6.0",
                for_restore: None,
            };
            assert_eq!(
                backup::start(&context, &store, request),
                BackupOutcome::NotAllowed
            );
            let upload = UploadToken::from_bytes([1; 16]);
            assert_eq!(
                restore::replace(
                    &context,
                    restorer(&database, &store, Some(person)),
                    &upload,
                    FIRST_SENTENCE,
                    SECOND_SENTENCE
                ),
                RestoreOutcome::NotAllowed
            );
        }
        // While setting up, only with the setup code (none is set here).
        let upload = UploadToken::from_bytes([2; 16]);
        assert_eq!(
            restore::at_setup(restorer(&database, &store, None), "WRONG-CODE", &upload).await,
            RestoreOutcome::WrongCode
        );
        assert_eq!(
            restore::status(&upload),
            RestoreOutcome::NotAllowed,
            "no restore of it is going on"
        );
    }

    /// Waits for the backup being made, and gives it.
    async fn made(context: &AdminContext<'_>, store: &FileStore) -> domain::api::MadeBackup {
        for _ in 0..500 {
            match backup::status(context, store) {
                BackupOutcome::Ready { backup } => return backup,
                BackupOutcome::Making => tokio::time::sleep(Duration::from_millis(10)).await,
                other @ (BackupOutcome::Idle { .. }
                | BackupOutcome::Failed
                | BackupOutcome::NotAllowed
                | BackupOutcome::Unavailable) => panic!("{other:?}"),
            }
        }
        panic!("the backup wasn't made");
    }

    /// Waits for the restore of `upload` to finish.
    async fn restored(upload: &UploadToken) -> RestoreOutcome {
        for _ in 0..500 {
            match restore::status(upload) {
                RestoreOutcome::Running => tokio::time::sleep(Duration::from_millis(10)).await,
                other @ (RestoreOutcome::Started
                | RestoreOutcome::Restored { .. }
                | RestoreOutcome::Refused { .. }
                | RestoreOutcome::WrongCode
                | RestoreOutcome::TooManyAttempts { .. }
                | RestoreOutcome::NotAllowed
                | RestoreOutcome::Unavailable) => return other,
            }
        }
        panic!("the restore didn't finish");
    }

    /// Downloads the backup `now` to the end, as a browser would: its bytes, once the server
    /// has noted it was downloaded.
    async fn download_to_the_end(
        context: &AdminContext<'_>,
        store: &FileStore,
        now: &domain::api::MadeBackup,
    ) -> axum::body::Bytes {
        assert!(backup::download(&UploadToken::from_bytes([3; 16])).is_none());
        let (name, path, size) = backup::download(&now.ticket).unwrap();
        assert!(name.starts_with("household-"));
        assert!(
            std::path::Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
        );
        let sent = backup::body(path, now.ticket.clone())
            .collect()
            .await
            .unwrap()
            .to_bytes();
        assert_eq!(sent.len() as u64, size);
        for _ in 0..100 {
            if made(context, store).await.downloaded {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(made(context, store).await.downloaded);
        sent
    }

    /// Since the backup `bytes` was made: a van, and Pat with a password of their own. Then
    /// the backup is uploaded (step ①), saying what would be lost: its upload's token.
    async fn changed_since_then(
        context: &AdminContext<'_>,
        store: &FileStore,
        admin: &SignedIn,
        bytes: Vec<u8>,
    ) -> UploadToken {
        // Since the backup: a van, and Pat with a password of their own.
        vehicle(context.database, admin, "Later van").await;
        let added =
            server::user_admin::add_user(context, "pat", "Pat", domain::access::Role::Driver).await;
        assert!(
            matches!(
                added,
                domain::api::UserAdminOutcome::TemporaryPassword { .. }
            ),
            "{added:?}"
        );

        // ① What it holds, and what would be lost.
        let ImportOutcome::BackupReady { summary } =
            receive(context, store, Body::from(bytes)).await
        else {
            panic!("not read as a backup");
        };
        let BackupSummary {
            upload,
            vehicles,
            vehicles_here,
            loss,
            ..
        } = *summary;
        assert_eq!((vehicles, vehicles_here), (1, 2));
        assert_eq!(loss.vehicles, 1);
        assert_eq!(
            loss.people
                .iter()
                .map(domain::user::Username::as_str)
                .collect::<Vec<_>>(),
            ["pat"]
        );

        upload
    }

    /// The server after the backup replaced it: Jordan and Sam kept their passwords, Pat and
    /// the van are gone, every session ended, and the database's ID isn't `before`.
    async fn replaced(
        database: &Database,
        admin: &SignedIn,
        sam: &SignedIn,
        truck: AssetId,
        before: DatabaseId,
    ) {
        // Jordan and Sam were here with passwords: they keep them. Pat and the van are gone.
        let users = database.users().await.unwrap();
        assert_eq!(
            users
                .iter()
                .map(|stored| stored.user.username.as_str())
                .collect::<Vec<_>>(),
            ["jordan", "sam"]
        );
        assert!(users.iter().all(|stored| !stored.user.must_change_password));
        let kept = database.people_with_passwords().await.unwrap();
        assert!(kept.contains(&admin.user) && kept.contains(&sam.user));
        assert_eq!(kept.len(), 2);
        let vehicles = database.assets().await.unwrap();
        assert_eq!(vehicles.len(), 1);
        assert_eq!(vehicles[0].0, truck);
        // Every session ended; a new database ID.
        assert_eq!(count(database, "sessions").await, 0);
        let after = database_id(database).await;
        assert_ne!(after, before);
    }

    #[tokio::test]
    async fn replacing_a_server_in_use_goes_through_every_gate() {
        let (_temp, database, store, admin, sam, truck) = household().await;
        let clock = ManualClock::new(NOW);
        let bytes = backup_of(&database, &store).await;

        let context = office(&database, &admin, &clock);
        let upload = changed_since_then(&context, &store, &admin, bytes).await;

        // Nothing goes ahead before the backup of now is downloaded.
        let replace = |first: &str, second: &str| {
            restore::replace(
                &context,
                restorer(&database, &store, Some(&admin)),
                &upload,
                first,
                second,
            )
        };
        assert_eq!(
            replace(FIRST_SENTENCE, SECOND_SENTENCE),
            RestoreOutcome::Refused {
                problem: RestoreProblem::NotDownloaded
            }
        );

        // ② The backup of now: made, then downloaded to the end.
        let request = BackupRequest {
            database_id: test_id(FIRST),
            originals: false,
            zone: &TimeZone::utc(),
            app: "0.6.0",
            for_restore: None,
        };
        assert_eq!(
            restore::prepare(&context, &store, &upload, &request),
            BackupOutcome::Making
        );
        let now = made(&context, &store).await;
        assert!(!now.downloaded);
        assert_eq!(
            replace(FIRST_SENTENCE, SECOND_SENTENCE),
            RestoreOutcome::Refused {
                problem: RestoreProblem::NotDownloaded
            },
            "made, but not yet downloaded"
        );
        let sent = download_to_the_end(&context, &store, &now).await;
        // The backup of now holds the van and Pat, so they could be had back.
        let manifest = domain::archive::read_manifest(&entry(&sent, MANIFEST_FILE)).unwrap();
        let data = domain::archive::read_data(&manifest, &entry(&sent, DATA_FILE)).unwrap();
        assert_eq!(data.vehicles.len(), 2);
        assert_eq!(data.people.len(), 3);

        // ③ and ④: each sentence as shown (capitals and the full stop don't matter).
        for (first, second) in [
            ("I am about to overwrite everything", SECOND_SENTENCE),
            (FIRST_SENTENCE, "Yes"),
            ("", ""),
        ] {
            assert_eq!(
                replace(first, second),
                RestoreOutcome::Refused {
                    problem: RestoreProblem::Mistyped
                }
            );
        }
        let before = database_id(&database).await;
        assert_eq!(
            replace(
                "i am about to overwrite everything in this database",
                "YES, I WANT TO DELETE ALL OF THE DATA AND WRITE NEW DATA."
            ),
            RestoreOutcome::Started
        );
        let RestoreOutcome::Restored { passwords, .. } = restored(&upload).await else {
            panic!("not restored");
        };

        // No temporary passwords: everyone in the backup had one here.
        assert!(passwords.is_empty(), "{passwords:?}");
        replaced(&database, &admin, &sam, truck, before).await;
        // The result was given once.
        assert_eq!(restore::status(&upload), RestoreOutcome::NotAllowed);
    }
}
