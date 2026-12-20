//! Browse windows — the operator's "separate windows appear on click":
//! one native peer viewport per open folder, a thumbnail grid, click a
//! file to pull it into the project. Pure state + the window BODY; the
//! Composer owns viewport summoning and drains `picked`.

use crate::media_kind;
use dpl_coldlight::{self as cl, Tone};
use egui::{RichText, Sense};
use egui_pilot_ai::{protocol::Role, NodeMetadata, PilotId, PilotKey, UiPilotExt};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The WARM SCAN CACHE (W8, the proactive-buffer law): folder listings
/// shared across every Browse window, seeded at boot for the profile
/// roots + online locations. A cache hit paints INSTANTLY; a revalidating
/// scan runs behind it and refreshes the entry. No UI surface ever
/// walks a directory on the paint thread.
pub type ScanCache = Arc<Mutex<HashMap<PathBuf, Vec<Entry>>>>;

/// Warm the cache OFF-THREAD: the quick-jump roots (probed in the
/// worker — drive-letter probes can block on sleeping media and must
/// never touch the UI thread, not even once) plus `extra` dirs
/// (online locations). Top-level scans only — exactly what a window
/// paints first.
pub fn warm_cache(cache: &ScanCache, extra: Vec<PathBuf>) {
    let cache = Arc::clone(cache);
    let _ = std::thread::Builder::new()
        .name("dpl-browse-warm".into())
        .spawn(move || {
            let mut dirs: Vec<PathBuf> = roots().into_iter().map(|(_, p)| p).collect();
            dirs.extend(extra);
            for dir in dirs {
                let entries = scan(&dir);
                cache
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert(dir, entries);
            }
        });
}

/// The deep-search result cap — SAID in the UI, never a silent cut.
pub const SEARCH_CAP: usize = 500;
/// Mogrt zip-reads per painted frame — a 300-card folder fills over a
/// few frames instead of hitching the window once.
const THUMBS_PER_FRAME: usize = 8;

/// What only the surface that opens a Browse window knows. The editor
/// ingests packs and previews motion-graphics templates; a surface without
/// either offers neither.
pub trait BrowseExtras: Send + Sync {
    /// Whether this surface ingests packs: copies a whole folder into the
    /// library ("Ingest this pack").
    fn ingests(&self) -> bool {
        false
    }
    /// A pack folder's media count and bytes, shown before the copy.
    fn pack_size(&self, _dir: &Path) -> Option<(usize, u64)> {
        None
    }
    /// A template's preview picture (PNG bytes), when this surface reads
    /// templates.
    fn template_thumb(&self, _path: &Path) -> Option<Arc<[u8]>> {
        None
    }
}

/// A surface with no extras: browse, pick files, add locations.
pub struct Plain;

impl BrowseExtras for Plain {}

pub struct Browser {
    /// Distinguishes this window's viewport/pilot ids for its lifetime.
    pub slot: usize,
    /// The surface that opened it, for its pilot ids and dressing.
    pub surface: &'static str,
    /// What only that surface knows.
    extras: Arc<dyn BrowseExtras>,
    pub cwd: PathBuf,
    /// The painted listing. None = not yet available (a scan is running
    /// or about to start) — the window says "opening…" honestly.
    pub entries: Option<Vec<Entry>>,
    /// The in-flight off-thread scan of `cwd` (the proactive-buffer
    /// law: read_dir NEVER runs on the paint thread).
    scanning: Option<Arc<Mutex<Option<Vec<Entry>>>>>,
    /// The shared warm cache — hits paint instantly, scans write back.
    cache: ScanCache,
    /// The quick-jump roots, probed ONCE per window (drive-letter
    /// probes can block seconds on sleeping media — never per frame).
    roots: Vec<(String, PathBuf)>,
    /// Media files clicked since the composer last drained.
    pub picked: Vec<PathBuf>,
    /// Folders "Add as a location"-ed since the composer last drained (ST5).
    pub located: Vec<PathBuf>,
    /// Locate… for an offline location (ST5): its id and name. The bar
    /// offers "This is '…'" until a folder is accepted.
    pub locating: Option<(String, String)>,
    /// The folder doesn't hold the location's files: tap again to use it.
    locate_armed: bool,
    /// A location was located here; the composer refreshes its list.
    pub locations_changed: bool,
    /// A line for the composer's status, drained once.
    pub notice: Option<String>,
    /// A confirmed "Ingest pack" ask (this window's cwd), drained once.
    pub ingest_req: Option<PathBuf>,
    /// The armed ingest confirm — (files, bytes) shown before tap two.
    pub arm: Option<(usize, u64)>,
    /// The filter/search text: typing filters the open folder live;
    /// Enter launches the deep search below.
    pub query: String,
    /// A deep search under `cwd`, running or finished, off the UI
    /// thread. None = the ordinary folder view.
    pub search: Option<Arc<Mutex<Search>>>,
    /// Mogrt preview thumbs (R2a.2), lazily read from each file's
    /// embedded `thumb.png`; None = tried, no thumb (badge card).
    pub thumbs: HashMap<PathBuf, Option<Arc<[u8]>>>,
    pub open: bool,
}

