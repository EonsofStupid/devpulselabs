//! The adapter against a real Postgres (plan `backend-postgres` §3.8):
//! nothing is mocked. `cargo green` sets `DPL_TEST_BACKEND` to a server the
//! tests may create databases on; each test makes its own scratch database.
//! Without it these tests fail: they never skip.

use crate::address::{Address, Secret};
use crate::migrate::{self, MIGRATIONS};
use crate::scratch::Scratch;
use crate::worker::{Health, Worker};
use crate::{probe, Backend, BackendError};
use dpl_ai_core::bots::{BotDraft, BotStore};
use dpl_workflows::taxonomy::TaxonomyStore;
use std::time::{Duration, Instant};

fn admin() -> (Address, Secret) {
    let url = std::env::var("DPL_TEST_BACKEND").unwrap_or_else(|_| {
        panic!(
            "DPL_TEST_BACKEND is not set. The backend tests need a real Postgres: \
             `cargo green` sets it from this computer's backend (`cargo xtask backend up`), \
             and a CI lane sets it to its own."
        )
    });
    Address::from_url(&url).expect("DPL_TEST_BACKEND is a postgres:// address")
}

fn scratch(label: &str) -> Scratch {
    let (address, secret) = admin();
    Scratch::create(&address, &secret, label).expect("a scratch database")
}

fn client(scratch: &Scratch) -> postgres::Client {
    scratch
        .address()
        .config(scratch.secret())
        .connect(postgres::NoTls)
        .expect("connects")
}

#[test]
fn an_empty_database_gets_every_migration_once() {
    let db = scratch("migrate");
    assert_eq!(
        probe(&db.address(), db.secret()).expect("probe").schema,
        None,
        "a new database was never migrated"
    );
    let backend = Backend::open(&db.address(), db.secret()).expect("opens");
    assert_eq!(backend.schema(), migrate::latest());
    drop(backend);
    let again = Backend::open(&db.address(), db.secret()).expect("opens again");
    assert_eq!(again.schema(), migrate::latest());
    let rows: i64 = client(&db)
        .query_one("select count(*) from backend.migrations", &[])
        .expect("count")
        .get(0);
    assert_eq!(usize::try_from(rows).expect("a count"), MIGRATIONS.len());
    let seen = probe(&db.address(), db.secret()).expect("probe");
    assert_eq!(seen.schema, Some(migrate::latest()));
    assert!(!seen.server.is_empty());
}

#[test]
fn two_opens_at_once_apply_each_migration_once() {
    let db = scratch("race");
    let (address, secret) = (db.address(), db.secret().clone());
    let racers: Vec<_> = (0..2)
        .map(|_| {
            let (address, secret) = (address.clone(), secret.clone());
            std::thread::spawn(move || Backend::open(&address, &secret).map(|b| b.schema()))
        })
        .collect();
    for racer in racers {
        assert_eq!(
            racer.join().expect("joined").expect("opens"),
            migrate::latest()
        );
    }
    let rows: i64 = client(&db)
        .query_one("select count(*) from backend.migrations", &[])
        .expect("count")
        .get(0);
    assert_eq!(usize::try_from(rows).expect("a count"), MIGRATIONS.len());
}

#[test]
fn a_newer_or_edited_schema_is_refused_and_left_alone() {
    let db = scratch("refuse");
    drop(Backend::open(&db.address(), db.secret()).expect("opens"));
    let newer = i32::try_from(migrate::latest() + 1).expect("fits");
    client(&db)
        .execute(
            "insert into backend.migrations (version, name, sha256) values ($1, 'future', 'x')",
            &[&newer],
        )
        .expect("a future row");
    assert_eq!(
        Backend::open(&db.address(), db.secret()).err(),
        Some(BackendError::NewerSchema {
            found: migrate::latest() + 1,
            known: migrate::latest()
        })
    );
    let mut direct = client(&db);
    direct
        .execute(
            "delete from backend.migrations where version = $1",
            &[&newer],
        )
        .expect("removed");
    direct
        .execute(
            "update backend.migrations set sha256 = 'edited' where version = 1",
            &[],
        )
        .expect("edited");
    assert_eq!(
        Backend::open(&db.address(), db.secret()).err(),
        Some(BackendError::ChangedMigration { version: 1 })
    );
}

