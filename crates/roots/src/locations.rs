//! Locations (ST5; R83, R288): folders that join the library in place — a
//! drive of videos, a share, a pack folder. The library keeps a record of
//! each one and never writes anything inside it (ruled 2026-10-27, Q-ST5-1).
//! A linked file is named `locations/<id>/<path inside>`, which resolves to
//! wherever the folder is now: slides keep working when the drive comes back
//! on another letter, and an export can copy the file in under the same name.

use crate::{copy, disk, guard};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError, RwLock};

/// The first part of every linked file's name.
pub const PREFIX: &str = "locations";
const FILE: &str = "locations.json";
/// Where the old lists are kept once they have moved in (ST5b).
const MOVED: &str = "moved-to-locations";
const VERSION: u32 = 1;
/// How many of a folder's files are noted to recognise it later.
const SAMPLE: usize = 32;
/// How deep the sample looks: the folder and two levels below it.
const SAMPLE_DEPTH: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    pub id: String,
    pub label: String,
    /// Where it was last seen: relative to the library when it is on the
    /// library's own drive (so it follows that drive's letter), else absolute.
    pub path: PathBuf,
    /// Which drive and which folder on it, as the OS knows them (ST5c): it
    /// follows a rename or a move on that drive, under any letter or name.
    /// `None` until the folder is first seen, and where the OS keeps none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<Identity>,
    /// Some of its files and their sizes when it was added or located, to
    /// recognise it on another drive letter without writing anything into it.
    pub sample: Vec<(String, u64)>,
    /// Not indexed yet (ST5b): the app indexes its files the first time its
    /// folder is seen, then clears this.
    #[serde(default, skip_serializing_if = "is_false")]
    pub waiting: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A location's drive and folder (`dpl_volume::FolderId`), as the record
/// keeps them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub volume: String,
    pub file: String,
}

impl Identity {
    fn of(folder: &Path) -> Option<Self> {
        dpl_volume::identify(folder).map(|id| Self {
            volume: id.volume,
            file: id.file,
        })
    }

    pub fn folder_id(&self) -> dpl_volume::FolderId {
        dpl_volume::FolderId {
            volume: self.volume.clone(),
            file: self.file.clone(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Record {
    v: u32,
    locations: Vec<Location>,
}

/// A location and where it is now; `at` is `None` while it is offline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub location: Location,
    pub at: Option<PathBuf>,
    /// Where its record points as a full path: its folder while online,
    /// where it was last seen while offline.
    pub last: PathBuf,
}

/// One library's locations: the library folder (for relative paths) and the
/// account's `.userdata` (where the record lives).
pub(crate) struct Store<'a> {
    pub library: &'a Path,
    pub userdata: &'a Path,
}

/// The record as last read or written, so the per-frame `resolve` never
/// reads the file: keyed by the `.userdata` it came from.
static CACHE: RwLock<Option<(PathBuf, Vec<Location>)>> = RwLock::new(None);

/// Where each location was at the last look (ST5a′): lists and painters read
/// this, so no frame ever waits on a drive. Keyed by its `.userdata`.
static PLACED: RwLock<Option<(PathBuf, Vec<Placed>)>> = RwLock::new(None);

/// Counts every look that found a location gone, back, or somewhere new.
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// Each offline location and the folder its search started from (ST5c):
/// searched once per run, so a slow drive isn't walked every two seconds.
static SEARCHED: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());

/// One edit of the record at a time: the watch's thread and a tap can both
/// change it.
static EDIT: Mutex<()> = Mutex::new(());

pub fn changes() -> u64 {
    CHANGES.load(Ordering::Acquire)
}

impl Store<'_> {
    fn file(&self) -> PathBuf {
        self.userdata.join(FILE)
    }

