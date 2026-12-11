//! Portable library root ownership; the dependency ceiling is serde,
//! serde_json, toml and dpl-volume (drive and folder identity, ST5c).
//!
//! Discovery is read-only. Only explicit setup creates identity/configuration.
//! ST1 supplies snapshots and marker checks; ST2a watches for a library that
//! isn't connected and remembers where it reappears; ST2b owns live IO. M8
//! adds this computer's list of libraries (`registry`), read after
//! `roots.toml`.

mod ai_carry;
mod copy;
mod discovery;
mod disk;
mod guard;
mod handle;
mod locations;
pub mod machine;
mod migrate;
mod model;
mod registry;
mod setup;
mod switch;
pub mod turn;

pub use copy::MoveProgress;
pub use discovery::candidates_on_roots;
pub use disk::read_marker;
pub use guard::{generation, io_failed, is_unplugged, label, library, writable};
pub use handle::Roots;
pub use locations::{reference as location_reference, Location, Placed, PREFIX as LOCATIONS};
pub use migrate::{has_legacy, plan_move, MoveItem, MovePlan, LEGACY_RINGS};
pub use model::{
    AccountId, Config, DrillRoots, Layout, LibraryId, Marker, Mode, Publish, State, CONFIG_FILE,
    MARKER_FILE, SCHEMA_VERSION,
};
pub use setup::{setup_at, stage_roots};
pub use switch::{SwitchPlan, Switched, MOVE_FILE, RETIRED_MARKER};

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

static ROOTS: OnceLock<RwLock<Option<Roots>>> = OnceLock::new();

fn global() -> &'static RwLock<Option<Roots>> {
    ROOTS.get_or_init(|| RwLock::new(None))
}

fn exe_dir() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "The executable has no parent directory".into())
}

/// Where this program keeps `roots.toml` and an imported `library\`: the
/// executable's folder, or a build's project (`project_of_build`).
fn program_dir() -> Result<PathBuf, String> {
    let exe = exe_dir()?;
    Ok(project_of_build(&exe).unwrap_or(exe))
}

/// A build attunes to its project (R291): an executable in
/// `<project>/target/<profile>/` beside `<project>/Cargo.toml` keeps its
/// library in `<project>`, out of `cargo clean`'s reach. Exactly two fixed
/// levels are checked; nothing walks.
pub fn project_of_build(exe_dir: &Path) -> Option<PathBuf> {
    let target = exe_dir.parent()?;
    if target.file_name()? != "target" {
        return None;
    }
    let project = target.parent()?;
    project
        .join("Cargo.toml")
        .is_file()
        .then(|| project.to_path_buf())
}

/// The folder `program_dir` settled on, for the startup screen to name.
pub fn program_folder() -> Result<PathBuf, String> {
    program_dir()
}

/// True when this executable is a build whose program folder is its project.
pub fn is_build() -> bool {
    exe_dir().is_ok_and(|exe| project_of_build(&exe).is_some())
}

/// The program folder's own old-layout rings, when it has any: the source
/// the first screen offers to bring in. Only that one folder is looked at.
pub fn legacy_source() -> Option<PathBuf> {
    program_dir().ok().filter(|folder| has_legacy(folder))
}

/// Parse only explicit root seams; absence never means the launch directory.
pub fn parse_overrides(
    args: &[OsString],
    content: Option<OsString>,
    assets: Option<OsString>,
    userdata: Option<OsString>,
    cwd: &Path,
) -> Result<Option<DrillRoots>, String> {
    let mut selected = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let candidate = if arg == OsStr::new("--content-root") {
            let next = args.next().ok_or("--content-root needs a folder")?;
            if next.to_string_lossy().starts_with("--") {
                return Err("--content-root needs a folder, not another flag".into());
            }
            Some(next.clone())
        } else {
            arg.to_str()
                .and_then(|s| s.strip_prefix("--content-root="))
                .map(OsString::from)
        };
        if let Some(candidate) = candidate {
            if candidate.is_empty() {
                return Err("--content-root needs a non-empty folder".into());
            }
            if selected.is_some() {
                return Err("Specify --content-root only once".into());
            }
            selected = Some(candidate);
        }
    }
    let Some(content) = selected.or(content) else {
        if assets.is_some() || userdata.is_some() {
            return Err("ASSETS_ROOT and USERDATA_ROOT require an explicit content root".into());
        }
        return Ok(None);
    };
    Ok(Some(DrillRoots {
        content: disk::absolute(Path::new(&content), cwd)?,
        assets: assets
            .map(|p| disk::absolute(Path::new(&p), cwd))
            .transpose()?,
        userdata: userdata
            .map(|p| disk::absolute(Path::new(&p), cwd))
            .transpose()?,
    }))
}