#[test]
fn a_server_that_does_not_answer_is_named_plainly() {
    let nowhere = Address::installed("127.0.0.1", 1, "devpulselabs", "devpulselabs");
    let error = Backend::open(&nowhere, &Secret::new("x"))
        .err()
        .expect("nothing listens on port 1");
    assert!(matches!(error, BackendError::Unreachable { .. }));
    assert!(
        error
            .to_string()
            .starts_with("Postgres on 127.0.0.1:1, database devpulselabs did not answer"),
        "{error}"
    );
}

fn wait_for(worker: &Worker, done: impl Fn(&Health) -> bool) -> Health {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let health = worker.health();
        if done(&health) || Instant::now() > deadline {
            return health;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_worker_reports_ready_not_set_up_and_not_reachable() {
    let root = std::env::temp_dir().join(format!("dpl-backend-worker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);

    let db = scratch("worker");
    let ready_dir = root.join("ready");
    db.address().save(&ready_dir, db.secret()).expect("saved");
    let worker = Worker::start(Some(ready_dir), None, || {}).expect("starts");
    let health = wait_for(&worker, Health::is_ready);
    assert_eq!(
        health,
        Health::Ready {
            address: db.address().to_string(),
            schema: migrate::latest()
        }
    );
    worker.retry();
    assert!(
        wait_for(&worker, Health::is_ready).is_ready(),
        "a retry keeps it ready"
    );

    let empty = Worker::start(Some(root.join("empty")), None, || {}).expect("starts");
    let health = wait_for(&empty, |h| matches!(h, Health::NotSetUp { .. }));
    assert_eq!(health.label(), "not set up");
    assert!(
        health.detail().contains("cargo xtask backend up"),
        "{}",
        health.detail()
    );

    let closed_dir = root.join("closed");
    Address::installed("127.0.0.1", 1, "devpulselabs", "devpulselabs")
        .save(&closed_dir, &Secret::new("x"))
        .expect("saved");
    let closed = Worker::start(Some(closed_dir), None, || {}).expect("starts");
    let health = wait_for(&closed, |h| matches!(h, Health::Unreachable { .. }));
    assert_eq!(health.label(), "not reachable");

    // A store call runs on the backend's thread; without a backend it is
    // answered with the reason, never left waiting.
    let answer = worker.run(|backend| backend.bots().bots());
    let bots = answer
        .recv_timeout(Duration::from_secs(10))
        .expect("answered")
        .expect("read");
    assert!(bots.is_empty());
    let refused = closed
        .run(|backend| backend.bots().bots())
        .recv_timeout(Duration::from_secs(10))
        .expect("answered");
    assert_eq!(refused.err(), Some(health.detail()));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_seeded_taxonomy_is_written_once_and_the_operator_can_add_to_it() {
    let db = scratch("taxonomy");
    let mut backend = Backend::open(&db.address(), db.secret()).expect("opens");
    let seeded = backend.taxonomy().boundaries().expect("read");
    let slugs: Vec<&str> = seeded.iter().map(|b| b.slug.as_str()).collect();
    assert_eq!(slugs, ["development", "content"]);
    assert_eq!(seeded[0].tasks.len(), 6);
    assert!(seeded
        .iter()
        .all(|b| b.seeded && b.tasks.iter().all(|t| t.seeded)));
    drop(backend);

    let mut backend = Backend::open(&db.address(), db.secret()).expect("opens again");
    let again = backend.taxonomy().boundaries().expect("read");
    assert_eq!(
        again, seeded,
        "a second open adds nothing and keeps every id"
    );

    let development = again[0].id.clone();
    let mut store = backend.taxonomy();
    let added = store
        .add_task(&development, " Code review! ")
        .expect("added");
    assert_eq!(
        (added.slug.as_str(), added.name.as_str(), added.seeded),
        ("code-review", "Code review!", false)
    );
    assert!(store
        .add_task(&development, "code review")
        .unwrap_err()
        .contains("already a task"));
    assert!(store.add_task(&development, "!!!").is_err());
    let tasks = &store.boundaries().expect("read")[0].tasks;
    assert_eq!(
        tasks.last().map(|t| t.id.as_str()),
        Some(added.id.as_str()),
        "seed order first"
    );

    let built_in = again[0].tasks[0].id.clone();
    assert!(store
        .remove_task(&built_in)
        .unwrap_err()
        .contains("built-in"));
    store.remove_task(&added.id).expect("removed");
    assert_eq!(store.boundaries().expect("read"), seeded);
    assert!(store.remove_task("not-an-id").is_err());
}

#[test]
fn a_bot_is_kept_until_deleted_with_its_provider_instructions_and_tasks() {
    let db = scratch("bots");
    let mut backend = Backend::open(&db.address(), db.secret()).expect("opens");
    let boundaries = backend.taxonomy().boundaries().expect("read");
    let (development, content) = (&boundaries[0], &boundaries[1]);
    let draft = BotDraft {
        name: "Code reviewer".into(),
        provider: "codex".into(),
        profile: None,
        instructions: "Find the bug, then say why.".into(),
        example_role: Some("skeptic".into()),
        boundary: development.id.clone(),
        tasks: vec![
            development.tasks[4].id.clone(),
            development.tasks[5].id.clone(),
        ],
    };
    let saved = backend.bots().save(None, &draft).expect("saved");
    assert_eq!(saved.draft, draft);
    drop(backend);

    let mut backend = Backend::open(&db.address(), db.secret()).expect("opens again");
    assert_eq!(
        backend.bots().bots().expect("read"),
        vec![saved.clone()],
        "kept across opens"
    );

    let mut edited = draft.clone();
    edited.name = "Strict reviewer".into();
    edited.tasks = vec![development.tasks[4].id.clone()];
    let again = backend
        .bots()
        .save(Some(&saved.id), &edited)
        .expect("edited");
    assert_eq!(again.id, saved.id, "an edit keeps the bot's id");
    assert_eq!(backend.bots().bots().expect("read")[0].draft, edited);

    let mut wrong = draft.clone();
    wrong.tasks = vec![content.tasks[0].id.clone()];
    assert!(backend
        .bots()
        .save(None, &wrong)
        .unwrap_err()
        .contains("not part of"));
    let mut lost = draft.clone();
    lost.provider = "local".into();
    lost.profile = Some("local-1".into());
    assert!(backend
        .bots()
        .save(None, &lost)
        .unwrap_err()
        .contains("is gone"));
    let mut empty = draft.clone();
    empty.instructions = " ".into();
    assert_eq!(
        backend.bots().save(None, &empty).unwrap_err(),
        "Write the bot's instructions."
    );

    let own = backend
        .taxonomy()
        .add_task(&development.id, "Pairing")
        .expect("a task of the operator's own");
    let mut with_own = edited.clone();
    with_own.tasks.push(own.id.clone());
    backend
        .bots()
        .save(Some(&saved.id), &with_own)
        .expect("saved with it");
    backend.taxonomy().remove_task(&own.id).expect("removed");
    assert_eq!(
        backend.bots().bots().expect("read")[0].draft.tasks,
        edited.tasks,
        "a removed task leaves the bot, the bot stays"
    );

    backend.bots().delete(&saved.id).expect("deleted");
    assert!(backend.bots().bots().expect("read").is_empty());
    backend
        .bots()
        .delete(&saved.id)
        .expect("deleting twice is not an error");
}

#[test]
fn profiles_and_activation_evidence_round_trip_with_no_secret_column() {
    use dpl_ai_accounts::{AccountStore, ActivationLedger, EvidenceState};
    use dpl_ai_core::approval::PermissionMode;
    use dpl_ai_core::provider::ProviderId;
    use dpl_ai_profiles::{
        ProfileStore, ProviderConfigurationKind, ProviderProfile, ProviderProfileDraft,
    };

    let db = scratch("accounts");
    let mut backend = Backend::open(&db.address(), db.secret()).expect("opens");

    let mut draft = ProviderProfileDraft::for_kind(ProviderConfigurationKind::Local);
    draft.display_name = "Studio model".into();
    draft.model = "devpulse-8b".into();
    let profile = ProviderProfile::create(draft).expect("profile");
    backend.profiles().save(&profile).expect("saved");
    backend
        .profiles()
        .save(&profile)
        .expect("saving again replaces");
    assert_eq!(
        backend.profiles().profiles().expect("read"),
        vec![profile.clone()]
    );

    let development = backend.taxonomy().boundaries().expect("read")[0].id.clone();
    let local_bot = BotDraft {
        name: "Local helper".into(),
        provider: "local".into(),
        profile: Some(profile.key.as_str().to_owned()),
        instructions: "Answer briefly.".into(),
        example_role: None,
        boundary: development,
        tasks: Vec::new(),
    };
    backend
        .bots()
        .save(None, &local_bot)
        .expect("a bot can point at a profile now");

    let mut ledger = ActivationLedger::new();
    ledger.record_ready_for_attempt(ProviderId("codex"), Some(7), "0.163.0", "chatgpt");
    ledger.record_failed(ProviderId("grok"), "0.2.112", "device_code", "timeout");
    ledger.set_permission_mode(ProviderId("codex"), PermissionMode::ReadOnly);
    for write in ledger.take_writes() {
        backend.accounts().write(&write).expect("kept");
    }
    let stored = backend.accounts().evidence().expect("read");
    assert_eq!(stored.len(), 2);
    let codex = ledger.get(ProviderId("codex")).expect("in memory");
    assert_eq!(
        stored.iter().find(|e| e.provider_id == "codex"),
        Some(&codex),
        "to the millisecond"
    );
    assert_eq!(
        stored
            .iter()
            .find(|e| e.provider_id == "grok")
            .map(|e| e.state),
        Some(EvidenceState::Failed)
    );
    assert_eq!(
        backend.accounts().permission_modes().expect("read"),
        vec![("codex".to_owned(), PermissionMode::ReadOnly)]
    );

    let columns: Vec<String> = client(&db)
        .query(
            "select column_name from information_schema.columns
             where table_schema = 'ai' and table_name in ('provider_activations', 'provider_settings', 'provider_profiles')",
            &[],
        )
        .expect("columns")
        .iter()
        .map(|row| row.get(0))
        .collect();
    for forbidden in [
        "access_token",
        "refresh_token",
        "device_code",
        "auth_url",
        "cookie",
        "password",
        "api_key",
    ] {
        assert!(
            !columns.iter().any(|column| column == forbidden),
            "{forbidden} must never be a column"
        );
    }
}

/// Carried mode on the depot's real Postgres (Windows first, plan §3.9).
/// `cargo green` sets `DPL_TEST_POSTGRES_BIN` to the pinned binaries; a CI
/// lane sets its own. Without it the test fails: it never skips.
#[cfg(windows)]
#[test]
fn the_apps_own_postgres_starts_is_shared_dumps_stops_and_comes_back() {
    use crate::carried::{self, Setup};
    let bin = std::env::var_os("DPL_TEST_POSTGRES_BIN").unwrap_or_else(|| {
        panic!("DPL_TEST_POSTGRES_BIN is not set: `cargo green` sets it to the depot's Postgres bin folder")
    });
    let root = std::env::temp_dir().join(format!("dpl-carried-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("backend");
    let setup = Setup {
        bin: std::path::PathBuf::from(bin),
        dump: Some(root.join("library").join(carried::DUMP_FILE)),
    };
    let worker = Worker::start(Some(home.clone()), Some(setup.clone()), || {}).expect("starts");
    let health = wait_for(&worker, Health::is_ready);
    assert!(
        health.is_ready(),
        "from cold, DevPULSE's own Postgres is up: {health:?}"
    );
    let saved = worker
        .run(|backend| {
            let work = backend.taxonomy().boundaries()?;
            backend.bots().save(
                None,
                &BotDraft {
                    name: "Carried".into(),
                    provider: "codex".into(),
                    instructions: "Stay put.".into(),
                    boundary: work[0].id.clone(),
                    ..BotDraft::default()
                },
            )
        })
        .recv_timeout(Duration::from_secs(20))
        .expect("answered")
        .expect("saved");

    let second =
        Worker::start(Some(home.clone()), Some(setup.clone()), || {}).expect("a second window");
    assert!(
        wait_for(&second, Health::is_ready).is_ready(),
        "the second window shares the server"
    );
    drop(second);

    worker.shutdown(Duration::from_secs(60));
    assert!(
        setup.dump.as_ref().expect("dump").is_file(),
        "the library's dump is written"
    );
    let (_, secret) = Address::load(&home).expect("the carried address is kept");
    let data = carried::data_folder(&home, carried::major(&setup).expect("major"));
    assert!(
        !data.join("postmaster.pid").exists(),
        "and the server stopped"
    );

    std::fs::remove_dir_all(&data).expect("the data folder removed");
    let running = carried::ensure(&setup, &home, &secret).expect("made again");
    assert!(
        running.restored,
        "a new data folder is filled from the dump"
    );
    let mut backend = Backend::open(&running.address, &secret).expect("opens");
    let bots = backend.bots().bots().expect("read");
    assert_eq!(
        bots.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
        [saved.id.as_str()]
    );
    drop(backend);
    carried::stop(&setup, &home).expect("stopped");
    let _ = std::fs::remove_dir_all(&root);
}
