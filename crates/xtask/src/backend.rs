//! `cargo xtask backend …` (plan `backend-postgres` §3.3, §3.9) and the
//! gate's `backend` phase (§3.8).
//!
//! - The backend's address and secret live in this computer's state folder
//!   (`dpl_roots::machine`), never in the library or git. Nothing here
//!   prints the secret.
//! - DevPULSE's own Postgres (carried mode) is the depot's `postgres` entry
//!   in `dptools-deps/sources.local.toml`: the same pinned build the app
//!   runs.

mod carry;

use dpl_backend::address::{Address, Mode, Secret, FOLDER};
use dpl_backend::carried::{self, Setup};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the address lives: `DPL_BACKEND_HOME` when set, else the state
/// folder's `backend/`.
fn dir() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("DPL_BACKEND_HOME").map(PathBuf::from) {
        return std::path::absolute(path).map_err(|error| format!("backend: {error}"));
    }
    dpl_roots::machine::state_home()
        .map(|home| home.join(FOLDER))
        .map_err(|error| format!("backend: {error}"))
}

/// The depot's Postgres `bin` folder: `DPL_TEST_POSTGRES_BIN` when a lane
/// names one, else the `postgres` entry of this computer's depot sources.
pub(crate) fn postgres_bin() -> Result<PathBuf, String> {
    if let Some(bin) = std::env::var_os("DPL_TEST_POSTGRES_BIN").filter(|bin| !bin.is_empty()) {
        return Ok(PathBuf::from(bin));
    }
    let sources = crate::read_tool_sources(Path::new("dptools-deps/sources.local.toml"))?;
    sources
        .iter()
        .find(|source| source.id == "postgres")
        .map(|source| source.source.join("bin"))
        .ok_or_else(|| {
            "backend: dptools-deps/sources.local.toml has no `postgres` for this computer"
                .to_owned()
        })
}

fn setup() -> Result<Setup, String> {
    Ok(Setup {
        bin: postgres_bin()?,
        dump: None,
    })
}

pub(crate) fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("up") => up(),
        Some("down") => down(),
        Some("status") => status(),
        Some("scratch") => scratch(arguments.get(1)),
        Some("drop") => drop_scratch(arguments.get(1)),
        Some("carry-ai") => carry_ai(arguments.get(1)),
        Some("move-to-carried") => move_to_carried(),
        _ => Err(
            "usage: cargo xtask backend up|down|status|scratch <dir>|drop <dir>|\
                  carry-ai <ai-folder>|move-to-carried"
                .to_owned(),
        ),
    }
}

/// This computer's backend, set up as carried mode when nothing is, and
/// running: its folder, live address and secret, and whether this call
/// started it.
fn running() -> Result<(PathBuf, Address, Secret, bool), String> {
    let dir = dir()?;
    let (address, secret) = match Address::load(&dir) {
        Ok(pair) => pair,
        Err(dpl_backend::BackendError::NotSetUp { .. }) => {
            let secret = Secret::generate();
            let address = Address::carried(0);
            address
                .save(&dir, &secret)
                .map_err(|error| format!("backend: {error}"))?;
            (address, secret)
        }
        Err(error) => return Err(format!("backend: {error}")),
    };
    match address.mode {
        Mode::Installed => Ok((dir, address, secret, false)),
        Mode::Carried => {
            let running = carried::ensure(&setup()?, &dir, &secret)
                .map_err(|error| format!("backend: {error}"))?;
            Ok((dir, running.address, secret, running.started_here))
        }
    }
}

/// Brings up DevPULSE's own Postgres (as the app would) and leaves it
/// running; the app reuses it. An installed backend is only checked.
fn up() -> Result<(), String> {
    let (dir, address, secret, started) = running()?;
    let probe =
        dpl_backend::probe(&address, &secret).map_err(|error| format!("backend: {error}"))?;
    let how = match (address.mode, started) {
        (Mode::Installed, _) => "installed; DevPULSE never starts or stops it",
        (Mode::Carried, true) => "DevPULSE's own, started now",
        (Mode::Carried, false) => "DevPULSE's own, already running",
    };
    println!(
        "backend: {address} answers (Postgres {}), {how}",
        probe.server
    );
    println!("  its folder is {}", dir.display());
    Ok(())
}

/// Stops DevPULSE's own Postgres. The library's dump is the app's to write
/// on its clean exit; this stop writes none.
fn down() -> Result<(), String> {
    let dir = dir()?;
    let (address, _) = Address::load(&dir).map_err(|error| format!("backend: {error}"))?;
    if address.mode != Mode::Carried {
        return Err("backend: the backend is installed; DevPULSE never stops it".to_owned());
    }
    carried::stop(&setup()?, &dir).map_err(|error| format!("backend: {error}"))?;
    println!("backend: DevPULSE's own Postgres stopped");
    Ok(())
}

