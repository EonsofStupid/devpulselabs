//! `cargo xtask ai hook <event> --host claude|cursor|codex`: the one entry
//! point for every hook of every host. Each host runs the built program
//! directly (`fresh.rs`). It reads the host's JSON on stdin and writes the
//! host's output shape: plain text for Claude, JSON for Cursor and for
//! Codex. Each event is recorded in the ledgers, and each chat is saved, by
//! code alone.

use super::chat;
use super::guard::{self, Verdict};
use super::ledger::{Event, Ledger, Link};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How many transcript entries the start feed reads, and how much of their
/// text it keeps.
const TAIL_ENTRIES: usize = 500;
const TAIL_CHARS: usize = 12_000;

/// The coding AIs whose hooks this answers. Claude Code's terminal and its
/// VS Code extension are one host: they load the same plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Host {
    Claude,
    Cursor,
    Codex,
}

impl Host {
    pub(super) const ALL: [Self; 3] = [Self::Claude, Self::Cursor, Self::Codex];

    fn parse(name: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|host| host.id() == name)
            .ok_or_else(|| format!("hook: unknown host \"{name}\" (claude, cursor or codex)"))
    }

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Cursor => "cursor",
            Self::Codex => "codex",
        }
    }

    /// The file this host reads its hooks from, from the repo root.
    /// `cargo xtask ai sync` writes it (`sync.rs`).
    pub(super) fn hook_file(self) -> &'static str {
        match self {
            Self::Claude => ".ai/hooks/hooks.json",
            Self::Cursor => ".cursor/hooks.json",
            Self::Codex => ".codex/hooks.json",
        }
    }

    /// Each hook this host runs, under the host's own event names.
    pub(super) fn hooks(self) -> &'static [HostHook] {
        match self {
            Self::Claude => CLAUDE_HOOKS,
            Self::Cursor => CURSOR_HOOKS,
            Self::Codex => CODEX_HOOKS,
        }
    }
}

/// A hook with no matcher and no limits.
const fn at(event: &'static str, hook: &'static str) -> HostHook {
    HostHook {
        event,
        hook,
        matcher: None,
        timeout: None,
        loop_limit: None,
    }
}

const CLAUDE_HOOKS: &[HostHook] = &[
    HostHook {
        timeout: Some(300),
        ..at("SessionStart", "session-start")
    },
    HostHook {
        timeout: Some(60),
        ..at("PreCompact", "pre-compact")
    },
    HostHook {
        timeout: Some(30),
        ..at("SessionEnd", "session-end")
    },
    HostHook {
        timeout: Some(30),
        ..at("SubagentStop", "subagent-stop")
    },
    HostHook {
        matcher: Some("Edit|Write|MultiEdit|NotebookEdit|Bash|PowerShell"),
        timeout: Some(60),
        ..at("PreToolUse", "pre-tool-use")
    },
];

const CURSOR_HOOKS: &[HostHook] = &[
    at("sessionStart", "session-start"),
    at("preCompact", "pre-compact"),
    HostHook {
        loop_limit: Some(1),
        ..at("stop", "stop")
    },
    at("sessionEnd", "session-end"),
    at("subagentStop", "subagent-stop"),
    at("preToolUse", "pre-tool-use"),
];

/// The events a live `codex exec` sent on 2026-12-14. Each one starts
/// Windows PowerShell first (460-650 ms, Codex's cost).
const CODEX_HOOKS: &[HostHook] = &[
    HostHook {
        matcher: Some("startup|resume|clear|compact"),
        timeout: Some(300),
        ..at("SessionStart", "session-start")
    },
    HostHook {
        timeout: Some(60),
        ..at("PreCompact", "pre-compact")
    },
    HostHook {
        timeout: Some(60),
        ..at("Stop", "stop")
    },
    HostHook {
        timeout: Some(60),
        ..at("PreToolUse", "pre-tool-use")
    },
];

