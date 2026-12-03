//! Cursor's pointers into `.ai/`. Cursor cannot load `.ai/` as a plugin, so
//! `cargo xtask ai sync` writes `.cursor/skills/<name>/SKILL.md` and
//! `.cursor/agents/<name>.md` from `.ai/skills/`, `.ai/agents/` and
//! `.ai/cursor.json`. Each pointer is the frontmatter plus one line naming
//! the `.ai/` file to follow. `--check`, and the `structure` phase of
//! `cargo green`, fail when a pointer drifts.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const SKILLS: &str = ".ai/skills";
const AGENTS: &str = ".ai/agents";
const CURSOR_JSON: &str = ".ai/cursor.json";
const CURSOR_SKILLS: &str = ".cursor/skills";
const CURSOR_AGENTS: &str = ".cursor/agents";

/// `.ai/cursor.json`, version 1: what only Cursor needs.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CursorChoices {
    v: u32,
    agents: BTreeMap<String, AgentChoice>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentChoice {
    model: String,
    #[serde(default)]
    readonly: bool,
}

pub(super) fn run(root: &Path, args: &[String]) -> Result<(), String> {
    match args {
        [] => write(root),
        [check] if check == "--check" => {
            let problems = problems(root)?;
            if problems.is_empty() {
                println!("ai sync: Cursor's pointers match .ai/");
                Ok(())
            } else {
                Err(report(&problems))
            }
        }
        _ => Err("usage: cargo xtask ai sync [--check]".into()),
    }
}

pub(crate) fn report(problems: &[String]) -> String {
    format!(
        "Cursor's pointers drifted from .ai/ (run `cargo xtask ai sync`):\n  {}",
        problems.join("\n  ")
    )
}

/// What `--check` finds wrong, empty when every pointer matches.
pub(crate) fn problems(root: &Path) -> Result<Vec<String>, String> {
    let expected = expected(root)?;
    let mut problems = Vec::new();
    for (path, content) in &expected {
        match fs::read_to_string(root.join(path)) {
            Err(_) => problems.push(format!("missing: {}", slash(path))),
            Ok(actual) if lf(&actual) != *content => {
                problems.push(format!("edited by hand or stale: {}", slash(path)));
            }
            Ok(_) => {}
        }
    }
    for path in generated_area(root) {
        if !expected.contains_key(&path) {
            problems.push(format!("not generated from .ai/: {}", slash(&path)));
        }
    }
    Ok(problems)
}

fn write(root: &Path) -> Result<(), String> {
    let expected = expected(root)?;
    for (path, content) in &expected {
        let target = root.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        fs::write(&target, content).map_err(|error| format!("{}: {error}", target.display()))?;
    }
    for path in generated_area(root) {
        if !expected.contains_key(&path) {
            let stale = root.join(&path);
            fs::remove_file(&stale).map_err(|error| format!("{}: {error}", stale.display()))?;
        }
    }
    remove_empty_dirs(&root.join(CURSOR_SKILLS));
    println!("ai sync: wrote {} pointers", expected.len());
    Ok(())
}

/// Every pointer that should exist, by path from the root.
fn expected(root: &Path) -> Result<BTreeMap<PathBuf, String>, String> {
    let choices_path = root.join(CURSOR_JSON);
    let choices: CursorChoices = serde_json::from_str(
        &fs::read_to_string(&choices_path)
            .map_err(|error| format!("{}: {error}", choices_path.display()))?,
    )
    .map_err(|error| format!("{CURSOR_JSON}: {error}"))?;
    if choices.v != 1 {
        return Err(format!(
            "{CURSOR_JSON}: version {} is not 1, the only version this xtask reads",
            choices.v
        ));
    }
    let mut out = BTreeMap::new();

    for dir in sorted_entries(&root.join(SKILLS))? {
        let name = file_name(&dir);
        let source = format!("{SKILLS}/{name}/SKILL.md");
        let front = frontmatter(root, &source)?;
        let content = format!(
            "---\n{}{}---\n\n{}\nThis skill lives in `{source}`. Read that file and follow it; this pointer holds nothing else.\n",
            front.block("name", &source, Some(&name))?,
            front.block("description", &source, None)?,
            marker(&source),
        );
        out.insert(
            Path::new(CURSOR_SKILLS).join(&name).join("SKILL.md"),
            content,
        );
    }

    let mut agents = Vec::new();
    for file in sorted_entries(&root.join(AGENTS))? {
        let Some(name) = file_name(&file).strip_suffix(".md").map(str::to_owned) else {
            continue;
        };
        let source = format!("{AGENTS}/{name}.md");
        let front = frontmatter(root, &source)?;
        let choice = choices.agents.get(&name).ok_or_else(|| {
            format!("{CURSOR_JSON}: no Cursor model for the agent `{name}` ({source})")
        })?;
        let readonly = if choice.readonly {
            "readonly: true\n"
        } else {
            ""
        };
        let content = format!(
            "---\n{}{}model: {}\n{readonly}---\n\n{}\nYour instructions are in `{source}`. Read that file first and follow it exactly.\n",
            front.block("name", &source, Some(&name))?,
            front.block("description", &source, None)?,
            choice.model,
            marker(&source),
        );
        out.insert(Path::new(CURSOR_AGENTS).join(format!("{name}.md")), content);
        agents.push(name);
    }
    if let Some(unknown) = choices.agents.keys().find(|name| !agents.contains(name)) {
        return Err(format!(
            "{CURSOR_JSON}: `{unknown}` is not an agent in {AGENTS}/"
        ));
    }
    Ok(out)
}