/// The address, whether it answers, and the schema number.
fn status() -> Result<(), String> {
    let dir = dir()?;
    let (address, secret) = Address::load(&dir).map_err(|error| format!("backend: {error}"))?;
    let address = match address.mode {
        Mode::Installed => address,
        Mode::Carried => {
            let setup = setup()?;
            let data = carried::data_folder(
                &dir,
                carried::major(&setup).map_err(|error| format!("backend: {error}"))?,
            );
            match std::fs::read_to_string(data.join("postmaster.pid"))
                .ok()
                .and_then(|pid| pid.lines().nth(3)?.trim().parse().ok())
            {
                Some(port) => Address::carried(port),
                None => {
                    println!("backend: DevPULSE's own Postgres is not running; the app starts it");
                    return Ok(());
                }
            }
        }
    };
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

/// A drill's own database: made on this computer's backend and kept until
/// `drop`, its address written to `<dir>` for the drill's
/// `DPL_BACKEND_HOME`. The operator's records are never touched.
fn scratch(target: Option<&String>) -> Result<(), String> {
    let target = PathBuf::from(target.ok_or("usage: cargo xtask backend scratch <dir>")?);
    let (_, admin, secret, _) = running()?;
    let kept = dpl_backend::scratch::Scratch::create(&admin, &secret, "drill")
        .map_err(|error| format!("backend: {error}"))?
        .keep();
    let kept = Address::installed(&kept.host, kept.port, &kept.database, &kept.user);
    kept.save(&target, &secret)
        .map_err(|error| format!("backend: {error}"))?;
    println!(
        "backend: scratch database {} for drills; its address is in {}",
        kept.database,
        target.display()
    );
    Ok(())
}

/// Drops the database `scratch` made for `<dir>`, and its address.
fn drop_scratch(target: Option<&String>) -> Result<(), String> {
    let target = PathBuf::from(target.ok_or("usage: cargo xtask backend drop <dir>")?);
    let (drill, _) = Address::load(&target).map_err(|error| format!("backend: {error}"))?;
    let (_, admin, secret, _) = running()?;
    dpl_backend::scratch::drop_kept(&admin, &secret, &drill.database)
        .map_err(|error| format!("backend: {error}"))?;
    for name in [
        dpl_backend::address::FILE,
        dpl_backend::address::SECRET_FILE,
    ] {
        let _ = std::fs::remove_file(target.join(name));
    }
    println!("backend: dropped {}", drill.database);
    Ok(())
}

/// The one-time move of the AI stores from `<ai-folder>`'s Turso files
/// (`<library>/accounts/<account>/.userdata/.ai`): see `carry.rs`.
fn carry_ai(folder: Option<&String>) -> Result<(), String> {
    let folder = PathBuf::from(folder.ok_or("usage: cargo xtask backend carry-ai <ai-folder>")?);
    let (_, address, secret, _) = running()?;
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

fn counts(address: &Address, secret: &Secret) -> Result<Vec<(String, i64)>, String> {
    dpl_backend::table_counts(address, secret).map_err(|error| format!("backend: {error}"))
}

/// The one-time move off an installed backend (the Docker container) into
/// DevPULSE's own Postgres (§3.9): DevPULSE's schemas are dumped (nothing
/// else of that server: not `public`, not its extensions), restored into an
/// empty database in one transaction, every table's rows counted on both
/// sides, and then `backend.json` names carried mode. The installed server is
/// only read. A server this move started is stopped however it ends.
fn move_to_carried() -> Result<(), String> {
    let dir = dir()?;
    let (installed, secret) = Address::load(&dir).map_err(|error| format!("backend: {error}"))?;
    if installed.mode != Mode::Installed {
        return Err("backend: the backend is already DevPULSE's own".to_owned());
    }
    let before = counts(&installed, &secret)?;
    let setup = setup()?;
    let running =
        carried::ensure(&setup, &dir, &secret).map_err(|error| format!("backend: {error}"))?;
    let moved = copy_schemas(&dir, &setup, &installed, &running.address, &secret, &before);
    if running.started_here {
        if let Err(error) = carried::stop(&setup, &dir) {
            eprintln!("backend: DevPULSE's own Postgres was not stopped: {error}");
        }
    }
    moved?;
    Address::carried(0)
        .save(&dir, &secret)
        .map_err(|error| format!("backend: {error}"))?;
    println!("backend: moved {installed} into DevPULSE's own Postgres");
    for (table, count) in &before {
        println!("  {table}: {count} rows, the same on both sides");
    }
    println!("  backend.json now names carried mode; the installed server was only read");
    Ok(())
}

/// Dumps DevPULSE's schemas from `from`, restores them into `to`, and checks
/// every table's rows against `before`.
fn copy_schemas(
    dir: &Path,
    setup: &Setup,
    from: &Address,
    to: &Address,
    secret: &Secret,
    before: &[(String, i64)],
) -> Result<(), String> {
    let existing = counts(to, secret)?;
    if !existing.is_empty() {
        return Err(format!(
            "backend: DevPULSE's own database already holds {} tables; nothing was moved",
            existing.len()
        ));
    }
    let mut schemas: Vec<&str> = before
        .iter()
        .filter_map(|(table, _)| table.split('.').next())
        .collect();
    schemas.dedup();
    if schemas.is_empty() {
        return Err("backend: the installed backend holds no DevPULSE schema".to_owned());
    }
    let dump = std::path::absolute(crate::target_dir().join("move-to-carried.sql"))
        .map_err(|error| format!("backend: {error}"))?;
    let tool = |name: &str| {
        setup
            .bin
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    };
    // spawn-audit: exempt(developer CLI, not launched from production UI)
    let mut pg_dump = Command::new(tool("pg_dump"));
    pg_dump
        .env("PGPASSWORD", secret_text(dir)?)
        .args([
            "-h",
            &from.host,
            "-p",
            &from.port.to_string(),
            "-U",
            &from.user,
        ])
        .args(["--no-owner", "--no-privileges"]);
    for schema in &schemas {
        pg_dump.args(["-n", schema]);
    }
    let dumped = pg_dump
        .arg("-f")
        .arg(&dump)
        .arg(&from.database)
        .output()
        .map_err(|error| format!("backend: pg_dump: {error}"))?;
    if !dumped.status.success() {
        return Err(format!(
            "backend: pg_dump: {}",
            String::from_utf8_lossy(&dumped.stderr).trim()
        ));
    }
    // spawn-audit: exempt(developer CLI, not launched from production UI)
    let restored = Command::new(tool("psql"))
        .env("PGPASSWORD", secret_text(dir)?)
        .args([
            "-h",
            "127.0.0.1",
            "-p",
            &to.port.to_string(),
            "-U",
            carried::USER,
        ])
        .args([
            "-d",
            carried::DATABASE,
            "-v",
            "ON_ERROR_STOP=1",
            "--single-transaction",
            "-q",
            "-f",
        ])
        .arg(&dump)
        .output()
        .map_err(|error| format!("backend: psql: {error}"))?;
    let _ = std::fs::remove_file(&dump);
    if !restored.status.success() {
        return Err(format!(
            "backend: psql: {}",
            String::from_utf8_lossy(&restored.stderr).trim()
        ));
    }
    let after = counts(to, secret)?;
    if after != before {
        return Err(format!(
            "backend: the counts differ after the move: {before:?} against {after:?}"
        ));
    }
    Ok(())
}

/// The secret as saved, for a tool's environment.
fn secret_text(dir: &Path) -> Result<String, String> {
    std::fs::read_to_string(dir.join(dpl_backend::address::SECRET_FILE))
        .map(|text| text.trim().to_owned())
        .map_err(|error| format!("backend: the secret: {error}"))
}

/// What the test run gets: the server's address (it holds the password: it
/// goes to the child's environment only), the depot's Postgres for the
/// carried tests, and the server to stop afterwards when the gate started
/// it.
pub(crate) struct ForTests {
    pub(crate) url: String,
    pub(crate) postgres_bin: Option<PathBuf>,
    stop: Option<(Setup, PathBuf)>,
}

impl ForTests {
    /// Stops the server the gate started for the tests.
    pub(crate) fn done(self) {
        if let Some((setup, dir)) = self.stop {
            if let Err(error) = carried::stop(&setup, &dir) {
                eprintln!("backend: the test server was not stopped: {error}");
            }
        }
    }
}

/// The gate's `backend` phase: the server the backend tests make their
/// scratch databases on. A CI lane names its own in `DPL_TEST_BACKEND`;
/// otherwise it is this computer's backend, DevPULSE's own Postgres started
/// for the run when it is not running. No reachable Postgres fails the
/// gate; the tests never skip. On Windows the carried tests also need the
/// depot's Postgres.
pub(crate) fn for_tests() -> Result<ForTests, String> {
    println!("── backend ───────────────────────────────────");
    let postgres_bin = postgres_bin().ok();
    if cfg!(windows) && postgres_bin.is_none() {
        return Err(
            "backend: the carried tests need the depot's Postgres: add `postgres` to \
                    dptools-deps/sources.local.toml, or set DPL_TEST_POSTGRES_BIN"
                .to_owned(),
        );
    }
    let (url, stop) = match std::env::var("DPL_TEST_BACKEND") {
        Ok(url) if !url.trim().is_empty() => (url, None),
        _ => {
            let (dir, address, secret, started) =
                running().map_err(|error| format!("{error}. Or set DPL_TEST_BACKEND."))?;
            let stop = started
                .then(|| setup().map(|setup| (setup, dir)))
                .transpose()?;
            (address.url(&secret), stop)
        }
    };
    let (address, secret) = Address::from_url(&url).map_err(|error| format!("backend: {error}"))?;
    let probe = dpl_backend::probe(&address, &secret).map_err(|error| {
        format!("backend: no Postgres for the backend tests: {error}. Or set DPL_TEST_BACKEND.")
    })?;
    println!("  {address}: Postgres {}", probe.server);
    Ok(ForTests {
        url,
        postgres_bin,
        stop,
    })
}