/// One hook a host runs: the host's event name, the `ai hook` event that
/// answers it, and the host's limits for it.
#[derive(Debug, Clone, Copy)]
pub(super) struct HostHook {
    pub(super) event: &'static str,
    pub(super) hook: &'static str,
    pub(super) matcher: Option<&'static str>,
    pub(super) timeout: Option<u32>,
    pub(super) loop_limit: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hook {
    SessionStart,
    PreCompact,
    /// Cursor's end of a turn: the journal reminder. Claude saves at
    /// SessionEnd instead.
    Stop,
    SessionEnd,
    SubagentStop,
}

impl Hook {
    fn parse(name: &str) -> Result<Self, String> {
        match name {
            "session-start" => Ok(Self::SessionStart),
            "pre-compact" => Ok(Self::PreCompact),
            "stop" => Ok(Self::Stop),
            "session-end" => Ok(Self::SessionEnd),
            "subagent-stop" => Ok(Self::SubagentStop),
            other => Err(format!(
                "hook: unknown event \"{other}\" (session-start, pre-compact, stop, session-end, subagent-stop, pre-tool-use)"
            )),
        }
    }
}

/// The fields both hosts send, read by their known names. Claude Code sends
/// `session_id`; Cursor sends `conversation_id` too, and `subagent_type`
/// where Claude sends `agent_type`.
#[derive(Debug, Default, PartialEq)]
struct Input {
    session: String,
    transcript: Option<PathBuf>,
    source: String,
    trigger: String,
    reason: String,
    loop_count: u64,
    /// Codex's `stop_hook_active`: this stop follows one the hook blocked.
    stop_active: bool,
    agent: String,
    agent_transcript: Option<PathBuf>,
    status: String,
    description: String,
    context_percent: Option<f64>,
}

impl Input {
    fn parse(raw: &str) -> Result<Self, String> {
        if raw.trim().is_empty() {
            return Ok(Self::default());
        }
        let value: Value = serde_json::from_str(raw)
            .map_err(|error| format!("hook: stdin is not JSON: {error}"))?;
        let text = |keys: &[&str]| {
            keys.iter()
                .find_map(|key| value.get(key).and_then(Value::as_str))
                .unwrap_or_default()
                .to_owned()
        };
        let path = |key: &str| {
            Some(text(&[key]))
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
        };
        Ok(Self {
            session: text(&["session_id", "conversation_id"]),
            transcript: path("transcript_path"),
            source: text(&["source"]),
            trigger: text(&["trigger"]),
            reason: text(&["reason"]),
            loop_count: value.get("loop_count").and_then(Value::as_u64).unwrap_or(0),
            stop_active: value
                .get("stop_hook_active")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            agent: text(&["agent_type", "subagent_type"]),
            agent_transcript: path("agent_transcript_path"),
            status: text(&["status"]),
            description: text(&["description", "task"]),
            context_percent: value.get("context_usage_percent").and_then(Value::as_f64),
        })
    }
}

pub(super) fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let [event, flag, host] = args else {
        return Err("usage: cargo xtask ai hook <event> --host claude|cursor|codex".into());
    };
    if flag != "--host" {
        return Err(format!("hook: expected --host, found {flag}"));
    }
    let host = Host::parse(host)?;
    let mut raw = String::new();
    std::io::stdin()
        .read_to_string(&mut raw)
        .map_err(|error| format!("hook: stdin: {error}"))?;
    let forwarded: Vec<String> = ["ai", "hook"]
        .into_iter()
        .map(str::to_owned)
        .chain(args.iter().cloned())
        .collect();
    if let Some(code) = super::fresh::through_cargo_if_stale(root, &forwarded, &raw)? {
        std::process::exit(code);
    }
    if event == "pre-tool-use" {
        return pre_tool_use(root, host, &raw);
    }
    let hook = Hook::parse(event)?;
    let reply = respond(root, hook, host, &Input::parse(&raw)?, &|root: &Path| {
        crate::baseline::verify(root, false)
    })?;
    print!("{}", reply.stdout);
    match reply.failure {
        Some(failure) => Err(failure),
        None => Ok(()),
    }
}

