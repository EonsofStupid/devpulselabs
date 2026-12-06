//! AI data's one-time carry into the app's one AI home, `.userdata/.ai`
//! (decided 2026-12-06: the application's own data is one ring,
//! `.userdata`; the repo's `.ai/` is for developing DevPULSE, and the two
//! are never mixed).
//!
//! When a library opens, each folder of an older AI home that is not yet in
//! `.userdata/.ai` is copied across and checked byte for byte. The older
//! homes, newest first:
//! - `.usr/.ai/<name>` (R303, from 2026-11-14 to 2026-12-06);
//! - `.userdata/chat` (before R303).
//!
//! A source is only ever read and is left exactly as it was. A copy that
//! fails removes what it made, so the next open tries again from the start.

use crate::copy::{self, MoveProgress};
use crate::disk;
use crate::model::Layout;
use std::fs;
use std::path::{Path, PathBuf};

/// The folder of `.userdata` that held AI data before R303: provider
/// accounts and profiles, and the operator's roles and rooms.
const BEFORE_R303: &str = "chat";

fn present(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// The R303 home, `.usr/.ai`, beside this layout's `.userdata`.
pub(crate) fn r303_home(layout: &Layout) -> PathBuf {
    layout
        .userdata
        .parent()
        .unwrap_or(&layout.library)
        .join(".usr")
        .join(".ai")
}

/// Every `(source, name)` to carry, newest home first. A name found in a
/// newer home is never taken from an older one.
fn sources(layout: &Layout) -> Result<Vec<(PathBuf, String)>, String> {
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    let r303 = r303_home(layout);
    if r303.is_dir() {
        let entries = fs::read_dir(&r303).map_err(|e| format!("{}: {e}", r303.display()))?;
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .filter(|name| !name.ends_with(".carrying"))
            .collect();
        names.sort();
        found.extend(names.into_iter().map(|name| (r303.join(&name), name)));
    }
    let before = layout.userdata.join(BEFORE_R303);
    if before.is_dir() && !found.iter().any(|(_, name)| name == BEFORE_R303) {
        found.push((before, BEFORE_R303.to_owned()));
    }
    Ok(found)
}

pub(crate) fn carry(layout: &Layout) -> Result<(), String> {
    for (from, name) in sources(layout)? {
        let to = layout.ai.join(&name);
        if present(&to) {
            continue;
        }
        let staging = layout.ai.join(format!("{name}.carrying"));
        if present(&staging) {
            fs::remove_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
        }
        let copied = copy_tree(&from, &staging)
            .and_then(|()| fs::rename(&staging, &to).map_err(|e| format!("{}: {e}", to.display())));
        if let Err(error) = copied {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!(
                "Your AI data could not be copied into {}: {error}. Nothing was changed in {}",
                layout.ai.display(),
                from.display()
            ));
        }
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    disk::no_symlinks(to)?;
    fs::create_dir(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let progress = MoveProgress::default();
    copy::walk(from, &[], &mut |path, meta| {
        let rel = path
            .strip_prefix(from)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let target = to.join(rel);
        if meta.is_dir() {
            fs::create_dir(&target).map_err(|e| format!("{}: {e}", target.display()))
        } else {
            copy::copy_file(path, &target, &progress)?;
            copy::same_bytes(path, &target, &progress)
        }
    })
}
