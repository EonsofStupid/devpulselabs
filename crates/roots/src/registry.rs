//! This computer's libraries (M8, `organize-code-and-data.md` §4.4):
//! `libraries.json` in the machine-local state folder lists every library
//! this computer opened outside a seam, and which was last. A program
//! folder with no `roots.toml` opens the last one, as linked. The list never
//! travels with a library and holds no secrets.

use crate::model::{self, AccountId, Config, LibraryId, Mode, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The list's file name, in `machine::state_home()`.
pub(crate) const FILE: &str = "libraries.json";

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct List {
    v: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last: Option<LibraryId>,
    #[serde(default)]
    libraries: Vec<Known>,
}

/// One library this computer has opened, where it was last seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Known {
    id: LibraryId,
    label: String,
    #[serde(default)]
    account: AccountId,
    path: PathBuf,
}

fn read(file: &Path) -> Result<Option<List>, String> {
    let raw = match std::fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", file.display())),
        Ok(raw) => raw,
    };
    let list: List = serde_json::from_str(&raw).map_err(|e| {
        format!(
            "This computer's list of libraries can't be read ({}: {e})",
            file.display()
        )
    })?;
    model::version(list.v, FILE)?;
    Ok(Some(list))
}

/// The library this computer opened last, as a linked configuration, or
/// `None` when it has opened none.
pub(crate) fn last(file: &Path) -> Result<Option<Config>, String> {
    let Some(list) = read(file)? else {
        return Ok(None);
    };
    let Some(id) = list.last else {
        return Ok(None);
    };
    let known = list
        .libraries
        .into_iter()
        .find(|known| known.id == id)
        .ok_or_else(|| {
            format!(
                "{}: the last library, {}, is not on the list",
                file.display(),
                id.as_str()
            )
        })?;
    if !known.path.is_absolute() {
        return Err(format!(
            "{}: '{}' is recorded at a path that is not absolute",
            file.display(),
            known.label
        ));
    }
    let config = Config {
        v: SCHEMA_VERSION,
        mode: Mode::Linked,
        id: known.id,
        label: known.label,
        account: known.account,
        last_path: Some(known.path),
    };
    config.validate()?;
    Ok(Some(config))
}

/// Put the library `config` names, open at `library`, on this computer's
/// list (or update it there) and make it the last. Returns whether the file
/// changed; an unchanged list is not rewritten.
pub(crate) fn record(file: &Path, config: &Config, library: &Path) -> Result<bool, String> {
    if !library.is_absolute() {
        return Err(format!(
            "{} is not an absolute path, so it can't go on this computer's list",
            library.display()
        ));
    }
    let mut list = read(file)?.unwrap_or(List {
        v: SCHEMA_VERSION,
        last: None,
        libraries: Vec::new(),
    });
    let known = Known {
        id: config.id.clone(),
        label: config.label.clone(),
        account: config.account.clone(),
        path: library.to_path_buf(),
    };
    let already_last = list.last.as_ref() == Some(&known.id);
    match list.libraries.iter_mut().find(|entry| entry.id == known.id) {
        Some(entry) if *entry == known && already_last => return Ok(false),
        Some(entry) => *entry = known.clone(),
        None => list.libraries.push(known.clone()),
    }
    list.last = Some(known.id);
    write(file, &list)?;
    Ok(true)
}

/// The whole list, staged beside the file and renamed over it, so a failure
/// leaves the old list as it was.
fn write(file: &Path, list: &List) -> Result<(), String> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let mut json = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    json.push('\n');
    let staged = file.with_file_name(format!("{FILE}.tmp"));
    std::fs::write(&staged, json).map_err(|e| format!("{}: {e}", staged.display()))?;
    std::fs::rename(&staged, file).map_err(|e| {
        let _ = std::fs::remove_file(&staged);
        format!("Could not update {}: {e}", file.display())
    })
}