/// The requirements guard (`guard.rs`): no decision, ask, or refuse with
/// exit code 2, in each host's shape. A decision is recorded in the ledger.
fn pre_tool_use(root: &Path, host: Host, raw: &str) -> Result<(), String> {
    let value: Value =
        serde_json::from_str(raw).map_err(|error| format!("hook: stdin is not JSON: {error}"))?;
    let mut rounds = guard::load_rounds(root);
    let mut requirements =
        fs::read_to_string(root.join("docs/requirements.md")).unwrap_or_default();
    if let Ok(entries) = fs::read_dir(root.join("docs/requirements")) {
        for entry in entries.flatten() {
            requirements.push_str(&fs::read_to_string(entry.path()).unwrap_or_default());
        }
    }
    // A round whose lines are all in the requirements now is spent.
    let spent = guard::mark_spent(&mut rounds, &requirements);
    for (path, round) in rounds.iter().filter(|(_, round)| spent.contains(&round.id)) {
        let (Some(dir), Some(file)) = (path.parent(), path.file_name().and_then(|f| f.to_str()))
        else {
            continue;
        };
        dpl_doc::save_json(dir, file, round).map_err(|error| format!("guard: {error}"))?;
    }
    let current = |path: &str| {
        let path = Path::new(path);
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            root.join(path)
        };
        fs::read_to_string(path).unwrap_or_default()
    };
    let verdict = guard::decide(&value, &rounds, &current);
    let session = ["session_id", "conversation_id"]
        .iter()
        .find_map(|key| value.get(key).and_then(Value::as_str))
        .unwrap_or_default();
    let record = |detail: String| -> Result<(), String> {
        let ledger = Ledger::open(root)?;
        let (group, milestone) = ledger.current();
        let mut event = Event::new(host.id(), session, &group, "requirements.guard");
        event.milestone = milestone;
        event.detail = detail;
        ledger.append(&event)
    };
    match verdict {
        Verdict::Pass => {
            if host == Host::Cursor {
                print!("{{}}");
            }
            Ok(())
        }
        Verdict::Proven { round } => {
            record(format!("proven round={round}"))?;
            match host {
                Host::Claude | Host::Codex => print!(
                    "{}",
                    json!({"hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "permissionDecision": "ask",
                        "permissionDecisionReason": format!(
                            "Proven by the approved requirement round {round}; the operator confirms."
                        ),
                    }})
                ),
                Host::Cursor => print!("{{}}"),
            }
            Ok(())
        }
        Verdict::Refused(reason) => {
            record(format!("refused: {reason}"))?;
            match host {
                // Codex, like Claude, refuses on exit code 2 with the reason
                // on stderr ("Command blocked by PreToolUse hook: …").
                Host::Claude | Host::Codex => eprintln!("{reason}"),
                Host::Cursor => print!(
                    "{}",
                    json!({"permission": "deny", "user_message": reason, "agent_message": reason})
                ),
            }
            std::process::exit(2)
        }
    }
}

/// What the hook prints, and a failure to report after printing it (an
/// event is still recorded when its chat could not be saved).
#[derive(Debug)]
struct Reply {
    stdout: String,
    failure: Option<String>,
}

type Baseline<'a> = &'a dyn Fn(&Path) -> Result<String, String>;