    pub fn load(&self) -> Result<Vec<Location>, String> {
        if let Some((from, locations)) = CACHE.read().ok().as_deref().and_then(Option::as_ref) {
            if from == self.userdata {
                return Ok(locations.clone());
            }
        }
        let file = self.file();
        let locations = match std::fs::read_to_string(&file) {
            Ok(raw) => {
                let record: Record =
                    serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", file.display()))?;
                crate::model::version(record.v, FILE)?;
                record.locations
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        self.remember(&locations);
        Ok(locations)
    }

    fn remember(&self, locations: &[Location]) {
        if let Ok(mut cache) = CACHE.write() {
            *cache = Some((self.userdata.to_path_buf(), locations.to_vec()));
        }
    }

    /// Write the record whole (a `.tmp`, then a rename), asking the library
    /// first (ST2b).
    fn save(&self, locations: &[Location]) -> Result<(), String> {
        let userdata = guard::writable(self.userdata)?;
        std::fs::create_dir_all(&userdata).map_err(|e| format!("{}: {e}", userdata.display()))?;
        let file = userdata.join(FILE);
        let staged = userdata.join(format!("{FILE}.tmp"));
        let mut json = serde_json::to_string_pretty(&Record {
            v: VERSION,
            locations: locations.to_vec(),
        })
        .map_err(|e| e.to_string())?;
        json.push('\n');
        std::fs::write(&staged, json).map_err(|e| format!("{}: {e}", staged.display()))?;
        std::fs::rename(&staged, &file).map_err(|e| format!("{}: {e}", file.display()))?;
        self.remember(locations);
        self.publish(self.place(locations.to_vec()));
        Ok(())
    }

    /// Where a location's record points, as a full path.
    pub fn full(&self, location: &Location) -> PathBuf {
        disk::absolute(&location.path, self.library).unwrap_or_else(|_| location.path.clone())
    }

    /// How a folder is recorded: relative to the library when they share a
    /// drive, so a drive that comes back on another letter carries both.
    fn stored(&self, folder: &Path) -> PathBuf {
        relative(folder, self.library).unwrap_or_else(|| folder.to_path_buf())
    }

    /// Join `folder` as a location, waiting to be indexed. Nothing inside it
    /// is written.
    pub fn add(&self, folder: &Path, label: &str) -> Result<Location, String> {
        if !folder.is_absolute() {
            return Err("Paste the full path of the folder.".into());
        }
        let folder = disk::absolute(folder, folder)?;
        disk::no_symlinks(&folder)?;
        if !folder.is_dir() {
            return Err(format!(
                "{} isn't a folder that can be opened.",
                folder.display()
            ));
        }
        let _edit = EDIT.lock().unwrap_or_else(PoisonError::into_inner);
        let mut locations = self.load()?;
        if let Some(known) = locations.iter().find(|l| self.full(l) == folder) {
            return Err(format!(
                "That folder is already the location '{}'.",
                known.label
            ));
        }
        let location = self.record(&folder, label, sample(&folder))?;
        locations.push(location.clone());
        self.save(&locations)?;
        Ok(location)
    }

    /// A location's folder is never inside the library, nor one holding it.
    fn beside_library(&self, folder: &Path) -> Result<(), String> {
        if copy::inside(folder, self.library) {
            return Err("That folder is already inside your library.".into());
        }
        if copy::inside(self.library, folder) {
            return Err("Your library is inside that folder; choose a folder beside it.".into());
        }
        Ok(())
    }

    /// A new, waiting record for `folder`: never one inside the library,
    /// nor one holding it.
    fn record(
        &self,
        folder: &Path,
        label: &str,
        sample: Vec<(String, u64)>,
    ) -> Result<Location, String> {
        self.beside_library(folder)?;
        let label = match label.trim() {
            "" => folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| folder.display().to_string()),
            label => label.to_owned(),
        };
        crate::model::label(&label)?;
        Ok(Location {
            id: new_id(),
            label,
            path: self.stored(folder),
            identity: Identity::of(folder),
            sample,
            waiting: true,
        })
    }

    /// Record each of `folders` as a waiting location, plugged in or not
    /// (ST5b: the old lists move in whether their drive is here or not). A
    /// folder already a location is skipped; one that can't be (a link, the
    /// library's own) is named in the notes. Returns how many joined.
    pub fn adopt(&self, folders: &[PathBuf]) -> Result<(usize, Vec<String>), String> {
        let _edit = EDIT.lock().unwrap_or_else(PoisonError::into_inner);
        let mut locations = self.load()?;
        let (mut joined, mut notes) = (0, Vec::new());
        for folder in folders {
            let joining = disk::absolute(folder, folder)
                .and_then(|folder| disk::no_symlinks(&folder).map(|()| folder))
                .and_then(|folder| {
                    if locations.iter().any(|l| self.full(l) == folder) {
                        return Ok(None);
                    }
                    // A folder that isn't here yet notes its files once it is.
                    let known = if folder.is_dir() {
                        sample(&folder)
                    } else {
                        Vec::new()
                    };
                    self.record(&folder, "", known).map(Some)
                });
            match joining {
                Ok(Some(location)) => {
                    locations.push(location);
                    joined += 1;
                }
                Ok(None) => {}
                Err(why) => notes.push(format!("{}: {why}", folder.display())),
            }
        }
        if joined > 0 {
            self.save(&locations)?;
        }
        Ok((joined, notes))
    }

    /// The pinned packs (`content/elements/sources.json`) and Browse's
    /// libraries (`.userdata/libraries.json`) join as locations, once (ST5b).
    /// Each list is then kept in `.userdata/moved-to-locations/`, never
    /// deleted; a list that isn't there has nothing left to move.
    pub fn adopt_old_lists(&self, content: &Path) -> Result<(usize, Vec<String>), String> {
        let (mut joined, mut notes) = (0, Vec::new());
        for list in [
            content.join("elements").join("sources.json"),
            self.userdata.join("libraries.json"),
        ] {
            let raw = match std::fs::read_to_string(&list) {
                Ok(raw) => raw,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("{}: {e}", list.display())),
            };
            let folders: Vec<PathBuf> =
                serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", list.display()))?;
            let (n, why) = self.adopt(&folders)?;
            joined += n;
            notes.extend(why);
            let list = guard::writable(&list)?;
            let kept = guard::writable(&self.userdata.join(MOVED))?;
            std::fs::create_dir_all(&kept).map_err(|e| format!("{}: {e}", kept.display()))?;
            let name = list
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut keep = kept.join(&name);
            let mut n = 1;
            while keep.exists() {
                keep = kept.join(format!("{n}-{name}"));
                n += 1;
            }
            if std::fs::rename(&list, &keep).is_err() {
                // Another volume (a drill's roots): copy, then let it go.
                std::fs::copy(&list, &keep).map_err(|e| format!("{}: {e}", keep.display()))?;
                std::fs::remove_file(&list).map_err(|e| format!("{}: {e}", list.display()))?;
            }
        }
        Ok((joined, notes))
    }