/// One deep search: the worker fills `hits` once and drops `running`.
pub struct Search {
    pub hits: Vec<Entry>,
    pub running: bool,
}

#[derive(Clone, Copy)]
pub enum EntryKind {
    Dir,
    Image,
    Video,
    Audio,
    Element,
}

#[derive(Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: EntryKind,
}

impl Browser {
    pub fn new(
        slot: usize,
        cwd: PathBuf,
        cache: ScanCache,
        surface: &'static str,
        extras: Arc<dyn BrowseExtras>,
    ) -> Self {
        Self {
            slot,
            surface,
            extras,
            cwd,
            entries: None,
            scanning: None,
            cache,
            roots: roots(),
            picked: Vec::new(),
            located: Vec::new(),
            locating: None,
            locate_armed: false,
            locations_changed: false,
            notice: None,
            ingest_req: None,
            arm: None,
            query: String::new(),
            search: None,
            thumbs: HashMap::new(),
            open: true,
        }
    }

    pub fn title(&self) -> String {
        let name = self
            .cwd
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.cwd.to_string_lossy().into_owned());
        format!("Browse — {name}")
    }

    fn go(&mut self, to: PathBuf) {
        self.cwd = to;
        self.entries = None;
        self.scanning = None;
        // Navigation disarms a pending ingest confirm (the two-tap law)
        // and leaves any search behind — new folder, fresh view.
        self.arm = None;
        self.query.clear();
        self.search = None;
    }

    /// Launch the deep search: every media file under `cwd` whose name
    /// matches the query, walked OFF the UI thread (70k-file packs on a
    /// USB disk must never freeze the window).
    fn start_search(&mut self) {
        let state = Arc::new(Mutex::new(Search {
            hits: Vec::new(),
            running: true,
        }));
        self.search = Some(Arc::clone(&state));
        let root = self.cwd.clone();
        let query = self.query.clone();
        let _ = std::thread::Builder::new()
            .name("dpl-browse-search".into())
            .spawn(move || {
                let hits = search_files(&root, &query, SEARCH_CAP);
                let mut s = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                s.hits = hits;
                s.running = false;
            });
    }
}

/// `media_kind`'s string → the card kind.
fn entry_kind(kind: &str) -> EntryKind {
    match kind {
        "video" => EntryKind::Video,
        "audio" => EntryKind::Audio,
        "element" => EntryKind::Element,
        _ => EntryKind::Image,
    }
}

/// Every media file under `root` whose NAME contains `query`
/// (case-insensitive), dot-junk skipped, capped at `cap`, name-sorted —
/// the deep-search worker's whole job, pure and testable.
pub fn search_files(root: &Path, query: &str, cap: usize) -> Vec<Entry> {
    let q = query.to_lowercase();
    let mut stack = vec![root.to_path_buf()];
    let mut out = Vec::new();
    'walk: while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if let Some(kind) = media_kind(&path) {
                if name.to_lowercase().contains(&q) {
                    out.push(Entry {
                        path,
                        name,
                        kind: entry_kind(kind),
                    });
                    if out.len() >= cap {
                        break 'walk;
                    }
                }
            }
        }
    }
    // CACHED: `to_lowercase` allocates, and a plain `sort_by` would run it
    // twice per comparison. Cached keys allocate once per entry.
    out.sort_by_cached_key(|a| a.name.to_lowercase());
    out
}

