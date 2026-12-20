//! Carried mode (plan `backend-postgres` §3.9): DevPULSE runs its own
//! Postgres, from the tool depot, on this computer only.
//!
//! - **The data folder** is machine-local, one per Postgres major and
//!   platform (`<backend folder>/data/pg19-windows-x86_64`), made on first
//!   use with the generated secret.
//! - **The library's `portable.sql`** carries the records: written on each
//!   clean stop, restored into a new data folder (a new computer, or a new
//!   Postgres major).
//! - **A server already running** on the data folder (another window, or
//!   one left by a crash) is reused, never started twice.
//!
//! Every tool runs quietly (`dpl_proc::quiet`), so no console window flashes
//! over the app.

use crate::address::{Address, Secret};
use crate::BackendError;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The database and role DevPULSE uses on its own server.
pub const DATABASE: &str = "devpulselabs";
pub const USER: &str = "devpulselabs";
/// The library file that carries the records.
pub const DUMP_FILE: &str = "portable.sql";
/// The first loopback port tried.
const FIRST_PORT: u16 = 57_400;
/// How long a start may take.
const START_WAIT: Duration = Duration::from_secs(60);

/// What carried mode needs: the depot's Postgres and where the library keeps
/// its dump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    /// The folder that holds `pg_ctl`, `postgres`, `initdb`, `pg_dump`, `psql`.
    pub bin: PathBuf,
    /// `<library>/accounts/<account>/.userdata/backend/portable.sql`; `None`
    /// when no library is open.
    pub dump: Option<PathBuf>,
}

/// A carried server this process found or started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub address: Address,
    /// This process started it, so this process stops it.
    pub started_here: bool,
    /// The data folder was made now and filled from the library's dump.
    pub restored: bool,
}

fn failed(what: &str, reason: impl std::fmt::Display) -> BackendError {
    BackendError::Unreachable {
        address: "DevPULSE's own Postgres".to_owned(),
        reason: format!("{what}: {reason}"),
    }
}

/// A tool's plain absolute path: `pg_ctl` hands its own path on to the
/// shell that starts the server, which can follow neither a relative path
/// nor a Windows verbatim one (`\\?\D:\…`, what canonicalizing gives).
fn tool(setup: &Setup, name: &str) -> PathBuf {
    let path = setup
        .bin
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    plain(&std::path::absolute(&path).unwrap_or(path))
}

/// `\\?\D:\x` as `D:\x`; any other path as it is.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with(r"UNC\") => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// Runs one Postgres tool quietly; its output on failure.
fn run(
    setup: &Setup,
    name: &str,
    arguments: &[&str],
    password: Option<&Secret>,
) -> Result<String, BackendError> {
    let mut command = Command::new(tool(setup, name));
    command.args(arguments);
    if let Some(secret) = password {
        command.env("PGPASSWORD", secret.expose());
    }
    let output = dpl_proc::quiet(&mut command)
        .output()
        .map_err(|error| failed(name, error))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        Ok(text)
    } else {
        Err(failed(name, text.trim()))
    }
}

/// The server's major version, from `postgres --version`.
pub fn major(setup: &Setup) -> Result<u32, BackendError> {
    let text = run(setup, "postgres", &["--version"], None)?;
    text.split_whitespace()
        .find_map(|word| word.split('.').next()?.parse().ok())
        .ok_or_else(|| failed("postgres --version", text.trim()))
}