fn process_roots() -> Roots {
    let program = match program_dir() {
        Ok(path) => path,
        Err(error) => return Roots::failed(PathBuf::new(), error),
    };
    // CWD is used only to interpret an explicitly supplied relative path,
    // never as a candidate library. A failed current_dir need not prevent
    // ordinary executable-adjacent configuration from loading.
    let cwd = std::env::current_dir().unwrap_or_default();
    let overrides = parse_overrides(
        &std::env::args_os().skip(1).collect::<Vec<_>>(),
        std::env::var_os("CONTENT_ROOT"),
        std::env::var_os("ASSETS_ROOT"),
        std::env::var_os("USERDATA_ROOT"),
        &cwd,
    );
    match overrides {
        Ok(overrides) => {
            let mut roots = Roots::open(&program, overrides, machine_list().as_deref());
            if matches!(roots.state(), State::Disconnected { .. }) {
                let _ = roots.refresh();
            }
            roots
        }
        Err(error) => Roots::failed(program, error),
    }
}

/// This computer's list of libraries, in its state folder (M8). `None`
/// when the computer has no state folder; the program then asks as before.
fn machine_list() -> Option<PathBuf> {
    machine::state_home()
        .ok()
        .map(|home| home.join(registry::FILE))
}

/// The library a DevPULSE whose program folder is `program` opens: its
/// `roots.toml`, else this computer's last library. Read only, never
/// installed; for developer tools that look for what the running app wrote
/// (the drive's seam token, the dev run's note).
pub fn library_for(program: &Path) -> Result<Layout, String> {
    Roots::open(program, None, machine_list().as_deref()).layout()
}

/// Install a fresh handle before any stores open. Repeating this is intended
/// for the startup Retry action, not for switching open stores mid-session.
pub fn initialize() -> Result<Layout, String> {
    let mut roots = process_roots();
    let result = roots.layout();
    let mut installed = global()
        .write()
        .map_err(|_| "Library root state could not be locked")?;
    remember(&mut roots);
    record(&mut roots);
    guard::opened(&roots);
    *installed = Some(roots);
    result
}

/// A linked library found at a new path keeps it in `roots.toml`. Failing
/// to write that never stops the library opening; it is said instead.
fn remember(roots: &mut Roots) {
    if let Err(error) = roots.remember() {
        say(
            roots,
            format!(
                "Your library was found in a new place, but roots.toml couldn't be updated ({error}). It will be looked for again next time."
            ),
        );
    }
}

/// The open library goes on this computer's list and becomes the last
/// (M8). Failing to write it never stops the library opening.
fn record(roots: &mut Roots) {
    if let Err(error) = roots.record() {
        say(
            roots,
            format!(
                "Your library opened, but this computer's list of libraries couldn't be updated ({error}). Another copy of DevPULSE may ask where it is."
            ),
        );
    }
}

/// Add to what opening noticed, keeping what was already said.
fn say(roots: &mut Roots, words: String) {
    roots.notice = Some(match roots.notice.take() {
        Some(earlier) => format!("{earlier} {words}"),
        None => words,
    });
}

/// What the last `initialize` noticed without failing, for the app to log.
pub fn notice() -> Option<String> {
    global().read().ok()?.as_ref()?.notice.clone()
}