    /// `id`'s files are indexed (ST5b): it no longer waits, and one that
    /// joined while away notes the files it is known by now.
    pub fn indexed(&self, id: &str) -> Result<(), String> {
        let _edit = EDIT.lock().unwrap_or_else(PoisonError::into_inner);
        let mut locations = self.load()?;
        let location = locations
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or("That location is no longer in your library.")?;
        location.waiting = false;
        let full = self.full(location);
        if full.is_dir() {
            if location.sample.is_empty() {
                location.sample = sample(&full);
            }
            if location.identity.is_none() {
                location.identity = Identity::of(&full);
            }
        }
        self.save(&locations)
    }

    /// The online location `file` sits in (the deepest, should one hold
    /// another), and its path inside, as at the last look.
    pub fn containing(&self, file: &Path) -> Option<(Location, PathBuf)> {
        self.with_placed(|placed| {
            placed
                .iter()
                .filter_map(|p| Some((p, p.at.as_ref()?)))
                .filter(|(_, at)| file.starts_with(at))
                .max_by_key(|(_, at)| at.components().count())
                .and_then(|(p, at)| {
                    let inside = file.strip_prefix(at).ok()?;
                    (!inside.as_os_str().is_empty())
                        .then(|| (p.location.clone(), inside.to_path_buf()))
                })
        })
        .ok()?
    }

    /// Every location, online where its folder is, offline where it isn't:
    /// looked at now, and kept as the last look.
    pub fn list(&self) -> Result<Vec<Placed>, String> {
        let placed = self.place(self.load()?);
        self.publish(placed.clone());
        Ok(placed)
    }

    fn place(&self, locations: Vec<Location>) -> Vec<Placed> {
        locations
            .into_iter()
            .map(|location| {
                let last = self.full(&location);
                let at = last.is_dir().then(|| last.clone());
                Placed { location, at, last }
            })
            .collect()
    }

