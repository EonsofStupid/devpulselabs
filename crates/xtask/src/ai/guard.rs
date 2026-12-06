//! THE REQUIREMENTS GUARD (plan `ai-folder` §4.6): `cargo xtask ai hook
//! pre-tool-use`. An edit that adds lines to `docs/requirements.md`, or to a
//! file under `docs/requirements/`, needs proof that only the operator can
//! produce: an approved approval-card round of kind `requirement`, not yet
//! used, that carries every added line word for word.
//!
//! - With proof, Claude gets **ask**, so the host's own approval click
//!   follows the card. Cursor's `preToolUse` has no ask; the guard makes no
//!   decision, and Cursor's own flow follows.
//! - Without proof, the edit is refused (exit 2) and the reason says why.
//! - A shell command that names the file may only read or commit it.
//! - An edit whose input has no path field the guard knows is refused,
//!   naming the fields it expected: a loud failure, never a silent pass.
//! - A round is spent once all its lines are in the file. The guard marks
//!   it used the next time it runs, so no second hook is needed.

use dpl_grant::fold::{FoldKind, FoldRound, FoldStage};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What the guard decided about one tool call.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    /// Not an edit of the requirements: no decision.
    Pass,
    /// Proven by the named round: the operator still clicks.
    Proven { round: String },
    /// Refused, with the reason the AI is told.
    Refused(String),
}

/// The tools that write a file, by host. Claude's names, and Cursor's.
const WRITE_TOOLS: &[&str] = &["Edit", "Write", "MultiEdit", "NotebookEdit"];
const SHELL_TOOLS: &[&str] = &["Bash", "PowerShell", "Shell"];
/// The path fields a write tool's input may carry, in the order tried.
const PATH_FIELDS: &[&str] = &["file_path", "path", "target_file", "filePath"];
/// The commands a shell may run on the requirements: read and commit only.
const SHELL_READS: &[&str] = &[
    "cat",
    "grep",
    "rg",
    "head",
    "tail",
    "wc",
    "git diff",
    "git show",
    "git log",
    "git status",
    "git add",
    "git commit",
    "git blame",
];

/// Whether a path is the requirements file or inside its future folder.
pub(super) fn is_requirements(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let path = path.trim_start_matches("./");
    path == "docs/requirements.md"
        || path.ends_with("/docs/requirements.md")
        || path.starts_with("docs/requirements/")
        || path.contains("/docs/requirements/")
}

fn text<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str)
}

/// The lines an edit adds, as `(file, lines)`. `current` reads a file's text
/// today (for a whole-file write).
fn added_lines(
    tool: &str,
    input: &Value,
    path: &str,
    current: &dyn Fn(&str) -> String,
) -> Result<Vec<String>, String> {
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .map(|line| line.trim_end().to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    };
    let minus = |new: Vec<String>, old: &[String]| -> Vec<String> {
        let mut old = old.to_vec();
        new.into_iter()
            .filter(|line| match old.iter().position(|o| o == line) {
                Some(at) => {
                    old.swap_remove(at);
                    false
                }
                None => true,
            })
            .collect()
    };
    let pair = |edit: &Value| -> Option<Vec<String>> {
        let new = text(edit, "new_string")?;
        let old = text(edit, "old_string").unwrap_or_default();
        Some(minus(lines(new), &lines(old)))
    };
    if let Some(edits) = input.get("edits").and_then(Value::as_array) {
        let mut added = Vec::new();
        for edit in edits {
            added.extend(pair(edit).ok_or("an edit in `edits` has no `new_string`")?);
        }
        return Ok(added);
    }
    if let Some(added) = pair(input) {
        return Ok(added);
    }
    for key in ["content", "contents"] {
        if let Some(new) = text(input, key) {
            return Ok(minus(lines(new), &lines(&current(path))));
        }
    }
    Err(format!(
        "{tool} on {path}: its input has none of the fields the guard reads \
         (`new_string`, `edits`, `content`, `contents`)"
    ))
}

/// Whether a shell command only reads or commits the requirements.
fn shell_reads_only(command: &str) -> bool {
    if command.contains('>') {
        return false;
    }
    command
        .split(['\n', ';', '|', '&'])
        .map(str::trim)
        .filter(|segment| is_requirements_mention(segment))
        .all(|segment| {
            let words: Vec<&str> = segment.split_whitespace().collect();
            let two = words.iter().take(2).copied().collect::<Vec<_>>().join(" ");
            let first = words.first().copied().unwrap_or_default();
            SHELL_READS.contains(&two.as_str())
                || SHELL_READS.contains(&first)
                || (first == "sed" && words.get(1) == Some(&"-n"))
        })
}

fn is_requirements_mention(text: &str) -> bool {
    let text = text.replace('\\', "/").to_ascii_lowercase();
    text.contains("docs/requirements.md") || text.contains("docs/requirements/")
}