/// One look for a library that isn't connected, for the Disconnected
/// screen's watch and for a library unplugged mid-session. The probe runs outside the lock, so a slow or empty drive
/// never blocks a frame. Its result is installed only when it connects and
/// no `roots.toml` was written meanwhile: the screen's own choice always
/// wins. A seam never probes.
pub fn reconnect() -> Option<Layout> {
    reconnect_with(process_roots)
}

fn reconnect_with(probe: impl FnOnce() -> Roots) -> Option<Layout> {
    let writes = disk::CONFIG_WRITES.load(Ordering::Acquire);
    if let Some(roots) = global().read().ok()?.as_ref() {
        if roots.is_drill() {
            return None;
        }
        if let State::Connected(layout) = roots.state() {
            return Some(layout.clone());
        }
    }
    let mut roots = probe();
    let State::Connected(layout) = roots.state().clone() else {
        return None;
    };
    let mut installed = global().write().ok()?;
    if disk::CONFIG_WRITES.load(Ordering::Acquire) != writes {
        return None;
    }
    remember(&mut roots);
    record(&mut roots);
    guard::opened(&roots);
    *installed = Some(roots);
    Some(layout)
}

/// Looks for the library every two seconds on its own thread, then calls
/// `found` once it is connected. Dropping the watch stops it.
pub struct Watch {
    stop: Arc<AtomicBool>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

pub fn watch(found: impl FnOnce() + Send + 'static) -> Result<Watch, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    std::thread::Builder::new()
        .name("dpl-roots-watch".into())
        .spawn(move || loop {
            // Short naps, so a dropped watch ends within a tenth of a second.
            for _ in 0..20 {
                if stopped.load(Ordering::Acquire) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            if reconnect().is_some() {
                if !stopped.load(Ordering::Acquire) {
                    found();
                }
                return;
            }
        })
        .map_err(|e| format!("The library watch could not start: {e}"))?;
    Ok(Watch { stop })
}

/// The open library's folders for its locations' record and their paths.
fn location_store_paths() -> Result<Layout, String> {
    global()
        .read()
        .map_err(|_| "Library root state could not be locked")?
        .as_ref()
        .and_then(Roots::paths)
        .ok_or_else(|| "Your library isn't open".to_string())
}

/// Every location (ST5), online where its folder was at the last look and
/// offline where it wasn't. No drive is touched once anything has looked
/// (`watch_locations`, `refresh_locations`), so a frame may ask.
pub fn locations() -> Result<Vec<Placed>, String> {
    let layout = location_store_paths()?;
    locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    }
    .placed()
}

/// Counts each time a location went offline, came back or turned up
/// somewhere new: a list that saw another count reads `locations()` again.
pub fn locations_changed() -> u64 {
    locations::changes()
}

/// Join `folder` to the library in place as a location. Nothing inside it
/// is written.
pub fn add_location(folder: &Path, label: &str) -> Result<Location, String> {
    let layout = location_store_paths()?;
    locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    }
    .add(folder, label)
}

/// Point a location at where it is now; `Ok(false)` means the folder
/// doesn't hold the files it is known by, and the person should confirm.
pub fn locate_location(id: &str, folder: &Path, confirmed: bool) -> Result<bool, String> {
    let layout = location_store_paths()?;
    locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    }
    .locate(id, folder, confirmed)
}

/// Forget a location; its folder and files are never touched.
pub fn remove_location(id: &str) -> Result<(), String> {
    let layout = location_store_paths()?;
    locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    }
    .remove(id)
}

/// Look at every location now: an offline one is looked for by its identity
/// (ST5c) and at the same place on the other drive letters or mounts, and
/// what is seen becomes the last look. Returns how many came back somewhere
/// new. Quick enough to run before the first paint.
pub fn refresh_locations() -> Result<usize, String> {
    let layout = location_store_paths()?;
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let back = store.refresh_with(discovery::drive_candidates, |identity| {
        dpl_volume::find(&identity.folder_id())
    })?;
    store.list()?;
    Ok(back)
}

/// How many folders one search for an offline location may look at.
const SEARCH_BUDGET: usize = 20_000;