fn respond(
    root: &Path,
    hook: Hook,
    host: Host,
    input: &Input,
    baseline: Baseline,
) -> Result<Reply, String> {
    let ledger = Ledger::open(root)?;
    let (group, milestone) = ledger.current();
    let event = |name: &str| {
        let mut event = Event::new(host.id(), &input.session, &group, name);
        event.milestone.clone_from(&milestone);
        if let Some(transcript) = &input.transcript {
            event.links.push(link("transcript", transcript));
        }
        event
    };
    let mut failure = None;
    let mut save_chat = |event: &mut Event| {
        let Some(transcript) = &input.transcript else {
            return;
        };
        match chat::save(root, host.id(), &input.session, transcript) {
            Ok(saved) => event
                .links
                .push(link("chat", saved.strip_prefix(root).unwrap_or(&saved))),
            Err(error) => {
                event.detail = format!("{} chat-error={error}", event.detail)
                    .trim()
                    .to_owned();
                failure = Some(error);
            }
        }
    };
    let stdout = match hook {
        Hook::SessionStart => {
            let feed = session_start(root, host, input, &ledger, &event, baseline)?;
            match host {
                Host::Claude => feed,
                Host::Cursor => json!({
                    "env": { "DPL_AI_HOST": "cursor", "DPL_AI_SESSION": input.session },
                    "additional_context": feed,
                })
                .to_string(),
                Host::Codex => json!({
                    "continue": true,
                    "hookSpecificOutput": {
                        "hookEventName": "SessionStart",
                        "additionalContext": feed,
                    },
                })
                .to_string(),
            }
        }
        Hook::PreCompact => {
            let mut row = event("compact.pre");
            row.detail = match input.context_percent {
                Some(percent) => format!(
                    "trigger={} context={percent:.0}%",
                    or_unknown(&input.trigger)
                ),
                None => format!("trigger={}", or_unknown(&input.trigger)),
            };
            save_chat(&mut row);
            ledger.append(&row)?;
            let reminder = journal_reminder(&input.trigger, &group, &milestone);
            match host {
                Host::Claude => reminder,
                Host::Cursor => json!({ "user_message": reminder }).to_string(),
                Host::Codex => json!({ "continue": true, "systemMessage": reminder }).to_string(),
            }
        }
        Hook::Stop => {
            if host == Host::Claude {
                return Err(
                    "hook: stop is Cursor's and Codex's; Claude Code saves its chat at session-end"
                        .into(),
                );
            }
            let mut ignored = event("session.turn");
            save_chat(&mut ignored);
            let dirty = fs::read_to_string(root.join("docs/status.md"))
                .is_ok_and(|status| status_is_dirty(&status));
            let first = match host {
                Host::Codex => !input.stop_active,
                _ => input.loop_count < 1,
            };
            match (host, dirty && first) {
                (Host::Codex, true) => {
                    json!({ "decision": "block", "reason": status_reminder(host) }).to_string()
                }
                (Host::Codex, false) => String::new(),
                (_, true) => json!({ "followup_message": status_reminder(host) }).to_string(),
                (_, false) => "{}".into(),
            }
        }
        Hook::SessionEnd => {
            let mut row = event("session.ended");
            row.detail = format!("reason={}", or_unknown(&input.reason));
            save_chat(&mut row);
            ledger.append(&row)?;
            quiet(host)
        }
        Hook::SubagentStop => {
            let mut row = event("agent.handoff");
            row.actor = if input.agent.is_empty() {
                "subagent".into()
            } else {
                input.agent.clone()
            };
            row.to = "main".into();
            row.detail = format!("status={} {}", or_unknown(&input.status), input.description)
                .trim()
                .to_owned();
            if let Some(agent) = &input.agent_transcript {
                row.links.push(link("agent-transcript", agent));
            }
            ledger.append(&row)?;
            quiet(host)
        }
    };
    Ok(Reply { stdout, failure })
}

fn session_start(
    root: &Path,
    host: Host,
    input: &Input,
    ledger: &Ledger,
    event: &dyn Fn(&str) -> Event,
    baseline: Baseline,
) -> Result<String, String> {
    let mut feed = String::new();
    let mut started = event("session.reengaged");
    started.detail = format!("source={}", or_unknown(&input.source));
    if let Err(stop) = baseline(root) {
        started.detail.push_str(" baseline=blocked");
        ledger.append(&started)?;
        return Ok(format!(
            "BASELINE BLOCKED: preserve and reconcile existing work before planning or editing.\n{stop}\n"
        ));
    }

    // A session that ended without its end hook (a crash, a closed window)
    // left its chat unsaved: save the newest other session's copy now.
    if let Some((previous, transcript)) =
        ledger.newest_transcript(|row| row.host == host.id() && row.session != input.session)
    {
        if transcript.is_file() {
            if let Err(error) = chat::save(root, host.id(), &previous.session, &transcript) {
                feed.push_str(&format!(
                    "(the previous chat could not be saved: {error})\n"
                ));
            }
        }
    }
    // The tail to feed: the transcript recorded at the newest clear edge.
    let tail = ledger.newest_transcript(|row| {
        row.host == host.id() && matches!(row.event.as_str(), "compact.pre" | "session.ended")
    });
    ledger.append(&started)?;

    let (group, milestone) = ledger.current();
    feed.push_str("=== STATUS (docs/status.md): where we are. Then read docs/requirements.md (the operator's words) and docs/README.md (the doc map) ===\n");
    feed.push_str(&read_or_none(&root.join("docs/status.md")));
    feed.push_str("\n=== Adopt the skill milestone-loop. Record each step with `cargo xtask ai emit <group> <event> <milestone> [detail]` (vocabulary: .ai/ledger/README.md). The ops ledger is not the product dpl-ledger. ===\n");
    if !milestone.is_empty() {
        feed.push_str(&format!(
            "=== in progress: milestone {milestone} (group {group}) ===\n"
        ));
    }
    feed.push_str("=== last 5 commits ===\n");
    feed.push_str(&git(root, &["log", "--oneline", "-5"]));
    feed.push_str("=== working tree ===\n");
    feed.push_str(&git(root, &["status", "--short", "--branch"]));
    if let Some(journal) = newest_journal(root) {
        feed.push_str(&format!(
            "=== LATEST JOURNAL ({}): absorb it, then: cargo xtask ai emit <group> journal.absorbed <milestone> ===\n",
            journal.strip_prefix(root).unwrap_or(&journal).display()
        ));
        feed.push_str(&read_or_none(&journal));
    }
    if let (Host::Claude, Some((_, transcript))) = (host, tail) {
        if let Ok(text) = fs::read_to_string(&transcript) {
            feed.push_str(&format!(
                "\n=== PREVIOUS SESSION: text of the last {TAIL_ENTRIES} transcript entries (fed free) ===\n"
            ));
            feed.push_str(&claude_tail(&text));
            let mut reviewed = event("transcript.reviewed");
            reviewed.detail = format!("entries={TAIL_ENTRIES}");
            reviewed.links = vec![link("transcript", &transcript)];
            ledger.append(&reviewed)?;
        }
    }
    Ok(feed)
}