fn marker(source: &str) -> String {
    format!("<!-- Generated by `cargo xtask ai sync` from {source}. Edit that file, never this one. -->")
}

/// A file's frontmatter, as its top-level keys with their raw lines.
struct Frontmatter(Vec<(String, String)>);

impl Frontmatter {
    /// The key's lines, verbatim (a folded description keeps its folding).
    /// `expect` is the value the key must hold.
    fn block(&self, key: &str, source: &str, expect: Option<&str>) -> Result<&str, String> {
        let block = self
            .0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, block)| block.as_str())
            .ok_or_else(|| format!("{source}: the frontmatter has no `{key}`"))?;
        if let Some(expect) = expect {
            let value = block[key.len() + 1..].trim();
            if value != expect {
                return Err(format!(
                    "{source}: `{key}` is `{value}` but must be `{expect}`, the file's own name"
                ));
            }
        }
        Ok(block)
    }
}

fn frontmatter(root: &Path, source: &str) -> Result<Frontmatter, String> {
    let text =
        lf(&fs::read_to_string(root.join(source)).map_err(|error| format!("{source}: {error}"))?);
    let body = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n").map(|(front, _)| front))
        .ok_or_else(|| format!("{source}: no `---` frontmatter"))?;
    let mut keys: Vec<(String, String)> = Vec::new();
    for line in body.lines() {
        let indented = line.starts_with(' ') || line.starts_with('\t');
        match (indented, keys.last_mut(), line.split_once(':')) {
            (true, Some((_, block)), _) => {
                block.push_str(line);
                block.push('\n');
            }
            (false, _, Some((key, _))) => keys.push((key.trim().to_owned(), format!("{line}\n"))),
            _ => {
                return Err(format!(
                    "{source}: cannot read the frontmatter line `{line}`"
                ))
            }
        }
    }
    Ok(Frontmatter(keys))
}

/// Every file under the generated folders, by path from the root.
fn generated_area(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for area in [CURSOR_SKILLS, CURSOR_AGENTS] {
        collect_files(root, &root.join(area), &mut files);
    }
    files.sort();
    files
}

fn collect_files(root: &Path, dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
        if path.is_dir() {
            collect_files(root, &path, files);
        } else if let Ok(relative) = path.strip_prefix(root) {
            files.push(relative.to_path_buf());
        }
    }
}