/// Search near where each offline location was (ST5c). Each location is
/// searched from each start once per run; the watch thread calls this.
fn search_locations() -> Result<usize, String> {
    let layout = location_store_paths()?;
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let back = store.search(SEARCH_BUDGET)?;
    if back > 0 {
        store.list()?;
    }
    Ok(back)
}

/// The pinned packs and Browse's libraries join Locations, once (ST5b); a
/// folder whose drive is away joins too, and is indexed when it is back.
/// Returns how many joined and a note for each folder that couldn't.
pub fn adopt_old_lists() -> Result<(usize, Vec<String>), String> {
    let layout = location_store_paths()?;
    locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    }
    .adopt_old_lists(&layout.content)
}

/// `id`'s files are indexed (ST5b): it stops waiting.
pub fn location_indexed(id: &str) -> Result<(), String> {
    let layout = location_store_paths()?;
    locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    }
    .indexed(id)
}

/// The online location `file` sits in, and the path inside it.
pub fn location_containing(file: &Path) -> Option<(Location, PathBuf)> {
    let layout = location_store_paths().ok()?;
    locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    }
    .containing(file)
}

/// The location whose recorded folder is `folder`, from the record alone:
/// no drive is touched, so a window may ask every frame.
pub fn location_at(folder: &Path) -> Option<Location> {
    let layout = location_store_paths().ok()?;
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    store
        .load()
        .ok()?
        .into_iter()
        .find(|location| store.full(location) == folder)
}

/// The location a `locations/<id>/…` reference names, online or not.
pub fn location_of(reference: &str) -> Option<Location> {
    let layout = location_store_paths().ok()?;
    locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    }
    .of(Path::new(reference))
}

/// Where a linked file's poster is cached (ST5): `common/cache/locations/
/// <id>/<path inside>.jpg`, regenerable and never inside the operator's
/// folder. `None` when `reference` isn't a linked file.
pub fn location_poster(reference: &str) -> Option<PathBuf> {
    let (id, inside) = locations::split(Path::new(reference))?;
    let layout = location_store_paths().ok()?;
    let mut name = inside.into_os_string();
    name.push(".jpg");
    Some(layout.cache.join(LOCATIONS).join(id).join(name))
}

/// Look at every location every two seconds on its own thread, for as long
/// as the watch is kept (ST5a′, asked 2026-10-28): one unplugged, plugged
/// back in, turning up on another drive, or found moved on its drive (ST5c)
/// calls `changed`. Windows, Linux (any architecture) and macOS alike; see
/// `discovery` and `dpl_volume`.
pub fn watch_locations(changed: impl Fn() + Send + 'static) -> Result<Watch, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    std::thread::Builder::new()
        .name("dpl-roots-locations".into())
        .spawn(move || loop {
            for _ in 0..20 {
                if stopped.load(Ordering::Acquire) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let seen = locations::changes();
            // No library open (the first screen, a switch) is not a change.
            if refresh_locations().and_then(|_| search_locations()).is_ok()
                && locations::changes() != seen
                && !stopped.load(Ordering::Acquire)
            {
                changed();
            }
        })
        .map_err(|e| format!("The location watch could not start: {e}"))?;
    Ok(Watch { stop })
}

/// The configured library while it isn't connected, for the Disconnected
/// screen to name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub label: String,
    pub linked: bool,
    /// Where it was last seen.
    pub last_path: PathBuf,
    pub reason: String,
}

pub fn status() -> Option<Status> {
    let roots = global().read().ok()?;
    let roots = roots.as_ref()?;
    let (State::Disconnected { reason }, Some(config)) = (roots.state(), roots.config()) else {
        return None;
    };
    Some(Status {
        label: config.label.clone(),
        linked: config.mode == Mode::Linked,
        last_path: config.library_path(&roots.program).ok()?,
        reason: reason.clone(),
    })
}

/// What a folder the person points at (Locate…) holds. Nothing is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Located {
    /// This program's own library, in a new place.
    Same(PathBuf),
    /// A different library: the screen asks before switching to it.
    Other { library: PathBuf, label: String },
}

