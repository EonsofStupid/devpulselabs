//! `cargo xtask backend up|status` (plan `backend-postgres` §3.3) and the
//! gate's `backend` phase (§3.8).
//!
//! The backend's address and secret live in this computer's state folder
//! (`dpl_roots::machine`), never in the library or git. Nothing here prints
//! the secret: it reaches Docker through a short-lived env file and the test
//! run through its environment.

mod carry;

use dpl_backend::address::{Address, Secret, FOLDER};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

/// DevPULSE's own Postgres container (BE0, the operator's choice
/// 2026-12-06). A drill names its own in `DPL_BACKEND_CONTAINER`, so the
/// operator's container is never touched; its volume is `<name>-data`.
const CONTAINER: &str = "devpulselabs-pg";

fn container() -> String {
    std::env::var("DPL_BACKEND_CONTAINER")
        .ok()
        .filter(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
        .unwrap_or_else(|| CONTAINER.to_owned())
}
/// pgvector's Postgres 18, pinned by its index digest (linux/amd64 and
/// linux/arm64): inventory row 67.
const IMAGE: &str =
    "pgvector/pgvector:pg18@sha256:38681dc6eaf55308e2a4c6de392d131652dcfac70e1263e35cd9b5ea3fe39782";
const DATABASE: &str = "devpulselabs";
const USER: &str = "devpulselabs";
/// The first loopback port tried for a new container.
const FIRST_PORT: u16 = 57341;
/// How long a starting server may take to answer.
const START_WAIT: Duration = Duration::from_secs(60);

/// Where the address lives: `DPL_BACKEND_HOME` when set, else the state
/// folder's `backend/`.
fn dir() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("DPL_BACKEND_HOME").map(PathBuf::from) {
        return if path.is_absolute() {
            Ok(path)
        } else {
            Err("backend: DPL_BACKEND_HOME must be an absolute folder".to_owned())
        };
    }
    dpl_roots::machine::state_home()
        .map(|home| home.join(FOLDER))
        .map_err(|error| format!("backend: {error}"))
}

pub(crate) fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("up") => up(),
        Some("status") => status(),
        Some("scratch") => scratch(arguments.get(1)),
        Some("drop") => drop_scratch(arguments.get(1)),
        Some("carry-ai") => carry_ai(arguments.get(1)),
        _ => Err(
            "usage: cargo xtask backend up|status|scratch <dir>|drop <dir>|carry-ai <ai-folder>"
                .to_owned(),
        ),
    }
}

