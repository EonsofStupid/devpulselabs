//! Drive and folder identity, read-only (ST5c, `portable-storage.md` §4h):
//! which drive a folder is on and which folder it is, so a linked folder is
//! found again when its drive comes back on another letter or the folder
//! was renamed or moved on that drive. Nothing is ever written. The Windows
//! calls are this crate's only `unsafe` (`architecture.md` §3).

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs::Metadata;
use std::path::{Component, Path, PathBuf};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows;

/// Which folder, on which drive.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FolderId {
    /// The drive: its volume serial on Windows, its filesystem UUID on Linux.
    pub volume: String,
    /// The folder on that drive: its file ID on Windows, its inode on Linux.
    pub file: String,
}

/// The identity of `folder`, or `None` where this OS or this drive keeps no
/// lasting one (macOS for now; a Linux filesystem without a UUID).
pub fn identify(folder: &Path) -> Option<FolderId> {
    if !std::fs::metadata(folder).is_ok_and(|meta| meta.is_dir()) {
        return None;
    }
    #[cfg(windows)]
    {
        windows::identify(folder)
    }
    #[cfg(target_os = "linux")]
    {
        linux::identify(folder)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// Where the identified folder is now, opened by its identity on whichever
/// drive holds it, under any letter (Windows). `None` when it is gone, and
/// where the OS can't open a folder by its identity (there, `search` with a
/// `Probe` finds it).
pub fn find(id: &FolderId) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        windows::find(id)
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        None
    }
}

/// Where the drive `volume` is now: its drive letter's root on Windows, its
/// mount point on Linux.
pub fn mount_of(volume: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        windows::mount_of(volume)
    }
    #[cfg(target_os = "linux")]
    {
        linux::mount_of(volume)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = volume;
        None
    }
}

/// Tells whether a folder is the identified one, asking the drive about that
/// folder alone.
pub struct Probe(Kind);

enum Kind {
    #[cfg(windows)]
    Id(FolderId),
    #[cfg(target_os = "linux")]
    Inode {
        device: Option<u64>,
        inode: Option<u64>,
    },
    #[cfg(not(any(windows, target_os = "linux")))]
    Nothing,
}

impl Probe {
    pub fn new(id: &FolderId) -> Self {
        #[cfg(windows)]
        {
            Self(Kind::Id(id.clone()))
        }
        #[cfg(target_os = "linux")]
        {
            Self(Kind::Inode {
                device: linux::device_of(&id.volume),
                inode: u64::from_str_radix(&id.file, 16).ok(),
            })
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = id;
            Self(Kind::Nothing)
        }
    }

    /// A probe for one device and inode, for tests that can't rely on the
    /// machine listing its drives by UUID.
    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn inode(device: u64, inode: u64) -> Self {
        Self(Kind::Inode {
            device: Some(device),
            inode: Some(inode),
        })
    }

    pub fn is(&self, dir: &Path) -> bool {
        match &self.0 {
            #[cfg(windows)]
            Kind::Id(id) => identify(dir).as_ref() == Some(id),
            #[cfg(target_os = "linux")]
            Kind::Inode { device, inode } => linux::is(dir, *device, *inode),
            #[cfg(not(any(windows, target_os = "linux")))]
            Kind::Nothing => {
                let _ = dir;
                false
            }
        }
    }
}

/// Look for a folder that passes `test`, nearest to `start` first: `start`
/// and everything under it, then the rest of its parent, and so on up to the
/// top of its drive. Links are never followed, another drive is never
/// entered, system and trash folders are skipped, and the search gives up
/// after `budget` folders.
pub fn search(start: &Path, budget: usize, mut test: impl FnMut(&Path) -> bool) -> Option<PathBuf> {
    let drive = std::fs::metadata(start).ok().map(|meta| device(&meta))?;
    let mut seen = 0usize;
    let mut walked: Option<PathBuf> = None;
    let mut top = Some(start.to_path_buf());
    while let Some(dir) = top {
        if std::fs::metadata(&dir).map(|meta| device(&meta)).ok() != Some(drive) {
            break;
        }
        let mut queue = VecDeque::from([dir.clone()]);
        while let Some(here) = queue.pop_front() {
            if walked.as_deref() == Some(here.as_path()) {
                continue;
            }
            if seen == budget {
                return None;
            }
            seen += 1;
            if test(&here) {
                return Some(here);
            }
            let Ok(entries) = std::fs::read_dir(&here) else {
                continue;
            };
            let mut below: Vec<PathBuf> = entries
                .flatten()
                .filter(|entry| !skipped(&entry.file_name()))
                .filter(|entry| {
                    entry
                        .metadata()
                        .is_ok_and(|meta| plain_dir(&meta) && device(&meta) == drive)
                })
                .map(|entry| entry.path())
                .collect();
            below.sort();
            queue.extend(below);
        }
        walked = Some(dir.clone());
        top = dir.parent().map(Path::to_path_buf);
    }
    None
}

/// Whether `path` sits in a trash or system folder. A folder deleted to the
/// Recycle Bin keeps its identity there, so it must never be taken back.
pub fn in_trash(path: &Path) -> bool {
    let names: Vec<String> = path
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy().to_ascii_lowercase()),
            _ => None,
        })
        .collect();
    names.iter().any(|name| skipped(OsStr::new(name)))
        || names
            .windows(3)
            .any(|three| three == [".local", "share", "trash"])
}

/// A mount point as the kernel writes it in its mount tables, with its
/// `\040`-style escapes for spaces, tabs and backslashes decoded.
pub fn mount_path(field: &str) -> PathBuf {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let octal = bytes
            .get(i + 1..i + 4)
            .filter(|digits| bytes[i] == b'\\' && digits.iter().all(|d| (b'0'..=b'7').contains(d)))
            .and_then(|digits| {
                let value = digits
                    .iter()
                    .fold(0u32, |value, digit| value * 8 + u32::from(digit - b'0'));
                u8::try_from(value).ok()
            });
        match octal {
            Some(byte) => {
                out.push(byte);
                i += 4;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        std::ffi::OsString::from_vec(out).into()
    }
    #[cfg(not(unix))]
    {
        String::from_utf8_lossy(&out).into_owned().into()
    }
}

/// The mount point of the whole filesystem on device `major:minor`, from a
/// Linux `mountinfo` table: a bind mount of one of its folders is passed
/// over, and of several whole mounts the shallowest wins.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn mount_in(table: &str, major: u64, minor: u64) -> Option<PathBuf> {
    let wanted = format!("{major}:{minor}");
    table
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace().skip(2);
            let (device, root, mount) = (fields.next()?, fields.next()?, fields.next()?);
            (device == wanted).then(|| (root == "/", mount_path(mount)))
        })
        .max_by_key(|(whole, mount)| (*whole, std::cmp::Reverse(mount.components().count())))
        .map(|(_, mount)| mount)
}

/// System and trash folders, by name: never searched.
fn skipped(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    name.starts_with('$')
        || name.starts_with(".trash")
        || name == "system volume information"
        || name == "lost+found"
}

/// A folder that is not a link (a junction counts as one on Windows).
fn plain_dir(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT: symlinks, junctions and folders
        // that mount another drive.
        meta.is_dir() && meta.file_attributes() & 0x400 == 0
    }
    #[cfg(not(windows))]
    {
        meta.is_dir() && !meta.file_type().is_symlink()
    }
}

/// The drive a file is on, as far as the search cares: another device on
/// Unix; on Windows another drive is only reached through a reparse point,
/// which `plain_dir` already refuses.
fn device(meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.dev()
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}