/// `program` is `program_folder()` outside tests.
pub fn locate(program: &Path, folder: &Path) -> Result<Located, String> {
    if !folder.is_absolute() {
        return Err("Paste the full path of your library's folder.".into());
    }
    let library = disk::absolute(folder, program)?;
    if !library.join(MARKER_FILE).is_file() {
        return Err(format!(
            "{} isn't a DevPULSE library: it has no {MARKER_FILE}. Choose the folder that holds {MARKER_FILE}.",
            library.display()
        ));
    }
    let marker = read_marker(&library)?;
    let account = AccountId::default();
    handle::validate_layout(&Layout::for_library(&library, &account), &account)?;
    let current = installed(|roots| {
        (roots.program == program)
            .then(|| roots.config().map(|config| config.id.clone()))
            .flatten()
    })
    .or_else(|| disk::read_config(program).ok().map(|config| config.id));
    Ok(if current.as_ref() == Some(&marker.id) {
        Located::Same(library)
    } else {
        Located::Other {
            library,
            label: marker.label,
        }
    })
}

/// Point `program` at the library in `folder` (Locate…). The folder is only
/// read. A program folder that opened its library from this computer's list
/// has the list pointed there (M8); any other has `roots.toml` replaced
/// whole. The caller then opens it with `initialize`.
pub fn link_to(program: &Path, folder: &Path) -> Result<(), String> {
    let list = installed(|roots| {
        (roots.program == program && roots.listed)
            .then(|| roots.list.clone())
            .flatten()
    });
    match list {
        Some(list) => setup::point(&list, program, folder),
        None => setup::stage(program, folder, Publish::Replace),
    }
}

/// Read the installed handle, when there is one.
fn installed<T>(read: impl FnOnce(&Roots) -> Option<T>) -> Option<T> {
    global().read().ok()?.as_ref().and_then(read)
}

pub fn needs_setup() -> bool {
    global()
        .read()
        .ok()
        .and_then(|roots| {
            roots
                .as_ref()
                .map(|r| matches!(r.state(), State::Unconfigured))
        })
        .unwrap_or(false)
}

pub fn try_layout() -> Result<Layout, String> {
    {
        let roots = global()
            .read()
            .map_err(|_| "Library root state could not be locked")?;
        if let Some(roots) = roots.as_ref() {
            return roots.layout();
        }
    }
    initialize()
}

/// The library's folders while it is open, and the last ones while it is
/// unplugged mid-session: readers find nothing there instead of panicking,
/// and writers ask `writable` first (ST2b).
fn connected() -> Layout {
    let open = global()
        .read()
        .ok()
        .and_then(|roots| roots.as_ref().and_then(Roots::paths));
    open.unwrap_or_else(|| {
        try_layout().expect(
            "Library access requires a connected root; gate startup with dpl_roots::initialize",
        )
    })
}

pub fn content_root() -> PathBuf {
    connected().content
}
pub fn assets_root() -> PathBuf {
    connected().assets
}
pub fn userdata_root() -> PathBuf {
    connected().userdata
}
/// What AI made or learned: the account's `.userdata/.ai`.
pub fn ai_root() -> PathBuf {
    connected().ai
}
pub fn cache_root() -> PathBuf {
    connected().cache
}
pub fn temp_root() -> PathBuf {
    connected().temp
}

pub fn ensure_rings() -> Result<Layout, String> {
    try_layout()?;
    let mut roots = global()
        .write()
        .map_err(|_| "Library root state could not be locked")?;
    roots
        .as_mut()
        .ok_or("Library is not configured")?
        .ensure_rings()
}