    /// Keep `placed` as the last look, counting it when anything moved.
    fn publish(&self, placed: Vec<Placed>) {
        let mut last = PLACED.write().unwrap_or_else(PoisonError::into_inner);
        let same = last
            .as_ref()
            .is_some_and(|(from, was)| from == self.userdata && *was == placed);
        if !same {
            *last = Some((self.userdata.to_path_buf(), placed));
            CHANGES.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// `pick` from the last look, without touching a drive; the first ask
    /// looks.
    fn with_placed<R>(&self, pick: impl FnOnce(&[Placed]) -> R) -> Result<R, String> {
        if let Some((from, placed)) = PLACED.read().ok().as_deref().and_then(Option::as_ref) {
            if from == self.userdata {
                return Ok(pick(placed));
            }
        }
        Ok(pick(&self.list()?))
    }

    /// Every location as at the last look.
    pub fn placed(&self) -> Result<Vec<Placed>, String> {
        self.with_placed(<[Placed]>::to_vec)
    }

    /// Look for each offline location by its identity (`find`, ST5c), then
    /// in `elsewhere(its last path)` — the same place on other drives — and
    /// keep the first that holds the files it is known by. An online one
    /// with no identity yet learns it. Returns how many came back.
    pub fn refresh_with(
        &self,
        elsewhere: impl Fn(&Path) -> Vec<PathBuf>,
        find: impl Fn(&Identity) -> Option<PathBuf>,
    ) -> Result<usize, String> {
        // Look without holding the record: a drive can be slow to answer.
        let mut moved = Vec::new();
        let mut learned = Vec::new();
        for location in self.load()? {
            let full = self.full(&location);
            if full.is_dir() {
                if location.identity.is_none() {
                    if let Some(identity) = Identity::of(&full) {
                        learned.push((location.id, identity));
                    }
                }
                continue;
            }
            let place = location
                .identity
                .as_ref()
                .and_then(&find)
                .into_iter()
                .chain(elsewhere(&full))
                .find(|candidate| takes(candidate, &location.sample));
            if let Some(place) = place {
                moved.push((location.id, place));
            }
        }
        if moved.is_empty() && learned.is_empty() {
            return Ok(0);
        }
        let _edit = EDIT.lock().unwrap_or_else(PoisonError::into_inner);
        let mut locations = self.load()?;
        let found = self.repoint(&mut locations, moved);
        for (id, identity) in learned {
            if let Some(location) = locations.iter_mut().find(|l| l.id == id) {
                location.identity = Some(identity);
            }
        }
        match self.save(&locations) {
            Ok(()) => Ok(found),
            // Learning an identity can wait for a library that takes writes.
            Err(_) if found == 0 => Ok(0),
            Err(why) => Err(why),
        }
    }

    /// Look near where each offline location was for its folder (ST5c):
    /// from the nearest folder of its last path that is still there, and
    /// from the top of its drive wherever that drive is now, by its identity
    /// and by its files. Each location is searched from each start once per
    /// run, at most `budget` folders; only the watch thread calls this, so
    /// the first paint never waits on it. Returns how many came back.
    pub fn search(&self, budget: usize) -> Result<usize, String> {
        let mut moved = Vec::new();
        for location in self.load()? {
            let full = self.full(&location);
            if full.is_dir() || (location.identity.is_none() && location.sample.is_empty()) {
                continue;
            }
            let probe = location
                .identity
                .as_ref()
                .map(|identity| dpl_volume::Probe::new(&identity.folder_id()));
            let first = location.sample.first().map(|(rel, _)| rel.as_str());
            let test = |dir: &Path| {
                let maybe = probe.as_ref().is_some_and(|probe| probe.is(dir))
                    || first.is_some_and(|rel| dir.join(rel).is_file());
                maybe && takes(dir, &location.sample)
            };
            let mut starts: Vec<PathBuf> = full
                .ancestors()
                .find(|dir| dir.is_dir())
                .map(Path::to_path_buf)
                .into_iter()
                .collect();
            let drive = location
                .identity
                .as_ref()
                .and_then(|identity| dpl_volume::mount_of(&identity.volume));
            if let Some(drive) = drive {
                if !starts.iter().any(|start| start.starts_with(&drive)) {
                    starts.push(drive);
                }
            }
            for start in starts {
                {
                    let mut searched = SEARCHED.lock().unwrap_or_else(PoisonError::into_inner);
                    let key = (location.id.clone(), start.clone());
                    if searched.contains(&key) {
                        continue;
                    }
                    searched.push(key);
                }
                if let Some(place) = dpl_volume::search(&start, budget, &test) {
                    moved.push((location.id.clone(), place));
                    break;
                }
            }
        }
        if moved.is_empty() {
            return Ok(0);
        }
        let _edit = EDIT.lock().unwrap_or_else(PoisonError::into_inner);
        let mut locations = self.load()?;
        let found = self.repoint(&mut locations, moved);
        if found > 0 {
            self.save(&locations)?;
        }
        Ok(found)
    }

    /// Point each `(id, place)` of `moved` at its place, with the identity
    /// it has there. Returns how many were still in the record.
    fn repoint(&self, locations: &mut [Location], moved: Vec<(String, PathBuf)>) -> usize {
        let mut found = 0;
        for (id, place) in moved {
            if let Some(location) = locations.iter_mut().find(|l| l.id == id) {
                location.path = self.stored(&place);
                location.identity = Identity::of(&place);
                found += 1;
            }
        }
        found
    }

    /// Point a location at another folder: where it is now, or wherever the
    /// person says (Change folder…, ST5c). A folder that doesn't hold the
    /// files it is known by is accepted only when the person confirms
    /// (`Ok(false)` asks); then its files are noted again. Never a folder
    /// inside the library, holding it, or already another location.
    pub fn locate(&self, id: &str, folder: &Path, confirmed: bool) -> Result<bool, String> {
        if !folder.is_absolute() || !folder.is_dir() {
            return Err("Paste the full path of the folder where it is now.".into());
        }
        let folder = disk::absolute(folder, folder)?;
        disk::no_symlinks(&folder)?;
        self.beside_library(&folder)?;
        let _edit = EDIT.lock().unwrap_or_else(PoisonError::into_inner);
        let mut locations = self.load()?;
        if let Some(other) = locations
            .iter()
            .find(|l| l.id != id && self.full(l) == folder)
        {
            return Err(format!(
                "That folder is already the location '{}'.",
                other.label
            ));
        }
        let location = locations
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or("That location is no longer in your library.")?;
        let known = matches(&folder, &location.sample);
        if !known && !confirmed {
            return Ok(false);
        }
        location.path = self.stored(&folder);
        location.identity = Identity::of(&folder);
        if !known || location.sample.is_empty() {
            location.sample = sample(&folder);
        }
        self.save(&locations)?;
        Ok(true)
    }

    /// Forget a location. Its folder and files are never touched.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let _edit = EDIT.lock().unwrap_or_else(PoisonError::into_inner);
        let mut locations = self.load()?;
        let before = locations.len();
        locations.retain(|l| l.id != id);
        if locations.len() == before {
            return Err("That location is no longer in your library.".into());
        }
        self.save(&locations)
    }

    /// `locations/<id>/<path inside>` to the file where its location was at
    /// the last look. An offline location's drive is never touched.
    pub fn resolve(&self, reference: &Path) -> Option<PathBuf> {
        let (id, inside) = split(reference)?;
        let folder = self
            .with_placed(|placed| placed.iter().find(|p| p.location.id == id)?.at.clone())
            .ok()??;
        let file = folder.join(inside);
        file.is_file().then_some(file)
    }

    /// The location a reference names, online or not, for the offline note.
    pub fn of(&self, reference: &Path) -> Option<Location> {
        let (id, _) = split(reference)?;
        self.with_placed(|placed| {
            placed
                .iter()
                .find(|p| p.location.id == id)
                .map(|p| p.location.clone())
        })
        .ok()?
    }
}

/// `locations/<id>/<path inside>` split into the id and the path inside.
/// Anything else — or a path that tries to climb out — is not a reference.
pub fn split(reference: &Path) -> Option<(String, PathBuf)> {
    let mut parts = reference.components();
    if parts.next()? != Component::Normal(PREFIX.as_ref()) {
        return None;
    }
    let Component::Normal(id) = parts.next()? else {
        return None;
    };
    let inside = parts.as_path();
    if inside.as_os_str().is_empty()
        || inside
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return None;
    }
    Some((id.to_string_lossy().into_owned(), inside.to_path_buf()))
}