/// The data folder for this major and platform.
pub fn data_folder(home: &Path, major: u32) -> PathBuf {
    home.join("data").join(format!(
        "pg{major}-{}-{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    ))
}

/// The port a running server listens on, from its `postmaster.pid`.
fn running_port(data: &Path) -> Option<u16> {
    let text = std::fs::read_to_string(data.join("postmaster.pid")).ok()?;
    text.lines().nth(3)?.trim().parse().ok()
}

fn answers(setup: &Setup, port: u16) -> bool {
    run(
        setup,
        "pg_isready",
        &["-q", "-h", "127.0.0.1", "-p", &port.to_string()],
        None,
    )
    .is_ok()
}

fn free_port() -> Result<u16, BackendError> {
    free_port_in(FIRST_PORT..FIRST_PORT + 200)
}

/// The first free port in `preferred`. Something else can hold that whole
/// range (Windows' host network service reserves blocks of ports for WSL and
/// containers, and they show in no list), so then the system names one.
fn free_port_in(preferred: std::ops::Range<u16>) -> Result<u16, BackendError> {
    let start = preferred.start;
    preferred
        .into_iter()
        .find(|port| std::net::TcpListener::bind(("127.0.0.1", *port)).is_ok())
        .or_else(|| {
            std::net::TcpListener::bind(("127.0.0.1", 0))
                .and_then(|listener| listener.local_addr())
                .map(|address| address.port())
                .ok()
        })
        .ok_or_else(|| {
            failed(
                "a free port",
                format!("none from {start}, and the system offered none"),
            )
        })
}

/// Makes the data folder with the secret; no server runs yet.
fn create(setup: &Setup, data: &Path, secret: &Secret) -> Result<(), BackendError> {
    let parent = data
        .parent()
        .ok_or_else(|| failed("the data folder", "it has no parent"))?;
    std::fs::create_dir_all(parent).map_err(|error| failed("the data folder", error))?;
    let password_file = parent.join(format!("initdb-{}.pw", std::process::id()));
    std::fs::write(&password_file, secret.expose()).map_err(|error| failed("initdb", error))?;
    let data_text = data.to_string_lossy().into_owned();
    let password_arg = format!("--pwfile={}", password_file.to_string_lossy());
    let made = run(
        setup,
        "initdb",
        &[
            "-D",
            &data_text,
            "-U",
            USER,
            &password_arg,
            "-A",
            "scram-sha-256",
            "-E",
            "UTF8",
            "--locale=C",
            "--no-instructions",
        ],
        None,
    );
    let _ = std::fs::remove_file(&password_file);
    made.map(|_| ())
}

/// Starts the server on a free loopback port and waits until it answers.
fn start(setup: &Setup, home: &Path, data: &Path) -> Result<u16, BackendError> {
    let port = free_port()?;
    let log = home.join("log");
    std::fs::create_dir_all(&log).map_err(|error| failed("the log folder", error))?;
    let log_file = log.join("postgres.log").to_string_lossy().into_owned();
    let options = format!("-p {port} -c listen_addresses=127.0.0.1");
    let data_text = data.to_string_lossy().into_owned();
    // No pipes: the server pg_ctl leaves running would inherit them and hold
    // them open, so reading pg_ctl's output would never end. Its words go
    // to a file of their own instead.
    let said = log.join("pg_ctl.log");
    let out = std::fs::File::create(&said).map_err(|error| failed("pg_ctl's log", error))?;
    let err = out
        .try_clone()
        .map_err(|error| failed("pg_ctl's log", error))?;
    let mut command = Command::new(tool(setup, "pg_ctl"));
    command
        .args([
            "start", "-w", "-t", "60", "-D", &data_text, "-l", &log_file, "-o", &options,
        ])
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    let status = dpl_proc::quiet(&mut command)
        .status()
        .map_err(|error| failed("pg_ctl", error))?;
    if !status.success() {
        let words = std::fs::read_to_string(&said).unwrap_or_default();
        return Err(failed(
            "start",
            format!(
                "pg_ctl ended with {status}: {}; see {log_file}",
                words.trim()
            ),
        ));
    }
    let deadline = Instant::now() + START_WAIT;
    while !answers(setup, port) {
        if Instant::now() > deadline {
            return Err(failed(
                "start",
                format!("no answer on 127.0.0.1:{port}; see {log_file}"),
            ));
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(port)
}

/// Makes DevPULSE's database if it is missing. A data folder made just now
/// (`restore`) is filled from the library's dump when there is one; an
/// existing one never is, so no record is doubled.
fn prepare(setup: &Setup, port: u16, secret: &Secret, restore: bool) -> Result<bool, BackendError> {
    let port_text = port.to_string();
    let exists = run(
        setup,
        "psql",
        &[
            "-h",
            "127.0.0.1",
            "-p",
            &port_text,
            "-U",
            USER,
            "-d",
            "postgres",
            "-tAc",
            "select 1 from pg_database where datname = 'devpulselabs'",
        ],
        Some(secret),
    )?;
    if exists.trim() != "1" {
        run(
            setup,
            "psql",
            &[
                "-h",
                "127.0.0.1",
                "-p",
                &port_text,
                "-U",
                USER,
                "-d",
                "postgres",
                "-c",
                "create database devpulselabs",
            ],
            Some(secret),
        )?;
    }
    let Some(dump) = setup.dump.as_ref().filter(|dump| restore && dump.is_file()) else {
        return Ok(false);
    };
    let dump_text = dump.to_string_lossy().into_owned();
    run(
        setup,
        "psql",
        &[
            "-h",
            "127.0.0.1",
            "-p",
            &port_text,
            "-U",
            USER,
            "-d",
            DATABASE,
            "-v",
            "ON_ERROR_STOP=1",
            "--single-transaction",
            "-q",
            "-f",
            &dump_text,
        ],
        Some(secret),
    )?;
    Ok(true)
}

/// Makes sure DevPULSE's own server runs, and says where. A new data folder
/// is filled from the library's dump.
pub fn ensure(setup: &Setup, home: &Path, secret: &Secret) -> Result<Running, BackendError> {
    let data = data_folder(home, major(setup)?);
    if let Some(port) = running_port(&data).filter(|port| answers(setup, *port)) {
        return Ok(Running {
            address: Address::carried(port),
            started_here: false,
            restored: false,
        });
    }
    let new = !data.join("PG_VERSION").is_file();
    if new {
        create(setup, &data, secret)?;
    }
    let port = start(setup, home, &data)?;
    let restored = prepare(setup, port, secret, new)?;
    Ok(Running {
        address: Address::carried(port),
        started_here: true,
        restored,
    })
}

/// Writes the library's dump, through a temporary file, so a crash never
/// leaves half a dump.
pub fn dump(setup: &Setup, address: &Address, secret: &Secret) -> Result<(), BackendError> {
    let Some(dump) = setup.dump.as_ref() else {
        return Ok(());
    };
    let parent = dump
        .parent()
        .ok_or_else(|| failed("the dump", "it has no folder"))?;
    std::fs::create_dir_all(parent).map_err(|error| failed("the dump", error))?;
    let staged = dump.with_extension("sql.tmp");
    let staged_text = staged.to_string_lossy().into_owned();
    run(
        setup,
        "pg_dump",
        &[
            "-h",
            "127.0.0.1",
            "-p",
            &address.port.to_string(),
            "-U",
            USER,
            "--no-owner",
            "--no-privileges",
            "-f",
            &staged_text,
            DATABASE,
        ],
        Some(secret),
    )?;
    std::fs::rename(&staged, dump).map_err(|error| failed("the dump", error))
}

/// Stops the server (after the dump), quickly and cleanly.
pub fn stop(setup: &Setup, home: &Path) -> Result<(), BackendError> {
    let data = data_folder(home, major(setup)?);
    let data_text = data.to_string_lossy().into_owned();
    run(
        setup,
        "pg_ctl",
        &["stop", "-w", "-m", "fast", "-D", &data_text],
        None,
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every preferred port taken: the system names a free one instead.
    #[test]
    fn a_taken_range_still_finds_a_port() {
        let held: Vec<std::net::TcpListener> = (0..3)
            .map(|_| std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port"))
            .collect();
        let ports: Vec<u16> = held
            .iter()
            .map(|listener| listener.local_addr().expect("an address").port())
            .collect();
        // A range made only of the held ports, when they happen to be
        // consecutive; otherwise just the first, which is held either way.
        let first = ports[0];
        let range = if ports.windows(2).all(|pair| pair[1] == pair[0] + 1) {
            first..first + 3
        } else {
            first..first + 1
        };
        let port = free_port_in(range.clone()).expect("a free port");
        assert!(
            !range.contains(&port),
            "{port} is in the held range {range:?}"
        );
        assert!(std::net::TcpListener::bind(("127.0.0.1", port)).is_ok());
    }

    #[test]
    fn the_data_folder_is_named_by_major_and_platform() {
        let folder = data_folder(Path::new("home"), 19);
        let name = folder
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        assert!(name.starts_with("pg19-"), "{name}");
        assert!(name.contains(std::env::consts::OS));
        assert_eq!(
            folder
                .parent()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .as_deref(),
            Some("data")
        );
    }

    #[test]
    fn a_verbatim_drive_path_becomes_plain() {
        assert_eq!(
            plain(Path::new(r"\\?\D:\depot\bin\pg_ctl.exe")),
            PathBuf::from(r"D:\depot\bin\pg_ctl.exe")
        );
        assert_eq!(
            plain(Path::new(r"\\?\UNC\server\share\x")),
            PathBuf::from(r"\\?\UNC\server\share\x")
        );
        assert_eq!(plain(Path::new(r"D:\plain")), PathBuf::from(r"D:\plain"));
    }

    #[test]
    fn a_running_servers_port_is_read_from_its_pid_file() {
        let dir = std::env::temp_dir().join(format!("dpl-carried-pid-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("postmaster.pid"),
            "4242\nD:/data\n1765000000\n57401\n\n127.0.0.1\n",
        )
        .expect("pid");
        assert_eq!(running_port(&dir), Some(57401));
        std::fs::write(dir.join("postmaster.pid"), "4242\n").expect("pid");
        assert_eq!(running_port(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