pub fn assets_capture_dir(kind: &str, job: &str) -> Result<PathBuf, String> {
    AccountId::parse(kind)?;
    AccountId::parse(job)?;
    let layout = ensure_rings()?;
    let dir = layout.assets.join("captures").join(kind).join(job);
    disk::no_symlinks(&dir)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Explicit legacy root-parameterized tools retain the same sibling derivation.
pub fn ring_sibling(content: &Path, name: &str) -> PathBuf {
    content.parent().unwrap_or(content).join(name)
}

pub fn checked_roots() -> Vec<String> {
    let _ = try_layout();
    global()
        .read()
        .ok()
        .and_then(|roots| {
            roots.as_ref().map(|roots| {
                roots
                    .checked_roots()
                    .iter()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .collect()
            })
        })
        .unwrap_or_default()
}

pub fn locate_asset(rel: &str) -> Option<PathBuf> {
    try_layout().ok()?;
    global().read().ok()?.as_ref()?.locate_asset(rel)
}

/// The first screen's choices write `program`'s `roots.toml`; the caller
/// then opens the library with `initialize`. `publish` is `Replace` only
/// for "Use a library on this machine" on the Disconnected screen; a first
/// launch never replaces a `roots.toml`.
pub fn setup_imported(program: &Path, label: &str, publish: Publish) -> Result<Layout, String> {
    setup::setup_publishing(
        program,
        &program.join("library"),
        Mode::Imported,
        label,
        publish,
    )
}

pub fn setup_linked(
    program: &Path,
    path: &Path,
    label: &str,
    publish: Publish,
) -> Result<Layout, String> {
    setup::setup_publishing(program, path, Mode::Linked, label, publish)
}

/// Copy today's folders under `source` into a new library at `library` and
/// write `program`'s `roots.toml` (ST1b); the caller then opens it with
/// `initialize`. The program's own `library\` is imported; anywhere else is
/// linked.
pub fn bring_in(
    program: &Path,
    source: &Path,
    library: &Path,
    label: &str,
    progress: &MoveProgress,
    publish: Publish,
) -> Result<Layout, String> {
    migrate::move_in(program, source, library, label, progress, publish)
}

/// The open library, for the status bar's Library cell (ST3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    pub label: String,
    pub path: PathBuf,
    /// On a drive or folder of its own rather than with the program.
    pub linked: bool,
    /// A drill or test seam: it is never moved.
    pub drill: bool,
}

pub fn home() -> Option<Home> {
    let roots = global().read().ok()?;
    let roots = roots.as_ref()?;
    let layout = roots.paths()?;
    Some(match roots.config() {
        Some(config) if !roots.is_drill() => Home {
            label: config.label.clone(),
            path: layout.library,
            linked: config.mode == Mode::Linked,
            drill: false,
        },
        _ => Home {
            label: "Test library".into(),
            path: layout.library,
            linked: false,
            drill: true,
        },
    })
}

/// Where "Keep it with the program" puts the library.
pub fn program_library() -> Result<PathBuf, String> {
    Ok(program_dir()?.join("library"))
}

/// The program folder of a library that can move: never a drill's.
fn movable() -> Result<PathBuf, String> {
    let roots = global()
        .read()
        .map_err(|_| "Library root state could not be locked")?;
    match roots.as_ref() {
        Some(roots) if roots.is_drill() => {
            Err("This run uses a test library, so it can't be moved.".into())
        }
        Some(roots) if roots.listed => Err(
            "This copy of DevPULSE found your library on this computer's list, so it can't move it. Move it from the DevPULSE you set it up with."
                .into(),
        ),
        Some(roots) => Ok(roots.program.clone()),
        None => program_dir(),
    }
}

/// What moving the library to `to` will do (ST3). Nothing is written.
pub fn plan_switch(to: &Path) -> Result<SwitchPlan, String> {
    switch::plan(&movable()?, to)
}

/// Record the move for the next launch (Q-ST3-2: "Restart, copy, then
/// open"); the caller then restarts.
pub fn request_move(to: &Path) -> Result<SwitchPlan, String> {
    switch::request(&movable()?, to)
}

/// Where a waiting move goes. A drill never has one.
pub fn pending_move() -> Result<Option<PathBuf>, String> {
    match movable() {
        Ok(program) => switch::pending(&program),
        Err(_) => Ok(None),
    }
}

pub fn cancel_move() -> Result<(), String> {
    switch::cancel(&movable()?)
}

/// Run the waiting move before anything opens the library, then
/// `initialize` again to open it where it is now.
pub fn run_pending_move(progress: &MoveProgress) -> Result<Switched, String> {
    switch::run_pending(&movable()?, progress)
}

#[cfg(test)]
mod tests;
