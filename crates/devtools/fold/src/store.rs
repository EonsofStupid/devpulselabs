//! Where rounds live: `.ai/fold/<id>.json` in the checkout that asked,
//! ignored by git. Written through `dpl-doc`'s one crash-safe writer.

use dpl_grant::fold::{FoldKind, FoldRound};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The checkout: the host's project folder when it names one, else the
/// current folder, walked up to the folder that holds `.ai/`.
pub(crate) fn repo_root() -> Result<PathBuf, String> {
    let start = ["CLAUDE_PROJECT_DIR", "CURSOR_PROJECT_DIR"]
        .iter()
        .find_map(std::env::var_os)
        .map(PathBuf::from)
        .map_or_else(
            || std::env::current_dir().map_err(|error| format!("current folder: {error}")),
            Ok,
        )?;
    find_root(&start)
}

pub(crate) fn find_root(start: &Path) -> Result<PathBuf, String> {
    start
        .ancestors()
        .find(|dir| dir.join(".ai/.claude-plugin/plugin.json").is_file())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            format!(
                "no `.ai/` at or above {}: run from the DevPULSE checkout",
                start.display()
            )
        })
}

pub(crate) fn folder(root: &Path) -> PathBuf {
    root.join(".ai").join("fold")
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

pub(crate) const fn kind_name(kind: FoldKind) -> &'static str {
    match kind {
        FoldKind::Question => "question",
        FoldKind::Requirement => "requirement",
        FoldKind::Permission => "permission",
        FoldKind::Choices => "choices",
    }
}

/// A new round's id: its kind, the time and this process, so two hooks
/// asking at once never share a file.
pub(crate) fn new_id(kind: FoldKind) -> String {
    format!("{}-{}-{}", kind_name(kind), now_ms(), std::process::id())
}

/// A round id names a file, so it is held to lower-case letters, digits and
/// dashes before it is ever joined to a path.
pub(crate) fn path_of(root: &Path, id: &str) -> Result<PathBuf, String> {
    let safe = !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !safe {
        return Err(format!("`{id}` is not a round id"));
    }
    Ok(folder(root).join(format!("{id}.json")))
}

pub(crate) fn load(path: &Path) -> Result<FoldRound, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    FoldRound::from_json(&text).map_err(|error| format!("{}: {error}", path.display()))
}

pub(crate) fn save(path: &Path, round: &FoldRound) -> Result<(), String> {
    let (Some(dir), Some(file)) = (path.parent(), path.file_name().and_then(|f| f.to_str())) else {
        return Err(format!("{}: not a round file", path.display()));
    };
    dpl_doc::save_json(dir, file, round).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
pub(crate) mod scratch {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A disposable checkout with an `.ai/` marker, removed when dropped.
    pub(crate) struct Scratch(PathBuf);

    impl Scratch {
        pub(crate) fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "dpl-dev-fold-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let plugin = root.join(".ai/.claude-plugin");
            std::fs::create_dir_all(&plugin).expect("scratch");
            std::fs::write(plugin.join("plugin.json"), "{}").expect("marker");
            Self(root)
        }

        pub(crate) fn root(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpl_grant::fold::FoldAsk;

    #[test]
    fn the_root_is_found_from_below_and_ids_stay_file_safe() {
        let scratch = scratch::Scratch::new();
        let deep = scratch.root().join("crates/app/src");
        std::fs::create_dir_all(&deep).expect("deep");
        assert_eq!(find_root(&deep).expect("found"), scratch.root());
        assert!(path_of(scratch.root(), "question-1-2").is_ok());
        assert!(path_of(scratch.root(), "../escape").is_err());
        assert!(path_of(scratch.root(), "A").is_err());
        assert!(path_of(scratch.root(), "").is_err());
        assert!(new_id(FoldKind::Permission).starts_with("permission-"));
    }

    #[test]
    fn a_round_saves_and_loads_through_the_one_writer() {
        let scratch = scratch::Scratch::new();
        let round = FoldRound::ask(
            FoldAsk {
                pictures: Vec::new(),
                id: "question-1-1".to_owned(),
                kind: FoldKind::Question,
                host: "claude".to_owned(),
                session: String::new(),
                question: "Right?".to_owned(),
                choices: Vec::new(),
                example: "v1".to_owned(),
                scopes: Vec::new(),
                questions: Vec::new(),
            },
            1,
        )
        .expect("asks");
        let path = path_of(scratch.root(), &round.id).expect("path");
        save(&path, &round).expect("saves");
        let text = std::fs::read_to_string(&path).expect("written");
        assert!(text.ends_with("}\n"), "pretty JSON with a final LF");
        assert_eq!(load(&path).expect("loads"), round);
    }
}
