//! What `cargo xtask ai sync` writes from `.ai/` and from the hosts' table
//! (`hook.rs`):
//! - Cursor's pointers. Cursor cannot load `.ai/` as a plugin, so `sync`
//!   writes `.cursor/skills/<name>/SKILL.md` and `.cursor/agents/<name>.md`
//!   from `.ai/skills/`, `.ai/agents/` and `.ai/cursor.json`. Each pointer is
//!   the frontmatter plus one line naming the `.ai/` file to follow.
//! - Each host's hook file: `.ai/hooks/hooks.json` (Claude Code),
//!   `.cursor/hooks.json` and `.codex/hooks.json` (plan `ai-folder` §4.2c).
//!
//! `--check`, and the `structure` phase of `cargo green`, fail when any of
//! them drifts.

use super::hook::{Host, HostHook};
use serde::Deserialize;
use serde_json::{json, Map, Value};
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
                println!("ai sync: Cursor's pointers and every host's hooks match .ai/");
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
        "Cursor's pointers or a host's hook file drifted from .ai/ (run `cargo xtask ai sync`):\n  {}",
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
    println!(
        "ai sync: wrote {} files (Cursor's pointers and {} hook files)",
        expected.len(),
        Host::ALL.len()
    );
    Ok(())
}

/// The permission card (`dpl-dev-fold`, plan §4.5b) answers Claude Code's
/// permission prompts. It stays on cargo: a prompt is rare, and the card
/// must never be stale.
const PERMISSION_CARD: &str = "cargo -q run -q -p dpl-dev-fold -- permission";

/// Each host's hook file, as `sync` writes it.
fn hook_files() -> Result<BTreeMap<PathBuf, String>, String> {
    Host::ALL
        .into_iter()
        .map(|host| {
            let mut grouped: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
            for hook in host.hooks() {
                grouped.entry(hook.event).or_default().push(entry(host, hook));
            }
            let mut events: Map<String, Value> = grouped
                .into_iter()
                .map(|(event, hooks)| (event.to_owned(), Value::Array(hooks)))
                .collect();
            let mut file = match host {
                Host::Claude => {
                    events.insert(
                        "PermissionRequest".into(),
                        json!([{ "hooks": [{
                            "type": "command",
                            "command": PERMISSION_CARD,
                            "timeout": 1800,
                        }]}]),
                    );
                    json!({ "hooks": events })
                }
                Host::Cursor => json!({ "version": 1, "hooks": events }),
                Host::Codex => json!({
                    "description": "DevPULSE Labs: the milestone loop's hooks, generated by `cargo xtask ai sync` from crates/xtask/src/ai/hook.rs. Edit that table, never this file.",
                    "hooks": events,
                }),
            };
            // Some dependencies switch on serde_json's `preserve_order`; the
            // written order must not depend on which of them are linked.
            file.sort_all_objects();
            let text = serde_json::to_string_pretty(&file)
                .map_err(|error| format!("{}: {error}", host.hook_file()))?;
            Ok((PathBuf::from(host.hook_file()), text + "\n"))
        })
        .collect()
}

/// One hook, in its host's shape.
fn entry(host: Host, hook: &HostHook) -> Value {
    let id = host.id();
    let mut handler = Map::new();
    match host {
        Host::Claude => {
            handler.insert("type".into(), "command".into());
            handler.insert(
                "command".into(),
                bash_command("${CLAUDE_PROJECT_DIR:-.}", hook.hook, id).into(),
            );
        }
        Host::Cursor => {
            handler.insert("command".into(), direct_command(hook.hook, id).into());
        }
        Host::Codex => {
            handler.insert("type".into(), "command".into());
            handler.insert("command".into(), bash_command(".", hook.hook, id).into());
            handler.insert(
                "commandWindows".into(),
                powershell_command(hook.hook, id).into(),
            );
        }
    }
    if let Some(timeout) = hook.timeout {
        handler.insert("timeout".into(), timeout.into());
    }
    if let Some(limit) = hook.loop_limit {
        handler.insert("loop_limit".into(), limit.into());
    }
    match host {
        // Cursor's entry is the handler itself.
        Host::Cursor => Value::Object(handler),
        Host::Claude | Host::Codex => {
            let mut group = Map::new();
            if let Some(matcher) = hook.matcher {
                group.insert("matcher".into(), matcher.into());
            }
            group.insert("hooks".into(), json!([handler]));
            Value::Object(group)
        }
    }
}