/// The reference a slide stores for `file` inside a location's folder.
pub fn reference(location: &Location, inside: &Path) -> String {
    let inside = inside.to_string_lossy().replace('\\', "/");
    format!("{PREFIX}/{}/{inside}", location.id)
}

fn new_id() -> String {
    let one = RandomState::new().build_hasher().finish();
    let two = RandomState::new().build_hasher().finish();
    format!("loc-{one:016x}{two:016x}")
}

/// The first files of a folder (sorted, the folder and two levels below),
/// with their sizes.
fn sample(folder: &Path) -> Vec<(String, u64)> {
    fn visit(base: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, u64)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
        entries.sort();
        for path in entries {
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_file() {
                let rel = path
                    .strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, meta.len()));
            } else if meta.is_dir() && !disk::is_link(&meta) && depth + 1 < SAMPLE_DEPTH {
                visit(base, &path, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    visit(folder, folder, 0, &mut out);
    out.truncate(SAMPLE);
    out
}

/// A folder found for a location is taken when it isn't in a trash or system
/// folder (a deleted folder keeps its identity in the Recycle Bin) and holds
/// the files the location is known by.
fn takes(folder: &Path, sample: &[(String, u64)]) -> bool {
    folder.is_dir() && !dpl_volume::in_trash(folder) && matches(folder, sample)
}

/// The folder still holds at least half of the files a location is known
/// by, at their sizes: new files may have been added and a few removed.
fn matches(folder: &Path, sample: &[(String, u64)]) -> bool {
    if sample.is_empty() {
        return folder.is_dir();
    }
    let present = sample
        .iter()
        .filter(|(rel, size)| {
            std::fs::metadata(folder.join(rel))
                .is_ok_and(|meta| meta.is_file() && meta.len() == *size)
        })
        .count();
    present * 2 >= sample.len()
}

/// Re-record every location in a moved library's copy (ST3): each one is
/// resolved against where the library was, then recorded against where it
/// is now, the way `Store::stored` records a new one. Written in the copy
/// before its marker is published; nothing inside a location is touched.
pub(crate) fn rebase(userdata: &Path, from: &Path, to: &Path) -> Result<(), String> {
    let file = userdata.join(FILE);
    let raw = match std::fs::read_to_string(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
        Ok(raw) => raw,
    };
    let mut record: Record =
        serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", file.display()))?;
    crate::model::version(record.v, FILE)?;
    for location in &mut record.locations {
        let full = disk::absolute(&location.path, from).unwrap_or_else(|_| location.path.clone());
        location.path = relative(&full, to).unwrap_or(full);
    }
    let staged = userdata.join(format!("{FILE}.tmp"));
    let mut json = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())?;
    json.push('\n');
    std::fs::write(&staged, json).map_err(|e| format!("{}: {e}", staged.display()))?;
    std::fs::rename(&staged, &file).map_err(|e| format!("{}: {e}", file.display()))
}