fn link(rel: &str, path: &Path) -> Link {
    Link {
        rel: rel.into(),
        href: path.display().to_string(),
    }
}

fn or_unknown(value: &str) -> &str {
    if value.is_empty() {
        "unknown"
    } else {
        value
    }
}

/// Claude Code and Codex read nothing from these hooks; Cursor wants JSON.
fn quiet(host: Host) -> String {
    match host {
        Host::Claude | Host::Codex => String::new(),
        Host::Cursor => "{}".into(),
    }
}

/// The end-of-turn ask while `docs/status.md` says `dirty: true`.
fn status_reminder(host: Host) -> String {
    format!(
        "docs/status.md says dirty: true. Before stopping, rewrite docs/status.md (now / known broken / next), write the journal if one is due, record it with `cargo xtask ai emit <group> journal.written <milestone> path=<journal> --host {}`, and set dirty: false.",
        host.id()
    )
}

fn journal_reminder(trigger: &str, group: &str, milestone: &str) -> String {
    let milestone = if milestone.is_empty() {
        "<milestone>"
    } else {
        milestone
    };
    format!(
        "MILESTONE-LOOP: the context is about to clear ({}). If the current milestone's journal is not on disk yet, write docs/journal/<yyyy-mm-dd>-{milestone}.md NOW (Done so far / Exact next step / Landmines / Verify commands), then: cargo xtask ai emit {group} journal.written {milestone} path=<journal>",
        or_unknown(trigger)
    )
}

/// `dirty: true` in the status page's frontmatter.
fn status_is_dirty(status: &str) -> bool {
    let mut lines = status.lines();
    if lines.next().map(str::trim) != Some("---") {
        return false;
    }
    lines
        .take_while(|line| line.trim() != "---")
        .any(|line| line.trim() == "dirty: true")
}

fn read_or_none(path: &Path) -> String {
    let mut text = fs::read_to_string(path).unwrap_or_else(|_| "(none)".into());
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

fn git(root: &Path, args: &[&str]) -> String {
    // spawn-audit: exempt(developer hook, never launched from production UI)
    match Command::new("git").current_dir(root).args(args).output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).into(),
        Ok(output) => format!(
            "(git: {})\n",
            String::from_utf8_lossy(&output.stderr).trim()
        ),
        Err(error) => format!("(git: {error})\n"),
    }
}

fn newest_journal(root: &Path) -> Option<PathBuf> {
    fs::read_dir(root.join("docs/journal"))
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .max_by_key(|path| fs::metadata(path).and_then(|meta| meta.modified()).ok())
}

