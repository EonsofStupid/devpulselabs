//! The adapter against a real Postgres (plan `backend-postgres` §3.8):
//! nothing is mocked. `cargo green` sets `DPL_TEST_BACKEND` to a server the
//! tests may create databases on; each test makes its own scratch database.
//! Without it these tests fail: they never skip.

use crate::address::{Address, Secret};
use crate::migrate::{self, MIGRATIONS};
use crate::scratch::Scratch;
use crate::worker::{Health, Worker};
use crate::{probe, Backend, BackendError};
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
    let worker = Worker::start(Some(ready_dir), || {}).expect("starts");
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

    let empty = Worker::start(Some(root.join("empty")), || {}).expect("starts");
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
    let closed = Worker::start(Some(closed_dir), || {}).expect("starts");
    let health = wait_for(&closed, |h| matches!(h, Health::Unreachable { .. }));
    assert_eq!(health.label(), "not reachable");

    let _ = std::fs::remove_dir_all(&root);
}
