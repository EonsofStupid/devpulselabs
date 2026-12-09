//! Where the backend is: one `dpl.backend/1` document and its secret, kept
//! machine-local in the platform's state folder (plan `backend-postgres`
//! §3.3), never in the library or git. The caller passes the folder; this
//! crate never looks for it.

use crate::BackendError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;
use std::time::Duration;

/// The document's version. A newer major is refused.
pub const SCHEMA: &str = "dpl.backend/1";
/// The folder's name inside the platform's state folder.
pub const FOLDER: &str = "backend";
/// The address document.
pub const FILE: &str = "backend.json";
/// The database password, alone in its own file.
pub const SECRET_FILE: &str = "secret";

/// How long a connection attempt may take before the backend counts as not
/// reachable.
const CONNECT_WAIT: Duration = Duration::from_secs(5);

/// Who runs the server. Service mode arrives in BE7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// DevPULSE runs its own Postgres from the depot (BE-C, the default).
    /// The port is the one it listens on now; `backend.json` keeps 0.
    Carried,
    /// Already running (a Docker container, a server on the network or the
    /// web); the app is given its address and never starts or stops it.
    Installed,
}

/// Where the backend answers. It names no password: that is [`Secret`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    pub schema: String,
    pub mode: Mode,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
}

/// The database password. Its `Debug` says only that it exists, so it never
/// reaches a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// A new password: 256 bits from four OS-seeded hashers, the
    /// workspace's one entropy source (the seam's launch token is made the
    /// same way).
    pub fn generate() -> Self {
        use std::hash::{BuildHasher, Hasher};
        Self(
            (0..4u64)
                .map(|part| {
                    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
                    hasher.write_u64(part);
                    hasher.write_u128(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |elapsed| elapsed.as_nanos()),
                    );
                    hasher.write_u32(std::process::id());
                    format!("{:016x}", hasher.finish())
                })
                .collect(),
        )
    }

    /// No password: the server trusts this computer (a CI lane's Postgres).
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl Address {
    /// A server that is already running.
    pub fn installed(host: &str, port: u16, database: &str, user: &str) -> Self {
        Self {
            schema: SCHEMA.to_owned(),
            mode: Mode::Installed,
            host: host.to_owned(),
            port,
            database: database.to_owned(),
            user: user.to_owned(),
        }
    }

    /// DevPULSE's own server, on this computer, at `port`.
    pub fn carried(port: u16) -> Self {
        Self {
            mode: Mode::Carried,
            ..Self::installed(
                "127.0.0.1",
                port,
                crate::carried::DATABASE,
                crate::carried::USER,
            )
        }
    }

    /// Reads the address and its secret from `dir`.
    pub fn load(dir: &Path) -> Result<(Self, Secret), BackendError> {
        let file = dir.join(FILE);
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(BackendError::NotSetUp {
                    dir: dir.to_path_buf(),
                })
            }
            Err(error) => {
                return Err(BackendError::Unreadable {
                    path: file,
                    reason: error.to_string(),
                })
            }
        };
        let address: Self =
            serde_json::from_str(&text).map_err(|error| BackendError::Unreadable {
                path: file.clone(),
                reason: error.to_string(),
            })?;
        if address.schema != SCHEMA {
            return Err(BackendError::Unreadable {
                path: file,
                reason: format!("it is `{}`; this app reads `{SCHEMA}`", address.schema),
            });
        }
        // The secret file must exist; an empty one means the server asks for
        // no password (a CI lane's trust-auth Postgres), as an empty
        // `DPL_TEST_BACKEND` password does.
        let secret_file = dir.join(SECRET_FILE);
        let secret =
            std::fs::read_to_string(&secret_file).map_err(|error| BackendError::Unreadable {
                path: secret_file.clone(),
                reason: error.to_string(),
            })?;
        Ok((address, Secret::new(secret.trim())))
    }

    /// Writes the address and its secret into `dir`, each through a
    /// temporary file, so a crash never leaves half a file.
    pub fn save(&self, dir: &Path, secret: &Secret) -> Result<(), BackendError> {
        let unwritable = |path: &Path, error: std::io::Error| BackendError::Unreadable {
            path: path.to_path_buf(),
            reason: format!("it could not be written: {error}"),
        };
        std::fs::create_dir_all(dir).map_err(|error| unwritable(dir, error))?;
        let text =
            serde_json::to_string_pretty(self).map_err(|error| BackendError::Unreadable {
                path: dir.join(FILE),
                reason: error.to_string(),
            })?;
        for (name, body) in [(FILE, text.as_str()), (SECRET_FILE, secret.expose())] {
            let path = dir.join(name);
            let staged = dir.join(format!("{name}.tmp"));
            std::fs::write(&staged, body).map_err(|error| unwritable(&staged, error))?;
            restrict(&staged).map_err(|error| unwritable(&staged, error))?;
            std::fs::rename(&staged, &path).map_err(|error| unwritable(&path, error))?;
        }
        Ok(())
    }

    /// Reads `postgres://user:password@host:port/database`, the form a CI
    /// lane sets in `DPL_TEST_BACKEND`. Percent-encoding is decoded.
    pub fn from_url(url: &str) -> Result<(Self, Secret), BackendError> {
        let bad = |reason: &str| BackendError::Unreadable {
            path: "DPL_TEST_BACKEND".into(),
            reason: reason.to_owned(),
        };
        let config: postgres::Config = url
            .parse()
            .map_err(|_| bad("it is not a postgres:// address"))?;
        let host = config
            .get_hosts()
            .iter()
            .find_map(tcp)
            .ok_or_else(|| bad("it names no host"))?
            .to_owned();
        let port = config.get_ports().first().copied().unwrap_or(5432);
        let user = config.get_user().ok_or_else(|| bad("it names no user"))?;
        let database = config.get_dbname().unwrap_or(user).to_owned();
        let password = config
            .get_password()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .unwrap_or_default();
        Ok((
            Self::installed(&host, port, &database, user),
            Secret::new(password),
        ))
    }

    /// `postgres://user:password@host:port/database`, the form
    /// `DPL_TEST_BACKEND` carries. It holds the password: hand it to a child
    /// process's environment, never to a log.
    pub fn url(&self, secret: &Secret) -> String {
        format!(
            "postgres://{}:{}@{}:{}/{}",
            encode(&self.user),
            encode(secret.expose()),
            self.host,
            self.port,
            encode(&self.database)
        )
    }

    /// The same server, another database: a scratch database's address.
    pub fn with_database(&self, database: &str) -> Self {
        Self {
            database: database.to_owned(),
            ..self.clone()
        }
    }

    pub(crate) fn config(&self, secret: &Secret) -> postgres::Config {
        let mut config = postgres::Config::new();
        config
            .host(&self.host)
            .port(self.port)
            .user(&self.user)
            .dbname(&self.database)
            .application_name("devpulselabs")
            .connect_timeout(CONNECT_WAIT);
        if !secret.expose().is_empty() {
            config.password(secret.expose());
        }
        config
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Postgres on {}:{}, database {}",
            self.host, self.port, self.database
        )
    }
}

