//! Linux: a drive is its filesystem UUID (`/dev/disk/by-uuid`), a folder its
//! inode. Linux can't open a folder by its inode without privileges, so a
//! moved folder is found by `search` with a `Probe`.

use crate::FolderId;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const BY_UUID: &str = "/dev/disk/by-uuid";

pub(crate) fn identify(folder: &Path) -> Option<FolderId> {
    let meta = std::fs::metadata(folder).ok()?;
    let device = meta.dev();
    let volume = std::fs::read_dir(BY_UUID)
        .ok()?
        .flatten()
        .find_map(|entry| {
            // The link leads to the drive's device node.
            let node = std::fs::metadata(entry.path()).ok()?;
            (node.rdev() == device).then(|| entry.file_name().to_string_lossy().into_owned())
        })?;
    Some(FolderId {
        volume,
        file: format!("{:x}", meta.ino()),
    })
}

/// The device number of the drive with UUID `volume`, while it is attached.
pub(crate) fn device_of(volume: &str) -> Option<u64> {
    if volume.is_empty() || volume.contains('/') || volume.starts_with('.') {
        return None;
    }
    std::fs::metadata(Path::new(BY_UUID).join(volume))
        .ok()
        .map(|node| node.rdev())
}

pub(crate) fn mount_of(volume: &str) -> Option<PathBuf> {
    let device = device_of(volume)?;
    let table = std::fs::read_to_string("/proc/self/mountinfo").ok()?;
    crate::mount_in(&table, major(device), minor(device))
}

pub(crate) fn is(dir: &Path, device: Option<u64>, inode: Option<u64>) -> bool {
    let (Some(device), Some(inode)) = (device, inode) else {
        return false;
    };
    std::fs::symlink_metadata(dir)
        .is_ok_and(|meta| meta.is_dir() && meta.dev() == device && meta.ino() == inode)
}

/// glibc's split of a device number.
fn major(device: u64) -> u64 {
    ((device >> 8) & 0xfff) | ((device >> 32) & 0xffff_f000)
}

fn minor(device: u64) -> u64 {
    (device & 0xff) | ((device >> 12) & 0xffff_ff00)
}
