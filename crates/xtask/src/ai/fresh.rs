//! Hooks at the program's speed (plan `ai-folder` §4.2c). A host runs the
//! built `target/debug/xtask` directly: about 77 ms, against about 670 ms
//! through `cargo -q xtask` (measured 2026-12-14). The program answers only
//! while it is newer than every source it was built from: the dependency
//! file cargo writes beside it, plus `Cargo.toml` and `Cargo.lock`.
//! Otherwise it hands the same input to `cargo -q xtask`, which rebuilds it
//! and answers. It is never stale, only slow once.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

/// Set on the cargo run this module starts, so that run never checks again.
const VIA_CARGO: &str = "DPL_AI_VIA_CARGO";

/// The sources a cargo dependency file lists. Its first line is make syntax,
/// `target: source source …`, where `\ ` is a space inside a path. On
/// Windows the target itself holds a drive colon (`D:\…`), so the split is
/// at the first `": "`.
fn dep_info_sources(text: &str) -> Vec<PathBuf> {
    let Some((_, sources)) = text.lines().next().and_then(|line| line.split_once(": ")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = sources.trim().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&' ') => {
                current.push(' ');
                chars.next();
            }
            ' ' => {
                if !current.is_empty() {
                    out.push(PathBuf::from(std::mem::take(&mut current)));
                }
            }
            _ => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(PathBuf::from(current));
    }
    out
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

/// Whether `exe` is older than any source it was built from. No dependency
/// file, an empty one, or a source that is gone all count as stale: cargo
/// must answer.
fn is_stale(exe: &Path, root: &Path) -> bool {
    let Some(built) = modified(exe) else {
        return true;
    };
    let Ok(text) = fs::read_to_string(exe.with_extension("d")) else {
        return true;
    };
    let sources = dep_info_sources(&text);
    if sources.is_empty() {
        return true;
    }
    sources
        .iter()
        .cloned()
        .chain([root.join("Cargo.toml"), root.join("Cargo.lock")])
        .any(|source| modified(&source).is_none_or(|changed| changed > built))
}

/// When this program is stale, and is not already cargo's run, run
/// `cargo -q xtask <args>` with the same stdin, and return its exit code
/// for the caller to exit with. Its stdout and stderr are the host's.
pub(super) fn through_cargo_if_stale(
    root: &Path,
    args: &[String],
    stdin: &str,
) -> Result<Option<i32>, String> {
    if std::env::var_os(VIA_CARGO).is_some() {
        return Ok(None);
    }
    let exe = std::env::current_exe().map_err(|error| format!("hook: this program: {error}"))?;
    if !is_stale(&exe, root) {
        return Ok(None);
    }
    // Windows cannot replace a running program, and this one is running:
    // move it aside so cargo can write the new one in its place.
    if cfg!(windows) {
        set_aside(&exe);
    }
    // spawn-audit: exempt(developer hook, never launched from production UI)
    let mut child = Command::new("cargo")
        .args(["-q", "xtask"])
        .args(args)
        .env(VIA_CARGO, "1")
        .current_dir(root)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| format!("hook: cargo: {error}"))?;
    if let Some(mut input) = child.stdin.take() {
        input
            .write_all(stdin.as_bytes())
            .map_err(|error| format!("hook: cargo's stdin: {error}"))?;
    }
    let status = child
        .wait()
        .map_err(|error| format!("hook: cargo: {error}"))?;
    Ok(Some(status.code().unwrap_or(1)))
}

/// Renames the running program to `<stem>.stale-<pid>.<ext>`, after
/// removing older set-aside copies no longer running. A failure leaves the
/// program where it is; cargo then reports why it could not write.
fn set_aside(exe: &Path) {
    let (Some(dir), Some(stem)) = (exe.parent(), exe.file_stem().and_then(|s| s.to_str())) else {
        return;
    };
    let prefix = format!("{stem}.stale-");
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                // Fails, harmlessly, while that copy still runs.
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let extension = exe
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy()))
        .unwrap_or_default();
    let aside = dir.join(format!("{prefix}{}{extension}", std::process::id()));
    // A second hook may have moved it already; cargo still writes a new one.
    let _ = fs::rename(exe, aside);
}

#[cfg(test)]
mod tests {
    use super::{dep_info_sources, is_stale};
    use crate::ai::ledger::tests::Scratch;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    #[test]
    fn a_dependency_file_lists_its_sources_with_windows_drives_and_spaces() {
        let text = "D:\\repo\\target\\debug\\xtask.exe: D:\\repo\\crates\\a.rs D:\\my\\ docs\\b.rs\n\nD:\\repo\\crates\\a.rs:\n";
        assert_eq!(
            dep_info_sources(text),
            vec![
                PathBuf::from("D:\\repo\\crates\\a.rs"),
                PathBuf::from("D:\\my docs\\b.rs")
            ]
        );
        assert_eq!(
            dep_info_sources("/r/target/debug/xtask: /r/src/main.rs /r/src/ai/hook.rs"),
            vec![
                PathBuf::from("/r/src/main.rs"),
                PathBuf::from("/r/src/ai/hook.rs")
            ]
        );
        assert!(dep_info_sources("").is_empty());
    }

    /// A scratch checkout holding a program built a minute from now, its
    /// dependency file naming one source, and the workspace's two manifests.
    fn scratch(name: &str) -> (Scratch, PathBuf, PathBuf) {
        let scratch = Scratch::new(name);
        let dir = scratch.0.clone();
        let source = dir.join("hook.rs");
        let exe = dir.join("xtask.exe");
        for file in [&source, &dir.join("Cargo.toml"), &dir.join("Cargo.lock")] {
            fs::write(file, "x").unwrap();
        }
        fs::write(&exe, "program").unwrap();
        fs::write(
            dir.join("xtask.d"),
            format!("{}: {}\n", exe.display(), source.display()),
        )
        .unwrap();
        let later = SystemTime::now() + Duration::from_secs(60);
        fs::File::options()
            .write(true)
            .open(&exe)
            .unwrap()
            .set_modified(later)
            .unwrap();
        (scratch, exe, source)
    }

    #[test]
    fn a_program_newer_than_its_sources_answers_itself() {
        let (dir, exe, _) = scratch("fresh");
        assert!(!is_stale(&exe, &dir.0));
    }

    #[test]
    fn a_newer_source_a_lost_source_or_no_dependency_file_hands_over_to_cargo() {
        let (dir, exe, source) = scratch("stale");
        let much_later = SystemTime::now() + Duration::from_secs(120);
        fs::File::options()
            .write(true)
            .open(&source)
            .unwrap()
            .set_modified(much_later)
            .unwrap();
        assert!(is_stale(&exe, &dir.0), "a source changed after the build");

        let (dir, exe, source) = scratch("lost");
        fs::remove_file(source).unwrap();
        assert!(is_stale(&exe, &dir.0), "a source the build read is gone");

        let (dir, exe, _) = scratch("nodeps");
        fs::remove_file(dir.0.join("xtask.d")).unwrap();
        assert!(is_stale(&exe, &dir.0), "no dependency file");
    }
}