/// The quick-jump roots: the online locations, the profile's media folders
/// that exist, then every present drive. Pure std — no dialog crate, no
/// new deps.
pub fn roots() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    // Locations first (ST5): the folders linked in place, while online.
    for placed in dpl_roots::locations().unwrap_or_default() {
        if let Some(at) = placed.at {
            out.push((format!("★ {}", placed.location.label), at));
        }
    }
    // Home standard folders — cross-platform (HOME on unix incl. macOS,
    // USERPROFILE on Windows). "Movies" is the macOS "Videos".
    if let Some(home) = home_dir() {
        for name in ["Videos", "Movies", "Pictures", "Downloads", "Desktop"] {
            let p = home.join(name);
            if p.is_dir() {
                out.push((name.to_string(), p));
            }
        }
        if home.is_dir() {
            out.push(("Home".to_string(), home));
        }
    }
    // Windows drives.
    #[cfg(windows)]
    for c in b'A'..=b'Z' {
        let p = PathBuf::from(format!("{}:\\", c as char));
        if p.is_dir() {
            out.push((format!("{}:", c as char), p));
        }
    }
    // Unix mount points (Linux /mnt /media, macOS /Volumes) + root.
    #[cfg(unix)]
    for m in ["/Volumes", "/mnt", "/media", "/"] {
        let p = PathBuf::from(m);
        if p.is_dir() {
            out.push((m.to_string(), p));
        }
    }
    out
}

/// The home directory, cross-platform (`HOME` on unix incl. macOS,
/// `USERPROFILE` on Windows).
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// One folder, honestly: dirs first, then media files, both name-sorted;
/// hidden (dot-prefixed) entries and non-media files are skipped.
pub fn scan(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            dirs.push(Entry {
                path,
                name,
                kind: EntryKind::Dir,
            });
        } else if let Some(kind) = media_kind(&path) {
            files.push(Entry {
                path,
                name,
                kind: entry_kind(kind),
            });
        }
    }
    dirs.sort_by_cached_key(|a| a.name.to_lowercase());
    files.sort_by_cached_key(|a| a.name.to_lowercase());
    dirs.extend(files);
    dirs
}