/// `path` relative to `base` when both are on the same drive (or, outside
/// Windows, under the same mount), with `..` where it climbs.
fn relative(path: &Path, base: &Path) -> Option<PathBuf> {
    let (path_parts, base_parts): (Vec<_>, Vec<_>) =
        (path.components().collect(), base.components().collect());
    let same_root = |a: &[Component], b: &[Component]| match (a.first(), b.first()) {
        (Some(Component::Prefix(x)), Some(Component::Prefix(y))) => {
            x.as_os_str().to_string_lossy().to_ascii_lowercase()
                == y.as_os_str().to_string_lossy().to_ascii_lowercase()
        }
        (Some(x), Some(y)) => x == y,
        _ => false,
    };
    if !same_root(&path_parts, &base_parts) {
        return None;
    }
    #[cfg(not(windows))]
    {
        // Outside Windows a removable drive is a mount point: a path travels
        // with the library only when both sit under the same one, or
        // neither is under any.
        if crate::discovery::mount_root(path) != crate::discovery::mount_root(base) {
            return None;
        }
    }
    let common = path_parts
        .iter()
        .zip(&base_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut out = PathBuf::new();
    for _ in common..base_parts.len() {
        out.push("..");
    }
    for part in &path_parts[common..] {
        out.push(part.as_os_str());
    }
    Some(out)
}