/// A POSIX shell line (Claude Code's Git Bash, measured 2026-12-14; Codex
/// on Linux): the built program, or cargo while it is missing.
fn bash_command(root: &str, hook: &str, host: &str) -> String {
    format!(
        "x=\"{root}/target/debug/xtask\"; {{ [ -x \"$x\" ] || [ -x \"$x.exe\" ]; }} && exec \"$x\" ai hook {hook} --host {host} || exec cargo -q xtask ai hook {hook} --host {host}"
    )
}

/// The program's plain path, which bash and PowerShell both run (Cursor,
/// whose shell is not measured).
fn direct_command(hook: &str, host: &str) -> String {
    format!("target/debug/xtask ai hook {hook} --host {host}")
}

/// Windows PowerShell 5.1 (Codex on Windows, measured 2026-12-14). The exit
/// code is passed on, so the guard's 2 still refuses.
fn powershell_command(hook: &str, host: &str) -> String {
    format!(
        "if (Test-Path target/debug/xtask.exe) {{ target/debug/xtask.exe ai hook {hook} --host {host} }} else {{ cargo -q xtask ai hook {hook} --host {host} }}; exit $LASTEXITCODE"
    )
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
    out.extend(hook_files()?);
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
    fn hook_files_have_sorted_keys_whatever_the_dependencies_switch_on() {
        for (path, text) in hook_files().unwrap() {
            let mut sorted: Value = serde_json::from_str(&text).unwrap();
            sorted.sort_all_objects();
            let sorted = serde_json::to_string_pretty(&sorted).unwrap() + "\n";
            assert_eq!(text, sorted, "{}", path.display());
        }
    }

    #[test]
    fn sync_writes_pointers_that_name_their_source_and_check_then_passes() {
        let scratch = Scratch::new("sync");
        seed(&scratch.0);
        assert_eq!(
            problems(&scratch.0).unwrap().len(),
            2 + Host::ALL.len(),
            "both pointers and every host's hook file missing"
        );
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

    #[test]
    fn every_host_gets_its_own_hook_file_calling_the_built_program() {
        let scratch = Scratch::new("sync-hooks");
        seed(&scratch.0);
        write(&scratch.0).unwrap();
        let read = |host: Host| -> Value {
            serde_json::from_str(&fs::read_to_string(scratch.0.join(host.hook_file())).unwrap())
                .unwrap()
        };

        let claude = read(Host::Claude);
        let start = &claude["hooks"]["SessionStart"][0]["hooks"][0];
        let command = start["command"].as_str().unwrap();
        assert!(command.contains("\"${CLAUDE_PROJECT_DIR:-.}/target/debug/xtask\""));
        assert!(command.contains("exec \"$x\" ai hook session-start --host claude"));
        assert!(command.ends_with("|| exec cargo -q xtask ai hook session-start --host claude"));
        assert_eq!(start["timeout"], 300);
        assert_eq!(
            claude["hooks"]["PreToolUse"][0]["matcher"],
            "Edit|Write|MultiEdit|NotebookEdit|Bash|PowerShell"
        );
        assert_eq!(
            claude["hooks"]["PermissionRequest"][0]["hooks"][0]["command"],
            PERMISSION_CARD
        );

        let cursor = read(Host::Cursor);
        assert_eq!(cursor["version"], 1);
        assert_eq!(
            cursor["hooks"]["preToolUse"][0]["command"],
            "target/debug/xtask ai hook pre-tool-use --host cursor"
        );
        assert_eq!(cursor["hooks"]["stop"][0]["loop_limit"], 1);

        let codex = read(Host::Codex);
        let tool = &codex["hooks"]["PreToolUse"][0]["hooks"][0];
        assert!(tool["command"].as_str().unwrap().contains("--host codex"));
        let windows = tool["commandWindows"].as_str().unwrap();
        assert!(windows.starts_with("if (Test-Path target/debug/xtask.exe)"));
        assert!(
            windows.ends_with("; exit $LASTEXITCODE"),
            "a refusal's 2 survives"
        );
        assert_eq!(
            codex["hooks"]["SessionStart"][0]["matcher"],
            "startup|resume|clear|compact"
        );

        fs::write(scratch.0.join(Host::Codex.hook_file()), "{}\n").unwrap();
        assert_eq!(
            problems(&scratch.0).unwrap(),
            vec!["edited by hand or stale: .codex/hooks.json".to_owned()]
        );
    }
}