/// The window BODY (the deferred viewport calls this). Ordinary egui —
/// scan lazily, paint the bar + grid, record picks.
pub fn window_ui(ui: &mut egui::Ui, b: &mut Browser) {
    // The proactive-buffer law: paint from the warm cache instantly and
    // revalidate behind; a cold folder scans OFF-THREAD with an honest
    // "opening…" state. The paint thread never touches the disk.
    if b.entries.is_none() && b.scanning.is_none() {
        if let Some(cached) = b
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&b.cwd)
            .cloned()
        {
            b.entries = Some(cached);
        }
        let slot = Arc::new(Mutex::new(None));
        b.scanning = Some(Arc::clone(&slot));
        let dir = b.cwd.clone();
        let cache = Arc::clone(&b.cache);
        let _ = std::thread::Builder::new()
            .name("dpl-browse-scan".into())
            .spawn(move || {
                let entries = scan(&dir);
                cache
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert(dir, entries.clone());
                *slot
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(entries);
            });
    }
    if let Some(sc) = &b.scanning {
        let fresh = sc
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(entries) = fresh {
            b.entries = Some(entries);
            b.scanning = None;
        } else {
            // Keep a frame queued while the worker fills the listing.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(60));
        }
    }
    let ns = b.slot;
    let mut go: Option<PathBuf> = None;

    ui.horizontal_wrapped(|ui| {
        let up = cl::tip(bar_chip(ui, b.surface, "up", ns, "up"), "Up one folder");
        ui.pilot_track(
            &up,
            NodeMetadata::new(
                PilotId::new("browse.up").child(&PilotKey::new(format!("{ns}"))),
                Role::Button,
                "Up one folder",
            ),
        );
        if up.clicked() {
            if let Some(parent) = b.cwd.parent() {
                go = Some(parent.to_path_buf());
            }
        }
        for (label, path) in b.roots.clone() {
            let here = b.cwd == path;
            let resp = cl::tip(
                bar_chip(ui, b.surface, &label, ns, &label),
                &format!("Jump to {}", path.display()),
            );
            if resp.clicked() && !here {
                go = Some(path);
            }
        }
        // ST5: join THIS folder to the library in place as a location — or,
        // while locating one that went offline, say "this is it".
        if let Some((id, label)) = b.locating.clone() {
            let (text, tip) = if b.locate_armed {
                (
                    format!("Not the same files — use it as '{label}'?"),
                    format!(
                        "This folder doesn't hold the files '{label}' is known by. Tap again to \
                         use it anyway; nothing in it is changed."
                    ),
                )
            } else {
                (
                    format!("This is '{label}'"),
                    format!(
                        "Point '{label}' at this folder. Its files are checked first; nothing \
                         in it is changed."
                    ),
                )
            };
            let here = cl::tip(bar_chip(ui, b.surface, &text, ns, "locate-here"), &tip);
            ui.pilot_track(
                &here,
                NodeMetadata::new(
                    PilotId::new("browse.locate-here").child(&PilotKey::new(format!("{ns}"))),
                    Role::Button,
                    &text,
                ),
            );
            if here.clicked() {
                match dpl_roots::locate_location(&id, &b.cwd, b.locate_armed) {
                    Ok(true) => {
                        b.locating = None;
                        b.locate_armed = false;
                        b.locations_changed = true;
                        b.notice = Some(format!("'{label}' is linked again, here."));
                    }
                    Ok(false) => b.locate_armed = true,
                    Err(error) => {
                        b.locate_armed = false;
                        b.notice = Some(error);
                    }
                }
            }
        } else if let Some(location) = dpl_roots::location_at(&b.cwd) {
            let mine = cl::tip(
                bar_chip(ui, b.surface, "★ A location", ns, "a-location"),
                &format!(
                    "This folder is the location '{}'. Remove it from Composer's Locations; \
                     nothing here is ever changed.",
                    location.label
                ),
            );
            ui.pilot_track(
                &mine,
                NodeMetadata::new(
                    PilotId::new("browse.a-location").child(&PilotKey::new(format!("{ns}"))),
                    Role::Button,
                    "This folder is a location",
                ),
            );
        } else {
            let add = cl::tip(
                bar_chip(ui, b.surface, "Add as a location", ns, "add-location"),
                "Link THIS folder into your library in place: its videos and pictures \
                 show up for your slides, nothing is copied or written here, and it shows \
                 as offline while its drive is away.",
            );
            ui.pilot_track(
                &add,
                NodeMetadata::new(
                    PilotId::new("browse.add-location").child(&PilotKey::new(format!("{ns}"))),
                    Role::Button,
                    "Add this folder as a location",
                ),
            );
            if add.clicked() {
                b.located.push(b.cwd.clone());
            }
        }
        if b.extras.ingests() {
            let ingest_label = match &b.arm {
                Some((files, bytes)) => {
                    format!("Ingest {files} files · {:.2} GB?", *bytes as f64 / 1e9)
                }
                None => "Ingest pack".to_string(),
            };
            let ing = cl::tip(
                bar_chip(ui, b.surface, &ingest_label, ns, "ingest"),
                if b.arm.is_some() {
                    "Tap again to copy this whole folder into your library — \
                     the originals here are never touched"
                } else {
                    "Copy this folder into your library so it's local — two taps; \
                     the size shows before anything moves"
                },
            );
            ui.pilot_track(
                &ing,
                NodeMetadata::new(
                    PilotId::new("browse.ingest").child(&PilotKey::new(format!("{ns}"))),
                    Role::Button,
                    "Ingest this pack",
                )
                .value(if b.arm.is_some() { "armed" } else { "idle" }),
            );
            if ing.clicked() {
                match b.arm.take() {
                    Some(_) => b.ingest_req = Some(b.cwd.clone()),
                    None => b.arm = b.extras.pack_size(&b.cwd),
                }
            }
        }
        ui.label(
            RichText::new(b.cwd.to_string_lossy())
                .small()
                .color(cl::ink::SUBTLE),
        );
    });
    // The filter/search line: typing filters this folder live; Enter
    // searches EVERYTHING under it (off-thread, capped honestly).
    let mut launch = false;
    let mut clear = false;
    ui.horizontal(|ui| {
        let field = egui::TextEdit::singleline(&mut b.query)
            .hint_text("filter this folder — Enter searches every folder under it")
            .desired_width(300.0);
        let fr = cl::tip(
            ui.add(field),
            "Type to narrow what you see; press Enter to search every folder \
             under this one by name (first 500 matches)",
        );
        ui.pilot_track(
            &fr,
            NodeMetadata::new(
                PilotId::new("browse.search").child(&PilotKey::new(format!("{ns}"))),
                Role::TextInput,
                "Search this pack",
            )
            .value(b.query.clone()),
        );
        if fr.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !b.query.trim().is_empty()
        {
            launch = true;
        }
        if (b.search.is_some() || !b.query.is_empty())
            && cl::tip(
                bar_chip(ui, b.surface, "x", ns, "clear-search"),
                "Clear the search and show the folder again",
            )
            .clicked()
        {
            clear = true;
        }
    });
    if launch {
        b.start_search();
    }
    if clear {
        b.query.clear();
        b.search = None;
    }
    ui.add_space(cl::space::S2);

    // Snapshot the search OUTSIDE the paint (never hold the lock across
    // a frame): running flag + finished hits.
    let search_view: Option<(bool, Vec<Entry>)> = b.search.as_ref().map(|s| {
        let s = s.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            s.running,
            if s.running {
                Vec::new()
            } else {
                s.hits.clone()
            },
        )
    });
    let here = b
        .cwd
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| b.cwd.to_string_lossy().into_owned());
    let entries = b.entries.as_deref().unwrap_or(&[]);
    let mut picked: Option<PathBuf> = None;
    let extras = Arc::clone(&b.extras);
    let thumbs = &mut b.thumbs;
    let mut thumb_budget = THUMBS_PER_FRAME;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| match &search_view {
            Some((true, _)) => {
                ui.label(
                    RichText::new(format!("Searching everything under {here}…"))
                        .color(cl::ink::MUTED),
                );
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(200));
            }
            Some((false, hits)) => {
                let line = if hits.is_empty() {
                    format!("Nothing named like \"{}\" under {here}.", b.query)
                } else if hits.len() >= SEARCH_CAP {
                    format!(
                        "{SEARCH_CAP}+ found under {here} — the first {SEARCH_CAP} shown; \
                         narrow the search for the rest."
                    )
                } else {
                    format!("{} found under {here}.", hits.len())
                };
                ui.label(RichText::new(line).small().color(cl::ink::SUBTLE));
                ui.add_space(cl::space::S1);
                let refs: Vec<&Entry> = hits.iter().collect();
                if let Some(i) = entry_grid(
                    ui,
                    &refs,
                    ns,
                    "hits",
                    thumbs,
                    &mut thumb_budget,
                    extras.as_ref(),
                ) {
                    picked = Some(hits[i].path.clone());
                }
            }
            None if b.entries.is_none() => {
                ui.label(RichText::new("opening this folder…").color(cl::ink::MUTED));
            }
            None => {
                let q = b.query.to_lowercase();
                let shown: Vec<&Entry> = entries
                    .iter()
                    .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q))
                    .collect();
                if shown.is_empty() {
                    ui.label(
                        RichText::new(if q.is_empty() {
                            "Nothing here — no folders and no media files this window imports."
                                .to_string()
                        } else {
                            format!(
                                "Nothing in this folder matches \"{}\" — Enter searches \
                                 deeper.",
                                b.query
                            )
                        })
                        .color(cl::ink::MUTED),
                    );
                }
                if let Some(i) = entry_grid(
                    ui,
                    &shown,
                    ns,
                    "folder",
                    thumbs,
                    &mut thumb_budget,
                    extras.as_ref(),
                ) {
                    match shown[i].kind {
                        EntryKind::Dir => go = Some(shown[i].path.clone()),
                        _ => picked = Some(shown[i].path.clone()),
                    }
                }
            }
        });
    // Budget spent = thumbs still unread below the fold; the next frame
    // continues filling.
    if thumb_budget == 0 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(60));
    }
    if let Some(p) = picked {
        b.picked.push(p);
    }
    if let Some(to) = go {
        b.go(to);
    }
}

