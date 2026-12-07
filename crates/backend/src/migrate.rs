//! The schema's history (plan `backend-postgres` §3.1): numbered,
//! forward-only SQL files in `migrations/`, applied in order and recorded in
//! `backend.migrations` with each file's sha256. A backend whose schema is
//! newer than this build knows, or whose applied file has since changed, is
//! refused before anything is written.

use crate::BackendError;
use sha2::{Digest, Sha256};

/// One schema change, as authored in `migrations/`.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: u32,
    pub name: &'static str,
    pub sql: &'static str,
}

impl Migration {
    /// Its file in `migrations/`: `V0001__backend.sql`.
    pub fn file_name(&self) -> String {
        format!("V{:04}__{}.sql", self.version, self.name)
    }

    fn sha256(&self) -> String {
        Sha256::digest(self.sql.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

/// Every migration this build knows, in order. A census test pins it to the
/// folder.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "backend",
        sql: include_str!("../migrations/V0001__backend.sql"),
    },
    Migration {
        version: 2,
        name: "work",
        sql: include_str!("../migrations/V0002__work.sql"),
    },
    Migration {
        version: 3,
        name: "ai",
        sql: include_str!("../migrations/V0003__ai.sql"),
    },
];

/// The schema number this build brings a backend to.
pub fn latest() -> u32 {
    MIGRATIONS.last().map_or(0, |migration| migration.version)
}

/// Serializes migration runs across processes: a second window waits, then
/// finds nothing left to apply.
const LOCK: i64 = 0x0044_504C_4245; // "DPLBE"

fn query(error: postgres::Error) -> BackendError {
    BackendError::Query {
        reason: crate::plain(&error),
    }
}

/// The applied history: each version and the sha256 it was applied with.
fn applied(client: &mut impl postgres::GenericClient) -> Result<Vec<(u32, String)>, BackendError> {
    let exists: bool = client
        .query_one("select to_regclass('backend.migrations') is not null", &[])
        .map_err(query)?
        .get(0);
    if !exists {
        return Ok(Vec::new());
    }
    client
        .query(
            "select version, sha256 from backend.migrations order by version",
            &[],
        )
        .map_err(query)?
        .iter()
        .map(|row| {
            let version: i32 = row.get(0);
            let version = u32::try_from(version).map_err(|_| BackendError::Query {
                reason: format!("a migration has the version {version}"),
            })?;
            Ok((version, row.get(1)))
        })
        .collect()
}

/// Refuses a schema newer than this build, or an applied file since changed.
fn check(history: &[(u32, String)]) -> Result<(), BackendError> {
    if let Some((found, _)) = history.last() {
        if *found > latest() {
            return Err(BackendError::NewerSchema {
                found: *found,
                known: latest(),
            });
        }
    }
    for (version, sha) in history {
        let known = MIGRATIONS
            .iter()
            .find(|migration| migration.version == *version);
        if known.is_none_or(|migration| migration.sha256() != *sha) {
            return Err(BackendError::ChangedMigration { version: *version });
        }
    }
    Ok(())
}

/// The schema number, read without changing anything. `None`: the backend
/// was never migrated.
pub fn current(client: &mut postgres::Client) -> Result<Option<u32>, BackendError> {
    Ok(applied(client)?.last().map(|(version, _)| *version))
}

/// Applies every migration the backend lacks, in order, in one transaction
/// under an advisory lock. Returns the schema number.
pub fn apply(client: &mut postgres::Client) -> Result<u32, BackendError> {
    let mut transaction = client.transaction().map_err(query)?;
    transaction
        .execute("select pg_advisory_xact_lock($1)", &[&LOCK])
        .map_err(query)?;
    let history = applied(&mut transaction)?;
    check(&history)?;
    for migration in MIGRATIONS {
        if history
            .iter()
            .any(|(version, _)| *version == migration.version)
        {
            continue;
        }
        let failed = |error: postgres::Error| BackendError::Migration {
            version: migration.version,
            reason: crate::plain(&error),
        };
        transaction.batch_execute(migration.sql).map_err(failed)?;
        let version = i32::try_from(migration.version).map_err(|_| BackendError::Migration {
            version: migration.version,
            reason: "the version does not fit a Postgres integer".to_owned(),
        })?;
        transaction
            .execute(
                "insert into backend.migrations (version, name, sha256) values ($1, $2, $3)",
                &[&version, &migration.name, &migration.sha256()],
            )
            .map_err(failed)?;
    }
    transaction.commit().map_err(query)?;
    Ok(latest())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_matches_the_folder_and_counts_up_from_one() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let mut files: Vec<String> = std::fs::read_dir(&folder)
            .expect("migrations folder")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        let listed: Vec<String> = MIGRATIONS.iter().map(Migration::file_name).collect();
        assert_eq!(files, listed, "migrations/ and MIGRATIONS drifted");
        for (expected, migration) in (1..).zip(MIGRATIONS) {
            assert_eq!(
                migration.version, expected,
                "versions count up from 1 with no gap"
            );
            let on_disk = std::fs::read_to_string(folder.join(migration.file_name()))
                .expect("migration file");
            assert_eq!(on_disk, migration.sql);
        }
    }

    #[test]
    fn a_newer_or_changed_history_is_refused() {
        let first = MIGRATIONS[0];
        assert!(check(&[]).is_ok());
        assert!(check(&[(1, first.sha256())]).is_ok());
        assert!(matches!(
            check(&[(1, first.sha256()), (latest() + 1, "x".into())]),
            Err(BackendError::NewerSchema { .. })
        ));
        assert!(matches!(
            check(&[(1, "edited".into())]),
            Err(BackendError::ChangedMigration { version: 1 })
        ));
    }
}