fn remove_empty_dirs(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
        if path.is_dir() {
            remove_empty_dirs(&path);
            // Fails, harmlessly, while the folder still holds a pointer.
            let _ = fs::remove_dir(&path);
        }
    }
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    Ok(entries)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Git may check text out with CRLF; pointers are compared as LF.
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// A path with forward slashes, the same on every OS.
fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::ledger::tests::Scratch;

    fn seed(root: &Path) {
        fs::create_dir_all(root.join(SKILLS).join("milestone-loop")).unwrap();
        fs::create_dir_all(root.join(AGENTS)).unwrap();
        fs::write(
            root.join(SKILLS).join("milestone-loop/SKILL.md"),
            "---\nname: milestone-loop\ndescription: >-\n  The loop,\n  folded.\nmetadata:\n  group: planning\n---\n\n# body\n",
        )
        .unwrap();
        fs::write(
            root.join(AGENTS).join("grounder.md"),
            "---\nname: grounder\ndescription: Grounds a pass.\nmodel: fable\n---\n\nbody\n",
        )
        .unwrap();
        fs::write(
            root.join(CURSOR_JSON),
            r#"{"v":1,"agents":{"grounder":{"model":"cursor-model-x","readonly":true}}}"#,
        )
        .unwrap();
    }

    #[test]
    fn sync_writes_pointers_that_name_their_source_and_check_then_passes() {
        let scratch = Scratch::new("sync");
        seed(&scratch.0);
        assert_eq!(problems(&scratch.0).unwrap().len(), 2, "both missing");
        write(&scratch.0).unwrap();
        assert!(problems(&scratch.0).unwrap().is_empty());

        let skill = fs::read_to_string(
            scratch
                .0
                .join(CURSOR_SKILLS)
                .join("milestone-loop/SKILL.md"),
        )
        .unwrap();
        assert!(skill.starts_with(
            "---\nname: milestone-loop\ndescription: >-\n  The loop,\n  folded.\n---\n"
        ));
        assert!(skill.contains("`.ai/skills/milestone-loop/SKILL.md`"));
        assert!(!skill.contains("metadata"), "only what Cursor reads");
        let agent = fs::read_to_string(scratch.0.join(CURSOR_AGENTS).join("grounder.md")).unwrap();
        assert!(agent.contains("model: cursor-model-x\nreadonly: true\n---"));
        assert!(
            !agent.contains("model: fable"),
            "Claude's model stays in .ai/"
        );
    }

    #[test]
    fn a_hand_edited_or_stray_pointer_fails_the_check_and_sync_repairs_it() {
        let scratch = Scratch::new("sync-drift");
        seed(&scratch.0);
        write(&scratch.0).unwrap();
        let pointer = scratch.0.join(CURSOR_AGENTS).join("grounder.md");
        fs::write(&pointer, "edited by hand").unwrap();
        let stray = scratch
            .0
            .join(CURSOR_SKILLS)
            .join("session-os/references/signals.md");
        fs::create_dir_all(stray.parent().unwrap()).unwrap();
        fs::write(&stray, "old copy").unwrap();

        let found = problems(&scratch.0).unwrap();
        assert!(
            found
                .iter()
                .any(|p| p == "edited by hand or stale: .cursor/agents/grounder.md"),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|p| p
                    == "not generated from .ai/: .cursor/skills/session-os/references/signals.md"),
            "{found:?}"
        );

        write(&scratch.0).unwrap();
        assert!(problems(&scratch.0).unwrap().is_empty());
        assert!(!scratch.0.join(CURSOR_SKILLS).join("session-os").exists());
    }

    #[test]
    fn crlf_checkouts_compare_equal() {
        let scratch = Scratch::new("sync-crlf");
        seed(&scratch.0);
        write(&scratch.0).unwrap();
        let pointer = scratch.0.join(CURSOR_AGENTS).join("grounder.md");
        let crlf = fs::read_to_string(&pointer).unwrap().replace('\n', "\r\n");
        fs::write(&pointer, crlf).unwrap();
        assert!(problems(&scratch.0).unwrap().is_empty());
    }

    #[test]
    fn an_agent_without_a_cursor_model_or_a_misnamed_file_is_refused() {
        let scratch = Scratch::new("sync-refuse");
        seed(&scratch.0);
        fs::write(scratch.0.join(CURSOR_JSON), r#"{"v":1,"agents":{}}"#).unwrap();
        assert!(expected(&scratch.0)
            .unwrap_err()
            .contains("no Cursor model"));

        seed(&scratch.0);
        fs::write(
            scratch.0.join(AGENTS).join("grounder.md"),
            "---\nname: ground\ndescription: d\n---\n",
        )
        .unwrap();
        assert!(expected(&scratch.0)
            .unwrap_err()
            .contains("must be `grounder`"));

        seed(&scratch.0);
        fs::write(
            scratch.0.join(CURSOR_JSON),
            r#"{"v":1,"agents":{"grounder":{"model":"m"},"ghost":{"model":"m"}}}"#,
        )
        .unwrap();
        assert!(expected(&scratch.0)
            .unwrap_err()
            .contains("`ghost` is not an agent"));
    }
}