/// The approved, unused requirement rounds, with their non-blank lines.
fn proofs(rounds: &[(PathBuf, FoldRound)]) -> Vec<(&str, Vec<String>)> {
    rounds
        .iter()
        .filter(|(_, round)| {
            round.kind == FoldKind::Requirement
                && round.stage() == FoldStage::Approved
                && !round.used
        })
        .map(|(_, round)| {
            let lines = round
                .approved_text()
                .unwrap_or_default()
                .lines()
                .map(|line| line.trim_end().to_owned())
                .filter(|line| !line.is_empty())
                .collect();
            (round.id.as_str(), lines)
        })
        .collect()
}

/// Decides one tool call. `rounds` are the `.ai/fold` rounds; `current`
/// reads a file's text today.
pub(super) fn decide(
    raw: &Value,
    rounds: &[(PathBuf, FoldRound)],
    current: &dyn Fn(&str) -> String,
) -> Verdict {
    let tool = text(raw, "tool_name").unwrap_or_default();
    let input = raw.get("tool_input").cloned().unwrap_or(Value::Null);

    if SHELL_TOOLS.contains(&tool) {
        let command = text(&input, "command").unwrap_or_default();
        if !is_requirements_mention(command) || shell_reads_only(command) {
            return Verdict::Pass;
        }
        return Verdict::Refused(format!(
            "A shell command may only read or commit docs/requirements.md \
             ({}, `sed -n`). Record a requirement with a file edit, after the \
             operator approves its exact text in the approval card \
             (fold_ask, kind \"requirement\").",
            SHELL_READS.join(", ")
        ));
    }
    if !WRITE_TOOLS.contains(&tool) && tool != "Write" {
        return Verdict::Pass;
    }
    let Some(path) = PATH_FIELDS.iter().find_map(|key| text(&input, key)) else {
        return Verdict::Refused(format!(
            "{tool}: its input names no file in any field the requirements \
             guard knows ({}). Fix the guard for this input shape \
             (crates/xtask/src/ai/guard.rs).",
            PATH_FIELDS.join(", ")
        ));
    };
    if !is_requirements(path) {
        return Verdict::Pass;
    }
    let added = match added_lines(tool, &input, path, current) {
        Ok(added) => added,
        Err(error) => return Verdict::Refused(format!("{error}. Fix the guard for this shape.")),
    };
    if added.is_empty() {
        return Verdict::Pass;
    }
    for (round, lines) in proofs(rounds) {
        if added.iter().all(|line| lines.contains(line)) {
            return Verdict::Proven {
                round: round.to_owned(),
            };
        }
    }
    let missing: Vec<&str> = added.iter().take(3).map(String::as_str).collect();
    Verdict::Refused(format!(
        "This edit adds lines to {path} that no approved, unused requirement \
         round carries. Put the exact text to the operator in the approval \
         card (fold_ask, kind \"requirement\": \"Record this as a \
         requirement?\"), and record only what they approve. Unproven: {missing:?}"
    ))
}

/// The rounds in `.ai/fold/`. A file that does not parse is skipped.
pub(super) fn load_rounds(root: &Path) -> Vec<(PathBuf, FoldRound)> {
    let Ok(entries) = std::fs::read_dir(root.join(".ai").join("fold")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            FoldRound::from_json(&text).ok().map(|round| (path, round))
        })
        .collect()
}

