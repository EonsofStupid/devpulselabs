//! The one backend adapter (plan `backend-postgres` §3.2).
//!
//! This is the only crate that knows which engine holds DevPULSE's lasting
//! records: the driver, the SQL, the migrations and the address all live
//! here. Each domain declares what it needs as a port (a trait and its
//! records) in its own pure crate, and this crate implements the ports.
//! Changing the engine means a new implementation of the ports here; no
//! surface or domain code changes.
//!
//! - [`address`]: where the backend is, read from the platform's state
//!   folder, which the caller passes.
//! - [`carried`]: DevPULSE's own Postgres, started and stopped by the app.
//! - [`migrate`]: the schema's numbered history.
//! - [`worker`]: the backend's own thread, so the app never waits on it.
//! - [`scratch`]: a database of its own for one test or one drill.
//! - [`work`]: the work taxonomy's store (`dpl_workflows::taxonomy`).
//! - [`ai`]: saved bots, provider profiles and activation evidence.

pub mod address;
pub mod ai;
pub mod carried;
pub mod migrate;
pub mod scratch;
pub mod work;
pub mod worker;

#[cfg(test)]
mod tests;

use address::{Address, Secret};
use std::fmt;
use std::path::PathBuf;

/// Why the backend cannot be used, in the operator's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    /// No `backend.json` on this computer yet.
    NotSetUp { dir: PathBuf },
    /// A file that exists but cannot be used.
    Unreadable { path: PathBuf, reason: String },
    /// The server did not answer.
    Unreachable { address: String, reason: String },
    /// The backend was moved on by a newer DevPULSE.
    NewerSchema { found: u32, known: u32 },
    /// An applied migration's file has changed since.
    ChangedMigration { version: u32 },
    /// A migration failed; nothing of it was kept.
    Migration { version: u32, reason: String },
    /// A query failed.
    Query { reason: String },
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotSetUp { dir } => write!(
                f,
                "No backend is set up on this computer: {} has no {}. \
                 Run `cargo xtask backend up`.",
                dir.display(),
                address::FILE
            ),
            Self::Unreadable { path, reason } => {
                write!(f, "{} cannot be used: {reason}", path.display())
            }
            Self::Unreachable { address, reason } => {
                write!(f, "{address} did not answer: {reason}")
            }
            Self::NewerSchema { found, known } => write!(
                f,
                "The backend's schema is number {found}, newer than this \
                 DevPULSE knows ({known}). Nothing was changed; update DevPULSE."
            ),
            Self::ChangedMigration { version } => write!(
                f,
                "Migration {version} was edited after it was applied. \
                 Nothing was changed; a schema change is always a new file."
            ),
            Self::Migration { version, reason } => write!(
                f,
                "Migration {version} failed, and none of it was kept: {reason}"
            ),
            Self::Query { reason } => write!(f, "The backend refused a query: {reason}"),
        }
    }
}

impl std::error::Error for BackendError {}

/// The whole error, its causes included: a driver's own message is often in
/// its source.
fn plain(error: &postgres::Error) -> String {
    let mut text = error.to_string();
    let mut next = std::error::Error::source(error);
    while let Some(cause) = next {
        let line = cause.to_string();
        if !text.contains(&line) {
            text.push_str(": ");
            text.push_str(&line);
        }
        next = cause.source();
    }
    text
}

fn connect(address: &Address, secret: &Secret) -> Result<postgres::Client, BackendError> {
    address
        .config(secret)
        .connect(postgres::NoTls)
        .map_err(|error| BackendError::Unreachable {
            address: address.to_string(),
            reason: plain(&error),
        })
}

/// An open backend, its schema brought up to date.
pub struct Backend {
    client: postgres::Client,
    address: Address,
    schema: u32,
}

impl Backend {
    /// Connects, applies every migration the backend lacks, and brings the
    /// seeded records up to date. A newer schema is refused before anything
    /// is written.
    pub fn open(address: &Address, secret: &Secret) -> Result<Self, BackendError> {
        let mut client = connect(address, secret)?;
        let schema = migrate::apply(&mut client)?;
        let seed = dpl_workflows::taxonomy::seed().map_err(|reason| BackendError::Query {
            reason: format!("the compiled-in taxonomy: {reason}"),
        })?;
        work::seed(&mut client, &seed)?;
        Ok(Self {
            client,
            address: address.clone(),
            schema,
        })
    }

    pub fn schema(&self) -> u32 {
        self.schema
    }

    pub fn address(&self) -> &Address {
        &self.address
    }

    /// Provider profiles' store.
    pub fn profiles(&mut self) -> ai::Profiles<'_> {
        ai::Profiles {
            client: &mut self.client,
        }
    }

    /// Activation evidence and permission modes.
    pub fn accounts(&mut self) -> ai::Accounts<'_> {
        ai::Accounts {
            client: &mut self.client,
        }
    }

    /// Saved bots' store.
    pub fn bots(&mut self) -> ai::Bots<'_> {
        ai::Bots {
            client: &mut self.client,
        }
    }

    /// The work taxonomy's store.
    pub fn taxonomy(&mut self) -> work::Taxonomy<'_> {
        work::Taxonomy {
            client: &mut self.client,
        }
    }

    /// How many other DevPULSE connections this server has (other windows),
    /// so a closing window does not stop it under them.
    pub fn others_connected(&mut self) -> Result<i64, BackendError> {
        self.client
            .query_one(
                "select count(*) from pg_stat_activity
                 where application_name = 'devpulselabs' and pid <> pg_backend_pid()",
                &[],
            )
            .map(|row| row.get(0))
            .map_err(|error| BackendError::Query {
                reason: plain(&error),
            })
    }

    /// Whether the connection still answers.
    pub fn ping(&mut self) -> Result<(), BackendError> {
        self.client
            .simple_query("select 1")
            .map(|_| ())
            .map_err(|error| BackendError::Unreachable {
                address: self.address.to_string(),
                reason: plain(&error),
            })
    }
}

/// Every table of DevPULSE's schemas with its row count, read without
/// changing anything: how a one-time move proves both sides hold the same.
pub fn table_counts(
    address: &Address,
    secret: &Secret,
) -> Result<Vec<(String, i64)>, BackendError> {
    let mut client = connect(address, secret)?;
    let failed = |error: postgres::Error| BackendError::Query {
        reason: plain(&error),
    };
    let tables: Vec<String> = client
        .query(
            "select table_schema || '.' || table_name from information_schema.tables
             where table_schema in ('backend', 'work', 'ai', 'chat', 'knowledge', 'library', 'app')
               and table_type = 'BASE TABLE'
             order by 1",
            &[],
        )
        .map_err(failed)?
        .iter()
        .map(|row| row.get(0))
        .collect();
    tables
        .into_iter()
        .map(|table| {
            // The names come from the catalog query above, not from input.
            let count: i64 = client
                .query_one(&format!("select count(*) from {table}"), &[])
                .map_err(failed)?
                .get(0);
            Ok((table, count))
        })
        .collect()
}

/// What a backend says about itself, read without changing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// The server's own version, as it reports it.
    pub server: String,
    /// The schema number; `None` when it was never migrated.
    pub schema: Option<u32>,
}

/// Connects, reads the server version and the schema number, and changes
/// nothing.
pub fn probe(address: &Address, secret: &Secret) -> Result<Probe, BackendError> {
    let mut client = connect(address, secret)?;
    let server = client
        .query_one("show server_version", &[])
        .map_err(|error| BackendError::Query {
            reason: plain(&error),
        })?
        .get(0);
    Ok(Probe {
        server,
        schema: migrate::current(&mut client)?,
    })
}