/// The words of the last entries of a Claude Code transcript: what the person
/// and the AI said, without tool calls, cut to the newest characters.
fn claude_tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let words: Vec<String> = lines[lines.len().saturating_sub(TAIL_ENTRIES)..]
        .iter()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|entry| {
            matches!(
                entry.get("type").and_then(Value::as_str),
                Some("user" | "assistant")
            )
        })
        .filter_map(|entry| match entry.get("message")?.get("content")? {
            Value::String(text) => Some(text.clone()),
            Value::Array(parts) => Some(
                parts
                    .iter()
                    .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|part| part.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
            .filter(|text| !text.is_empty()),
            _ => None,
        })
        .collect();
    let joined = words.join("\n");
    let skip = joined.chars().count().saturating_sub(TAIL_CHARS);
    let mut tail: String = joined.chars().skip(skip).collect();
    tail.push('\n');
    tail
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::ledger::tests::Scratch;

    fn passing(_: &Path) -> Result<String, String> {
        Ok("baseline check passed".into())
    }

    fn input(raw: Value) -> Input {
        Input::parse(&raw.to_string()).unwrap()
    }

    fn transcript(scratch: &Scratch, name: &str, said: &str) -> PathBuf {
        let path = scratch.0.join(format!("{name}.jsonl"));
        let line =
            json!({"type":"user","message":{"content":said},"timestamp":"2026-12-03T10:00:00Z"});
        fs::write(&path, format!("{line}\n")).unwrap();
        path
    }

    #[test]
    fn both_hosts_input_shapes_read_into_one_input() {
        let claude = input(json!({
            "session_id": "s1", "transcript_path": "C:/t.jsonl", "hook_event_name": "SubagentStop",
            "agent_type": "grounder", "agent_transcript_path": "C:/a.jsonl"
        }));
        assert_eq!(claude.session, "s1");
        assert_eq!(claude.agent, "grounder");
        assert_eq!(claude.agent_transcript, Some(PathBuf::from("C:/a.jsonl")));
        let cursor = input(json!({
            "conversation_id": "c1", "transcript_path": null, "subagent_type": "executor",
            "status": "completed", "description": "build A1", "loop_count": 1,
            "context_usage_percent": 81.4
        }));
        assert_eq!(cursor.session, "c1");
        assert_eq!(cursor.transcript, None);
        assert_eq!(cursor.agent, "executor");
        assert_eq!((cursor.loop_count, cursor.context_percent), (1, Some(81.4)));
        assert_eq!(Input::parse("").unwrap(), Input::default());
        assert!(Input::parse("{not json").is_err());
    }

    #[test]
    fn session_start_feeds_status_and_the_last_tail_and_saves_a_missed_chat() {
        let scratch = Scratch::new("start");
        fs::create_dir_all(scratch.0.join("docs/journal")).unwrap();
        fs::write(
            scratch.0.join("docs/status.md"),
            "---\ndirty: false\n---\n# Status: A1 is next\n",
        )
        .unwrap();
        fs::write(
            scratch.0.join("docs/journal/2026-12-03-a1.md"),
            "Exact next step: sync\n",
        )
        .unwrap();
        let earlier = transcript(&scratch, "earlier", "The words of the earlier session");
        let ledger = Ledger::open(&scratch.0).unwrap();
        let mut ended = Event::new("claude", "earlier-session", "code", "session.ended");
        ended.links.push(link("transcript", &earlier));
        ledger.append(&ended).unwrap();

        let now = input(json!({"session_id": "now-session", "source": "startup"}));
        let reply = respond(&scratch.0, Hook::SessionStart, Host::Claude, &now, &passing).unwrap();
        let feed = reply.stdout;
        assert!(feed.contains("# Status: A1 is next"));
        assert!(feed.contains("Exact next step: sync"));
        assert!(feed.contains("The words of the earlier session"));
        assert!(feed.contains("milestone-loop"));
        assert!(reply.failure.is_none());

        let saved: Vec<_> = fs::read_dir(scratch.0.join(".ai/chat/claude"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(
            saved,
            ["2026-12-03-the-words-of-the-earlier-session-earliers.jsonl"]
        );
        let events: Vec<String> = scratch
            .lines("code")
            .iter()
            .map(|row| row["event"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(
            events,
            ["session.ended", "session.reengaged", "transcript.reviewed"]
        );
    }

    #[test]
    fn a_blocked_baseline_is_the_first_thing_the_model_reads() {
        let scratch = Scratch::new("blocked");
        let blocked =
            |_: &Path| -> Result<String, String> { Err("STOP: behind or diverged".into()) };
        for host in Host::ALL {
            let reply = respond(
                &scratch.0,
                Hook::SessionStart,
                host,
                &Input::default(),
                &blocked,
            )
            .unwrap();
            let feed = match host {
                Host::Claude => reply.stdout,
                Host::Cursor => serde_json::from_str::<Value>(&reply.stdout).unwrap()
                    ["additional_context"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
                Host::Codex => serde_json::from_str::<Value>(&reply.stdout).unwrap()
                    ["hookSpecificOutput"]["additionalContext"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
            };
            assert!(feed.starts_with("BASELINE BLOCKED"), "{host:?}");
            assert!(feed.contains("behind or diverged"));
        }
        assert!(scratch.lines("code")[0]["detail"]
            .as_str()
            .unwrap()
            .contains("baseline=blocked"));
    }

    #[test]
    fn cursor_gets_its_own_output_shapes() {
        let scratch = Scratch::new("cursor-shapes");
        let start = respond(
            &scratch.0,
            Hook::SessionStart,
            Host::Cursor,
            &input(json!({"conversation_id": "c9"})),
            &passing,
        )
        .unwrap();
        let start: Value = serde_json::from_str(&start.stdout).unwrap();
        assert_eq!(start["env"]["DPL_AI_SESSION"], "c9");
        assert!(start["additional_context"]
            .as_str()
            .unwrap()
            .contains("=== STATUS"));

        let compact = respond(
            &scratch.0,
            Hook::PreCompact,
            Host::Cursor,
            &input(json!({"trigger": "auto", "context_usage_percent": 82.0})),
            &passing,
        )
        .unwrap();
        let compact: Value = serde_json::from_str(&compact.stdout).unwrap();
        assert!(compact["user_message"]
            .as_str()
            .unwrap()
            .contains("journal"));
        let rows = scratch.lines("code");
        assert_eq!(rows.last().unwrap()["detail"], "trigger=auto context=82%");

        let end = respond(
            &scratch.0,
            Hook::SessionEnd,
            Host::Cursor,
            &Input::default(),
            &passing,
        )
        .unwrap();
        assert_eq!(end.stdout, "{}");
    }

    #[test]
    fn cursor_stop_nudges_once_while_the_status_page_is_dirty() {
        let scratch = Scratch::new("stop");
        fs::create_dir_all(scratch.0.join("docs")).unwrap();
        fs::write(
            scratch.0.join("docs/status.md"),
            "---\nupdated: x\ndirty: true\n---\nbody\n",
        )
        .unwrap();
        let first = respond(
            &scratch.0,
            Hook::Stop,
            Host::Cursor,
            &input(json!({"loop_count": 0})),
            &passing,
        )
        .unwrap();
        assert!(first.stdout.contains("followup_message"));
        let again = respond(
            &scratch.0,
            Hook::Stop,
            Host::Cursor,
            &input(json!({"loop_count": 1})),
            &passing,
        )
        .unwrap();
        assert_eq!(again.stdout, "{}");
        assert!(
            scratch.lines("overview").is_empty(),
            "a turn is not a ledger event"
        );
        assert!(respond(
            &scratch.0,
            Hook::Stop,
            Host::Claude,
            &Input::default(),
            &passing
        )
        .is_err());
    }

    #[test]
    fn codex_gets_its_own_output_shapes() {
        let scratch = Scratch::new("codex");
        fs::create_dir_all(scratch.0.join("docs")).unwrap();
        fs::write(
            scratch.0.join("docs/status.md"),
            "---\ndirty: true\n---\n# Status: A1b\n",
        )
        .unwrap();
        // The fields a live `codex exec` sent on 2026-12-14.
        let started = input(json!({
            "session_id": "019d-codex", "hook_event_name": "SessionStart", "source": "startup",
            "cwd": "D:\\projects\\devpulselabs", "model": "m", "permission_mode": "default",
            "transcript_path": null
        }));
        let reply = respond(
            &scratch.0,
            Hook::SessionStart,
            Host::Codex,
            &started,
            &passing,
        )
        .unwrap();
        let start: Value = serde_json::from_str(&reply.stdout).unwrap();
        assert_eq!(start["continue"], true);
        assert_eq!(start["hookSpecificOutput"]["hookEventName"], "SessionStart");
        assert!(start["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .contains("# Status: A1b"));

        let compact = respond(
            &scratch.0,
            Hook::PreCompact,
            Host::Codex,
            &Input::default(),
            &passing,
        )
        .unwrap();
        let compact: Value = serde_json::from_str(&compact.stdout).unwrap();
        assert!(compact["systemMessage"]
            .as_str()
            .unwrap()
            .contains("MILESTONE-LOOP"));

        let stop = |active: bool| {
            respond(
                &scratch.0,
                Hook::Stop,
                Host::Codex,
                &input(json!({"stop_hook_active": active})),
                &passing,
            )
            .unwrap()
            .stdout
        };
        let first: Value = serde_json::from_str(&stop(false)).unwrap();
        assert_eq!(first["decision"], "block");
        assert!(first["reason"].as_str().unwrap().contains("--host codex"));
        assert_eq!(stop(true), "", "a stop after a blocked one goes through");
        let ended = respond(
            &scratch.0,
            Hook::SessionEnd,
            Host::Codex,
            &Input::default(),
            &passing,
        )
        .unwrap();
        assert_eq!(ended.stdout, "");
        assert!(scratch
            .lines("overview")
            .iter()
            .any(|row| row["host"] == "codex"));
    }

    #[test]
    fn session_end_saves_the_chat_and_links_it() {
        let scratch = Scratch::new("end");
        let path = transcript(&scratch, "t", "Ship the ledger");
        let end =
            input(json!({"session_id": "abcd1234ef", "transcript_path": path, "reason": "clear"}));
        let reply = respond(&scratch.0, Hook::SessionEnd, Host::Claude, &end, &passing).unwrap();
        assert_eq!(reply.stdout, "");
        let row = &scratch.lines("code")[0];
        assert_eq!(row["event"], "session.ended");
        assert_eq!(row["detail"], "reason=clear");
        let chat = row["links"][1]["href"].as_str().unwrap().replace('\\', "/");
        assert_eq!(
            chat,
            ".ai/chat/claude/2026-12-03-ship-the-ledger-abcd1234.jsonl"
        );
    }

    #[test]
    fn a_chat_that_cannot_be_saved_is_still_recorded_and_reported() {
        let scratch = Scratch::new("end-missing");
        let end =
            input(json!({"session_id": "s", "transcript_path": scratch.0.join("gone.jsonl")}));
        let reply = respond(&scratch.0, Hook::SessionEnd, Host::Claude, &end, &passing).unwrap();
        assert!(reply.failure.is_some());
        assert!(scratch.lines("code")[0]["detail"]
            .as_str()
            .unwrap()
            .contains("chat-error="));
    }

    #[test]
    fn a_subagent_handoff_names_who_answered_whom_with_both_transcripts() {
        let scratch = Scratch::new("handoff");
        let stop = input(json!({
            "session_id": "s", "transcript_path": "C:/main.jsonl", "agent_type": "grounder",
            "agent_transcript_path": "C:/grounder.jsonl"
        }));
        respond(
            &scratch.0,
            Hook::SubagentStop,
            Host::Claude,
            &stop,
            &passing,
        )
        .unwrap();
        let row = &scratch.lines("code")[0];
        assert_eq!(
            (row["actor"].as_str(), row["to"].as_str()),
            (Some("grounder"), Some("main"))
        );
        assert_eq!(row["links"][0]["rel"], "transcript");
        assert_eq!(row["links"][1]["rel"], "agent-transcript");
    }

    #[test]
    fn hook_events_join_the_milestone_in_progress() {
        let scratch = Scratch::new("joins");
        let ledger = Ledger::open(&scratch.0).unwrap();
        let mut targeted = Event::new("claude", "s", "planning", "milestone.targeted");
        targeted.milestone = "a1".into();
        ledger.append(&targeted).unwrap();
        let reply = respond(
            &scratch.0,
            Hook::PreCompact,
            Host::Claude,
            &Input::default(),
            &passing,
        )
        .unwrap();
        assert!(reply
            .stdout
            .contains("cargo xtask ai emit planning journal.written a1"));
        let row = scratch.lines("planning").pop().unwrap();
        assert_eq!(
            (row["event"].as_str(), row["milestone"].as_str()),
            (Some("compact.pre"), Some("a1"))
        );
    }

    #[test]
    fn the_tail_keeps_only_words_and_only_the_newest_characters() {
        let mut text = String::new();
        text.push_str(
            &json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash"}]}})
                .to_string(),
        );
        text.push('\n');
        text.push_str(
            &json!({"type":"user","message":{"content":"x".repeat(TAIL_CHARS + 5)}}).to_string(),
        );
        text.push('\n');
        let tail = claude_tail(&text);
        assert_eq!(tail.chars().count(), TAIL_CHARS + 1);
        assert!(!tail.contains("Bash"));
    }

    #[test]
    fn only_frontmatter_marks_the_status_page_dirty() {
        assert!(status_is_dirty("---\ndirty: true\n---\n"));
        assert!(!status_is_dirty("---\ndirty: false\n---\ndirty: true\n"));
        assert!(!status_is_dirty("dirty: true\n"));
    }
}