/// A mogrt entry's preview bytes: cached, or read NOW if the frame's
/// budget allows (the miss stays a badge until a later frame fills it).
fn mogrt_thumb(
    e: &Entry,
    cache: &mut HashMap<PathBuf, Option<Arc<[u8]>>>,
    budget: &mut usize,
    extras: &dyn BrowseExtras,
) -> Option<Arc<[u8]>> {
    if !matches!(e.kind, EntryKind::Element) {
        return None;
    }
    let is_mogrt = e
        .path
        .extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| x.eq_ignore_ascii_case("mogrt"));
    if !is_mogrt {
        return None;
    }
    if let Some(cached) = cache.get(&e.path) {
        return cached.clone();
    }
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    let loaded: Option<Arc<[u8]>> = extras.template_thumb(&e.path);
    cache.insert(e.path.clone(), loaded.clone());
    loaded
}

/// The thumbnail grid over any entry list; returns the clicked index.
fn entry_grid(
    ui: &mut egui::Ui,
    items: &[&Entry],
    ns: usize,
    tag: &str,
    thumbs: &mut HashMap<PathBuf, Option<Arc<[u8]>>>,
    budget: &mut usize,
    extras: &dyn BrowseExtras,
) -> Option<usize> {
    let mut clicked = None;
    let avail = ui.available_width();
    let cols = ((avail / 180.0).floor() as usize).clamp(1, 6);
    let card_w = (avail - cl::space::S2 * (cols - 1) as f32) / cols as f32;
    let thumb_h = card_w * 9.0 / 16.0;
    egui::Grid::new(("dpl_browse_grid", ns, tag.to_string()))
        .num_columns(cols)
        .spacing([cl::space::S2, cl::space::S2])
        .show(ui, |ui| {
            for (n, e) in items.iter().enumerate() {
                let png = mogrt_thumb(e, thumbs, budget, extras);
                if card(ui, e, card_w, thumb_h, ns, png) {
                    clicked = Some(n);
                }
                if (n + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
    clicked
}

/// One entry card: folder = named plate; image = the image itself;
/// mogrt = its embedded thumb when read (R2a.2); video/other element =
/// honest badge plates (video posters are made at import, never by
/// probing folders). The whole card is the hit target.
fn card(
    ui: &mut egui::Ui,
    e: &Entry,
    w: f32,
    thumb_h: f32,
    ns: usize,
    mogrt_png: Option<Arc<[u8]>>,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, thumb_h + 18.0), Sense::click());
    let thumb = egui::Rect::from_min_size(rect.min, egui::vec2(w, thumb_h));
    let painter = ui.painter();
    painter.rect_filled(thumb, cl::RADIUS_SM, cl::surface::WELL);
    let (center_text, center_tone) = match e.kind {
        EntryKind::Image => {
            let uri = format!("file:///{}", e.path.to_string_lossy().replace('\\', "/"));
            egui::Image::new(uri)
                .corner_radius(cl::RADIUS_SM)
                .paint_at(ui, thumb);
            ("", Tone::Cyan)
        }
        EntryKind::Video => ("VIDEO", Tone::Cyan),
        EntryKind::Audio => ("AUDIO", Tone::Coral),
        EntryKind::Element => match &mogrt_png {
            Some(png) => {
                // bytes:// with a stable per-file uri — egui caches the
                // decode; the Arc clone is refcount-cheap.
                let uri = format!("bytes://mogrt-thumb/{}", e.path.to_string_lossy());
                egui::Image::from_bytes(uri, egui::load::Bytes::Shared(Arc::clone(png)))
                    .corner_radius(cl::RADIUS_SM)
                    .paint_at(ui, thumb);
                ("", Tone::Lime)
            }
            None => ("ELEMENT", Tone::Lime),
        },
        EntryKind::Dir => ("FOLDER", Tone::Magenta),
    };
    if !center_text.is_empty() {
        painter.text(
            thumb.center(),
            egui::Align2::CENTER_CENTER,
            center_text,
            egui::FontId::monospace(12.0),
            center_tone.color(),
        );
        let ext = e
            .path
            .extension()
            .map(|x| x.to_string_lossy().to_ascii_uppercase())
            .unwrap_or_default();
        if !matches!(e.kind, EntryKind::Dir) {
            painter.text(
                egui::pos2(thumb.max.x - 5.0, thumb.max.y - 4.0),
                egui::Align2::RIGHT_BOTTOM,
                ext,
                egui::FontId::monospace(10.0),
                cl::ink::STRONG,
            );
        }
    }
    let hovered = resp.hovered();
    painter.rect_stroke(
        thumb,
        cl::RADIUS_SM,
        egui::Stroke::new(
            if hovered { 2.0 } else { 1.0 },
            if hovered {
                Tone::Magenta.color()
            } else {
                cl::surface::HAIRLINE
            },
        ),
        egui::StrokeKind::Inside,
    );
    painter.text(
        egui::pos2(rect.min.x + 2.0, rect.max.y - 2.0),
        egui::Align2::LEFT_BOTTOM,
        &e.name,
        egui::FontId::proportional(11.0),
        if hovered {
            cl::ink::STRONG
        } else {
            cl::ink::BASE
        },
    );
    let tipped = cl::tip(
        resp,
        match e.kind {
            EntryKind::Dir => "Open this folder",
            EntryKind::Video => "Pull this clip into your project — it lands on the timeline",
            EntryKind::Image => "Pull this image into your library",
            EntryKind::Audio => {
                "Pull this track into your library (timeline audio lands with the Narrate pass)"
            }
            EntryKind::Element => {
                "File this element into your library (parsing lands with the .aep pass)"
            }
        },
    );
    ui.pilot_track(
        &tipped,
        NodeMetadata::new(
            PilotId::new("browse.entry").child(&PilotKey::new(format!("{ns}:{}", e.name))),
            Role::Button,
            &e.name,
        ),
    );
    tipped.clicked()
}

/// A small brutal chip for the window's top bar.
fn bar_chip(
    ui: &mut egui::Ui,
    surface: &'static str,
    text: &str,
    ns: usize,
    key: &str,
) -> egui::Response {
    let inner = cl::dressed(
        surface,
        cl::Intent::Chrome,
        Tone::Cyan,
        cl::TraitState::Idle,
    )
    .margin(egui::Margin::symmetric(6, 3))
    .show(ui, |ui| {
        ui.label(RichText::new(text).small().strong());
    });
    ui.interact(
        inner.response.rect,
        egui::Id::unique(("browse-chip", ns, key.to_string())),
        Sense::click(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_are_populated_cross_platform() {
        // The Windows-only bug: `roots()` returned EMPTY on Linux/macOS, so a
        // Browse window had nowhere to go. Now it must always offer somewhere
        // (unix "/" is always a dir; Windows has drive letters).
        let r = roots();
        assert!(
            !r.is_empty(),
            "browse has quick-jump destinations on this OS"
        );
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("dpl-files-tests")
            .join(format!("browse-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn search_finds_nested_matches_case_insensitively_and_sorted() {
        let root = scratch("deep");
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::create_dir_all(root.join("b").join("c")).unwrap();
        std::fs::create_dir_all(root.join(".junk")).unwrap();
        std::fs::write(root.join("a").join("Lower-Third.mp4"), b"x").unwrap();
        std::fs::write(root.join("b").join("c").join("LOWER_thirds_02.mov"), b"x").unwrap();
        std::fs::write(root.join("b").join("lower-notes.txt"), b"x").unwrap();
        std::fs::write(root.join(".junk").join("lower.mp4"), b"x").unwrap();
        std::fs::write(root.join("song.wav"), b"x").unwrap();

        let hits = search_files(&root, "lower", SEARCH_CAP);
        let names: Vec<&str> = hits.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["Lower-Third.mp4", "LOWER_thirds_02.mov"],
            "nested + case-insensitive, name-sorted; txt and dot-dirs never"
        );
        assert!(search_files(&root, "zzz", SEARCH_CAP).is_empty());
        // The empty query matches every media file (the browse-all sweep).
        assert_eq!(search_files(&root, "", SEARCH_CAP).len(), 3);
    }

    #[test]
    fn search_caps_honestly() {
        let root = scratch("cap");
        for i in 0..7 {
            std::fs::write(root.join(format!("clip-{i}.mp4")), b"x").unwrap();
        }
        assert_eq!(search_files(&root, "clip", 3).len(), 3, "cap honored");
        assert_eq!(search_files(&root, "clip", 100).len(), 7);
    }

    #[test]
    fn navigation_clears_the_search_view() {
        let root = scratch("nav");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let mut b = Browser::new(
            0,
            root.clone(),
            ScanCache::default(),
            "test",
            Arc::new(Plain),
        );
        b.query = "x".into();
        b.search = Some(Arc::new(Mutex::new(Search {
            hits: Vec::new(),
            running: false,
        })));
        b.go(root.join("sub"));
        assert!(b.query.is_empty() && b.search.is_none(), "fresh view");
        assert!(b.arm.is_none());
    }
}