/// Percent-encodes everything but the URL's unreserved characters.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// A host's network name. A Unix socket (Unix only) is not an address this
/// app connects to.
fn tcp(host: &postgres::config::Host) -> Option<&str> {
    match host {
        postgres::config::Host::Tcp(name) => Some(name),
        #[cfg(unix)]
        postgres::config::Host::Unix(_) => None,
    }
}

/// Only this user may read the files (Windows keeps the per-user state
/// folder private already).
fn restrict(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dpl-backend-address-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn an_address_and_its_secret_round_trip() {
        let dir = scratch("round-trip");
        let address = Address::installed("127.0.0.1", 57341, "devpulselabs", "devpulselabs");
        address.save(&dir, &Secret::new("s3cret")).expect("saved");
        let (read, secret) = Address::load(&dir).expect("loaded");
        assert_eq!(read, address);
        assert_eq!(secret, Secret::new("s3cret"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_address_means_not_set_up_and_a_newer_one_is_refused() {
        let dir = scratch("missing");
        assert!(matches!(
            Address::load(&dir),
            Err(BackendError::NotSetUp { .. })
        ));
        std::fs::create_dir_all(&dir).expect("dir");
        let mut newer = Address::installed("127.0.0.1", 1, "d", "u");
        newer.schema = "dpl.backend/2".to_owned();
        std::fs::write(dir.join(FILE), serde_json::to_string(&newer).expect("json"))
            .expect("written");
        std::fs::write(dir.join(SECRET_FILE), "x").expect("written");
        let error = Address::load(&dir).expect_err("newer");
        assert!(error.to_string().contains("dpl.backend/2"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_secret_means_no_password_and_a_missing_one_is_refused() {
        let dir = scratch("empty-secret");
        let address = Address::installed("127.0.0.1", 5433, "postgres", "dpl_ci");
        address.save(&dir, &Secret::new("")).expect("saved");
        let (read, secret) = Address::load(&dir).expect("an empty secret loads");
        assert_eq!(read, address);
        assert!(secret.is_empty());
        std::fs::remove_file(dir.join(SECRET_FILE)).expect("removed");
        assert!(matches!(
            Address::load(&dir),
            Err(BackendError::Unreadable { .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_ci_url_reads_with_its_encoded_password() {
        let (address, secret) =
            Address::from_url("postgres://ci:p%40ss@127.0.0.1:5433/postgres").expect("url");
        assert_eq!(
            address,
            Address::installed("127.0.0.1", 5433, "postgres", "ci")
        );
        assert_eq!(secret, Secret::new("p@ss"));
        assert!(Address::from_url("not a url").is_err());
    }

    #[test]
    fn a_url_round_trips_and_a_new_secret_is_long_and_fresh() {
        let address = Address::installed("127.0.0.1", 57341, "devpulselabs", "devpulselabs");
        let secret = Secret::new("p@ss word/1");
        let (read, read_secret) = Address::from_url(&address.url(&secret)).expect("url");
        assert_eq!((read, read_secret), (address, secret));
        let (one, two) = (Secret::generate(), Secret::generate());
        assert_eq!(one.expose().len(), 64);
        assert_ne!(one, two);
    }

    #[test]
    fn the_secret_never_prints() {
        let secret = Secret::new("hunter2");
        assert_eq!(format!("{secret:?}"), "Secret(..)");
        let address = Address::installed("127.0.0.1", 57341, "devpulselabs", "devpulselabs");
        assert_eq!(
            address.to_string(),
            "Postgres on 127.0.0.1:57341, database devpulselabs"
        );
    }
}