/// Marks spent every approved requirement round whose lines are all in the
/// requirements already. Returns the ids it marked.
pub(super) fn mark_spent(rounds: &mut [(PathBuf, FoldRound)], requirements: &str) -> Vec<String> {
    let present: Vec<&str> = requirements.lines().map(str::trim_end).collect();
    let mut marked = Vec::new();
    for (_, round) in rounds.iter_mut() {
        if round.kind != FoldKind::Requirement || round.stage() != FoldStage::Approved || round.used
        {
            continue;
        }
        let all_in = round
            .approved_text()
            .unwrap_or_default()
            .lines()
            .map(str::trim_end)
            .filter(|line| !line.is_empty())
            .all(|line| present.contains(&line));
        if all_in {
            round.used = true;
            marked.push(round.id.clone());
        }
    }
    marked
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpl_grant::fold::{FoldAsk, FoldStep};
    use serde_json::json;

    const TEXT: &str = "### R999 · 2026-12-06\n\n> the operator's words\n";

    fn round(kind: FoldKind, approve: bool) -> (PathBuf, FoldRound) {
        let mut round = FoldRound::ask(
            FoldAsk {
                id: "requirement-1-1".to_owned(),
                kind,
                host: "claude".to_owned(),
                session: String::new(),
                question: "Record this as a requirement?".to_owned(),
                choices: Vec::new(),
                example: TEXT.to_owned(),
                scopes: Vec::new(),
            },
            1,
        )
        .expect("asks");
        if approve {
            round
                .apply(
                    2,
                    FoldStep::Approve {
                        text: TEXT.to_owned(),
                        scope: None,
                    },
                )
                .expect("approves");
        }
        (PathBuf::from("r.json"), round)
    }

    fn edit(new: &str) -> Value {
        json!({"tool_name": "Edit", "tool_input": {
            "file_path": "D:\\repo\\docs\\requirements.md",
            "old_string": "### R316 · 2026-11-30",
            "new_string": format!("### R316 · 2026-11-30\n{new}"),
        }})
    }

    fn today(_: &str) -> String {
        "# Requirements\n### R316 · 2026-11-30\n".to_owned()
    }

    #[test]
    fn no_proof_is_refused_and_says_how_to_get_it() {
        let verdict = decide(&edit(TEXT), &[], &today);
        let Verdict::Refused(reason) = verdict else {
            panic!("refused: {verdict:?}")
        };
        assert!(reason.contains("kind \"requirement\""), "{reason}");
    }

    #[test]
    fn an_approved_requirement_round_proves_the_edit() {
        let rounds = [round(FoldKind::Requirement, true)];
        assert_eq!(
            decide(&edit(TEXT), &rounds, &today),
            Verdict::Proven {
                round: "requirement-1-1".to_owned()
            }
        );
        let more = edit(&format!("{TEXT}> an extra line the operator never saw\n"));
        assert!(matches!(
            decide(&more, &rounds, &today),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn unapproved_used_or_other_kinds_prove_nothing() {
        let asked = [round(FoldKind::Requirement, false)];
        assert!(matches!(
            decide(&edit(TEXT), &asked, &today),
            Verdict::Refused(_)
        ));
        let question = [round(FoldKind::Question, true)];
        assert!(matches!(
            decide(&edit(TEXT), &question, &today),
            Verdict::Refused(_)
        ));
        let mut used = [round(FoldKind::Requirement, true)];
        used[0].1.used = true;
        assert!(matches!(
            decide(&edit(TEXT), &used, &today),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn a_round_is_spent_once_its_lines_are_in_the_file() {
        let mut rounds = [round(FoldKind::Requirement, true)];
        assert!(mark_spent(&mut rounds, &today("")).is_empty());
        let after = format!("{}{TEXT}", today(""));
        assert_eq!(mark_spent(&mut rounds, &after), ["requirement-1-1"]);
        assert!(rounds[0].1.used);
        assert!(matches!(
            decide(&edit(TEXT), &rounds, &today),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn whole_file_writes_count_only_new_lines() {
        let rounds = [round(FoldKind::Requirement, true)];
        let write = json!({"tool_name": "Write", "tool_input": {
            "file_path": "docs/requirements.md",
            "content": format!("{}{TEXT}", today("")),
        }});
        assert!(matches!(
            decide(&write, &rounds, &today),
            Verdict::Proven { .. }
        ));
        let untouched = json!({"tool_name": "Write", "tool_input": {
            "file_path": "docs/requirements.md", "content": today(""),
        }});
        assert_eq!(
            decide(&untouched, &[], &today),
            Verdict::Pass,
            "nothing added"
        );
    }

    #[test]
    fn shell_reads_and_commits_pass_and_writes_are_refused() {
        let shell =
            |command: &str| json!({"tool_name": "Bash", "tool_input": {"command": command}});
        for read in [
            "grep -n R316 docs/requirements.md",
            "sed -n '1,9p' docs/requirements.md",
            "git add docs/requirements.md && git commit -m x",
            "cargo test",
        ] {
            assert_eq!(decide(&shell(read), &[], &today), Verdict::Pass, "{read}");
        }
        for write in [
            "echo x >> docs/requirements.md",
            "sed -i s/a/b/ docs/requirements.md",
            "cat x | tee docs\\requirements.md",
            "python edit.py docs/requirements/chat.md",
        ] {
            assert!(
                matches!(decide(&shell(write), &[], &today), Verdict::Refused(_)),
                "{write}"
            );
        }
    }

    #[test]
    fn cursor_shapes_are_read_and_unknown_shapes_refused_loudly() {
        let rounds = [round(FoldKind::Requirement, true)];
        let cursor = json!({"tool_name": "Write", "tool_input": {
            "path": "docs/requirements.md",
            "edits": [{"old_string": "", "new_string": TEXT}],
        }});
        assert!(matches!(
            decide(&cursor, &rounds, &today),
            Verdict::Proven { .. }
        ));
        let shell =
            json!({"tool_name": "Shell", "tool_input": {"command": "rm docs/requirements.md"}});
        assert!(matches!(
            decide(&shell, &rounds, &today),
            Verdict::Refused(_)
        ));
        let unknown =
            json!({"tool_name": "Write", "tool_input": {"target": "docs/requirements.md"}});
        let Verdict::Refused(reason) = decide(&unknown, &rounds, &today) else {
            panic!("an unknown shape is refused")
        };
        assert!(
            reason.contains("file_path, path, target_file, filePath"),
            "{reason}"
        );
        let other = json!({"tool_name": "Edit", "tool_input": {"file_path": "docs/status.md", "new_string": "x"}});
        assert_eq!(decide(&other, &[], &today), Verdict::Pass);
    }

    #[test]
    fn the_requirements_folder_is_guarded_too() {
        assert!(is_requirements("docs/requirements/chat.md"));
        assert!(is_requirements("D:\\Repo\\Docs\\Requirements.md"));
        assert!(!is_requirements("docs/requirements-old.md"));
        assert!(!is_requirements("docs/plans/requirements.md"));
    }
}