fn docker(arguments: &[&str]) -> Result<String, String> {
    // spawn-audit: exempt(developer CLI, not launched from production UI)
    let output = Command::new("docker")
        .args(arguments)
        .output()
        .map_err(|error| {
            format!(
                "backend: Docker did not start ({error}). Start Docker Desktop, or write \
             backend.json for a Postgres you run yourself."
            )
        })?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(format!(
            "backend: `docker {}` failed: {}",
            arguments.first().copied().unwrap_or_default(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// The published loopback port of the container, from `docker port`.
fn published_port(container: &str) -> Result<u16, String> {
    let mapped = docker(&["port", container, "5432/tcp"])?;
    mapped
        .lines()
        .find_map(|line| line.strip_prefix("127.0.0.1:"))
        .and_then(|port| port.trim().parse().ok())
        .ok_or_else(|| {
            format!(
                "backend: {container} publishes no loopback port (`docker port` said `{mapped}`)"
            )
        })
}

fn free_port() -> Result<u16, String> {
    (FIRST_PORT..FIRST_PORT + 100)
        .find(|port| std::net::TcpListener::bind(("127.0.0.1", *port)).is_ok())
        .ok_or_else(|| format!("backend: no free loopback port from {FIRST_PORT}"))
}

/// Starts DevPULSE's container, making it first if it does not exist, and
/// writes `backend.json` beside the secret.
fn up() -> Result<(), String> {
    let dir = dir()?;
    let container = container();
    // DevPULSE's own container always has a password.
    let secret = match Address::load(&dir) {
        Ok((_, secret)) if !secret.is_empty() => secret,
        _ => match std::fs::read_to_string(dir.join(dpl_backend::address::SECRET_FILE)) {
            Ok(text) if !text.trim().is_empty() => Secret::new(text.trim()),
            _ => Secret::generate(),
        },
    };
    let exists = !docker(&[
        "ps",
        "--all",
        "--filter",
        &format!("name=^{container}$"),
        "--format",
        "{{.Names}}",
    ])?
    .is_empty();
    let port = if exists {
        docker(&["start", &container])?;
        println!("backend: started the existing container {container}");
        published_port(&container)?
    } else {
        let port = free_port()?;
        // The secret goes to Docker in a file only this user reads, never on
        // the command line; the file is removed once the container exists.
        let staging = Address::installed("127.0.0.1", port, DATABASE, USER);
        staging
            .save(&dir, &secret)
            .map_err(|error| format!("backend: {error}"))?;
        let env_file = dir.join("container.env");
        std::fs::write(
            &env_file,
            format!(
                "POSTGRES_USER={USER}\nPOSTGRES_DB={DATABASE}\nPOSTGRES_PASSWORD={}\n\
                 POSTGRES_INITDB_ARGS=--auth-host=scram-sha-256\n",
                secret_text(&dir)?
            ),
        )
        .map_err(|error| format!("backend: {}: {error}", env_file.display()))?;
        let env_arg = env_file.to_string_lossy().into_owned();
        let made = docker(&[
            "run",
            "--detach",
            "--name",
            &container,
            "--restart",
            "unless-stopped",
            "--publish",
            &format!("127.0.0.1:{port}:5432"),
            "--volume",
            &format!("{container}-data:/var/lib/postgresql"),
            "--env-file",
            &env_arg,
            IMAGE,
        ]);
        let _ = std::fs::remove_file(&env_file);
        made?;
        println!("backend: made the container {container} on 127.0.0.1:{port}");
        port
    };
    let address = Address::installed("127.0.0.1", port, DATABASE, USER);
    address
        .save(&dir, &secret)
        .map_err(|error| format!("backend: {error}"))?;
    println!(
        "backend: wrote {}",
        dir.join(dpl_backend::address::FILE).display()
    );
    let deadline = Instant::now() + START_WAIT;
    loop {
        match dpl_backend::probe(&address, &secret) {
            Ok(probe) => {
                println!("backend: {address} answers (Postgres {})", probe.server);
                return Ok(());
            }
            Err(error) if Instant::now() > deadline => {
                return Err(format!("backend: {error}"));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}

/// The secret as saved, for the container's env file.
fn secret_text(dir: &std::path::Path) -> Result<String, String> {
    std::fs::read_to_string(dir.join(dpl_backend::address::SECRET_FILE))
        .map(|text| text.trim().to_owned())
        .map_err(|error| format!("backend: the secret: {error}"))
}

/// A drill's own database: made on this computer's backend and kept until
/// `drop`, its address written to `<dir>` for the drill's
/// `DPL_BACKEND_HOME`. The operator's records are never touched.
fn scratch(dir: Option<&String>) -> Result<(), String> {
    let dir = PathBuf::from(dir.ok_or("usage: cargo xtask backend scratch <dir>")?);
    let (admin, secret) =
        Address::load(&self::dir()?).map_err(|error| format!("backend: {error}"))?;
    let kept = dpl_backend::scratch::Scratch::create(&admin, &secret, "drill")
        .map_err(|error| format!("backend: {error}"))?
        .keep();
    kept.save(&dir, &secret)
        .map_err(|error| format!("backend: {error}"))?;
    println!(
        "backend: scratch database {} for drills; its address is in {}",
        kept.database,
        dir.display()
    );
    Ok(())
}

/// Drops the database `scratch` made for `<dir>`, and its address.
fn drop_scratch(dir: Option<&String>) -> Result<(), String> {
    let dir = PathBuf::from(dir.ok_or("usage: cargo xtask backend drop <dir>")?);
    let (drill, _) = Address::load(&dir).map_err(|error| format!("backend: {error}"))?;
    let (admin, secret) =
        Address::load(&self::dir()?).map_err(|error| format!("backend: {error}"))?;
    dpl_backend::scratch::drop_kept(&admin, &secret, &drill.database)
        .map_err(|error| format!("backend: {error}"))?;
    for name in [
        dpl_backend::address::FILE,
        dpl_backend::address::SECRET_FILE,
    ] {
        let _ = std::fs::remove_file(dir.join(name));
    }
    println!("backend: dropped {}", drill.database);
    Ok(())
}

/// The one-time move of the AI stores from `<ai-folder>`'s Turso files
/// (`<library>/accounts/<account>/.userdata/.ai`): see `carry.rs`.
fn carry_ai(folder: Option<&String>) -> Result<(), String> {
    let folder = PathBuf::from(folder.ok_or("usage: cargo xtask backend carry-ai <ai-folder>")?);
    let (address, secret) = Address::load(&dir()?).map_err(|error| format!("backend: {error}"))?;
    let mut backend = dpl_backend::Backend::open(&address, &secret)
        .map_err(|error| format!("backend: {error}"))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis());
    let scratch = std::path::absolute(crate::target_dir().join("carry-ai").join(stamp.to_string()))
        .map_err(|error| format!("backend: {error}"))?;
    let carried = carry::carry(&mut backend, &folder, &scratch)
        .map_err(|error| format!("backend: carry-ai: {error}"))?;
    let _ = std::fs::remove_dir_all(&scratch);
    println!("backend: carried from {} into {address}", folder.display());
    for (what, (found, moved)) in [
        ("provider profiles", carried.profiles),
        ("activation records", carried.evidence),
        ("permission modes", carried.modes),
    ] {
        println!("  {what}: {found} found, {moved} moved and checked");
    }
    println!("  the Turso files were read from a copy and left as they were");
    Ok(())
}

/// The address, whether it answers, and the schema number.
fn status() -> Result<(), String> {
    let (address, secret) = Address::load(&dir()?).map_err(|error| format!("backend: {error}"))?;
    let probe =
        dpl_backend::probe(&address, &secret).map_err(|error| format!("backend: {error}"))?;
    let schema = probe
        .schema
        .map_or_else(|| "never migrated".to_owned(), |n| format!("schema {n}"));
    println!(
        "backend: {address}: Postgres {}, {schema} (this build brings it to {})",
        probe.server,
        dpl_backend::migrate::latest()
    );
    Ok(())
}

/// The gate's `backend` phase: the server the backend tests make their
/// scratch databases on. A CI lane names its own in `DPL_TEST_BACKEND`;
/// otherwise it is this computer's backend. No reachable Postgres fails the
/// gate; the tests never skip.
pub(crate) fn for_tests() -> Result<String, String> {
    println!("── backend ───────────────────────────────────");
    let url = match std::env::var("DPL_TEST_BACKEND") {
        Ok(url) if !url.trim().is_empty() => url,
        _ => {
            let (address, secret) = Address::load(&dir()?)
                .map_err(|error| format!("backend: no Postgres for the backend tests. {error}"))?;
            address.url(&secret)
        }
    };
    let (address, secret) = Address::from_url(&url).map_err(|error| format!("backend: {error}"))?;
    let probe = dpl_backend::probe(&address, &secret).map_err(|error| {
        format!(
            "backend: no Postgres for the backend tests: {error}. Start it with \
             `cargo xtask backend up`, or set DPL_TEST_BACKEND."
        )
    })?;
    println!("  {address}: Postgres {}", probe.server);
    Ok(url)
}
