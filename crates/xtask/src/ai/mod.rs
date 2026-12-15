//! `cargo xtask ai`: the coding AIs' hooks, their ledgers, their saved chats,
//! Cursor's pointers into `.ai/`, and each host's hook file (`.ai/README.md`).
//! Every path here is deterministic code: no AI is called, so none of it
//! costs a token.

mod chat;
mod fresh;
mod guard;
mod hook;
mod ledger;
pub(crate) mod sync;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage:
  cargo xtask ai hook <session-start|pre-compact|stop|session-end|subagent-stop|pre-tool-use> --host <claude|cursor|codex>
  cargo xtask ai emit <group> <event> <milestone> [detail…] [--host <h>] [--session <id>] [--actor <a>] [--to <a>]
  cargo xtask ai sync [--check]";

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let root = repo_root();
    match args.split_first() {
        Some((verb, rest)) if verb == "hook" => hook::run(&root, rest),
        Some((verb, rest)) if verb == "emit" => ledger::emit(&root, rest),
        Some((verb, rest)) if verb == "sync" => sync::run(&root, rest),
        _ => Err(USAGE.into()),
    }
}

/// The checkout this xtask was built from. A host may start its hooks in any
/// folder of the project, so nothing here trusts the working directory.
fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(Path::parent)
        .unwrap_or(manifest)
        .to_path_buf()
}

/// Now, as `YYYY-MM-DDTHH:MM:SSZ`.
fn utc_now() -> String {
    utc_stamp(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs()),
    )
}

/// `secs` after the epoch, as `YYYY-MM-DDTHH:MM:SSZ`.
fn utc_stamp(secs: u64) -> String {
    let (year, month, day) = super::civil_from_days((secs / 86_400) as i64);
    let rest = secs % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// A kebab id: lowercase ASCII letters, digits and single inner dashes.
fn is_kebab(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::{is_kebab, utc_stamp};

    #[test]
    fn a_stamp_is_the_calendar_time_in_utc() {
        assert_eq!(utc_stamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_stamp(1_000_000_000), "2001-09-09T01:46:40Z");
        assert_eq!(utc_stamp(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn kebab_ids_are_lowercase_words_joined_by_single_dashes() {
        for good in ["code", "image-2", "a"] {
            assert!(is_kebab(good), "{good}");
        }
        for bad in ["", "Code", "-code", "code-", "co--de", "co de", "co_de"] {
            assert!(!is_kebab(bad), "{bad}");
        }
    }
}
