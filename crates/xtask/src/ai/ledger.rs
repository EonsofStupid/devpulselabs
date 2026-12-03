//! The coding AIs' ops ledger (`.ai/ledger/README.md`). One event shape,
//! `dpl.ai-event/1`, is written in full to `.ai/ledger/<group>.jsonl` and as
//! one summary line to `.ai/ledger/overview.jsonl`. The groups are data
//! (`.ai/ledger/groups.json`): a new group is a line there, never code. This
//! is not the product's `dpl-ledger`.

use super::{is_kebab, utc_now};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const LEDGER_DIR: &str = ".ai/ledger";
const OVERVIEW: &str = "overview";
const SUMMARY_CHARS: usize = 120;

/// `.ai/ledger/groups.json`, version 1.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Groups {
    v: u32,
    /// Where an event goes when no milestone is in progress.
    default: String,
    groups: Vec<Group>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    id: String,
    /// The label a ledger view shows for the group.
    title: String,
}

impl Groups {
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let groups: Self =
            serde_json::from_str(text).map_err(|error| format!("groups.json: {error}"))?;
        if groups.v != 1 {
            return Err(format!(
                "groups.json: version {} is not 1, the only version this xtask reads",
                groups.v
            ));
        }
        let mut seen = HashSet::new();
        for group in &groups.groups {
            if !is_kebab(&group.id) {
                return Err(format!("groups.json: \"{}\" is not a kebab id", group.id));
            }
            if group.id == OVERVIEW {
                return Err(format!(
                    "groups.json: \"{OVERVIEW}\" names the overview ledger, not a group"
                ));
            }
            if group.title.trim().is_empty() {
                return Err(format!("groups.json: \"{}\" has no title", group.id));
            }
            if !seen.insert(group.id.as_str()) {
                return Err(format!("groups.json: \"{}\" is listed twice", group.id));
            }
        }
        if !seen.contains(groups.default.as_str()) {
            return Err(format!(
                "groups.json: the default \"{}\" is not one of the groups",
                groups.default
            ));
        }
        Ok(groups)
    }

    fn has(&self, id: &str) -> bool {
        self.groups.iter().any(|group| group.id == id)
    }
}

/// A file, PR or transcript an event points at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Link {
    pub(super) rel: String,
    pub(super) href: String,
}

/// `dpl.ai-event/1`: one thing a coding AI did, written in full to its
/// group's ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Event {
    pub(super) v: u32,
    /// Unique per event; the overview line carries it back to this row.
    pub(super) id: String,
    pub(super) ts: String,
    /// `claude` or `cursor`.
    pub(super) host: String,
    pub(super) session: String,
    /// Who acted: `main`, or a named subagent.
    pub(super) actor: String,
    /// Which AI it was addressed to, for AI-to-AI exchanges; empty otherwise.
    pub(super) to: String,
    pub(super) group: String,
    /// `domain.type`, from the vocabulary in `.ai/ledger/README.md`.
    pub(super) event: String,
    pub(super) milestone: String,
    pub(super) detail: String,
    pub(super) links: Vec<Link>,
}

impl Event {
    pub(super) fn new(host: &str, session: &str, group: &str, event: &str) -> Self {
        Self {
            v: 1,
            id: new_id(),
            ts: utc_now(),
            host: host.to_owned(),
            session: session.to_owned(),
            actor: "main".into(),
            to: String::new(),
            group: group.to_owned(),
            event: event.to_owned(),
            milestone: String::new(),
            detail: String::new(),
            links: Vec::new(),
        }
    }

    pub(super) fn link(&self, rel: &str) -> Option<&str> {
        self.links
            .iter()
            .find(|link| link.rel == rel)
            .map(|link| link.href.as_str())
    }
}

/// One line of `overview.jsonl`: the event without its links, and with its
/// detail cut to a summary. `id` finds the full row in `<group>.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct OverviewRow {
    pub(super) v: u32,
    pub(super) id: String,
    pub(super) ts: String,
    pub(super) host: String,
    pub(super) session: String,
    pub(super) actor: String,
    pub(super) to: String,
    pub(super) group: String,
    pub(super) event: String,
    pub(super) milestone: String,
    pub(super) summary: String,
}

impl OverviewRow {
    fn of(event: &Event) -> Self {
        let mut summary: String = event.detail.chars().take(SUMMARY_CHARS).collect();
        if event.detail.chars().count() > SUMMARY_CHARS {
            summary.push('…');
        }
        Self {
            v: event.v,
            id: event.id.clone(),
            ts: event.ts.clone(),
            host: event.host.clone(),
            session: event.session.clone(),
            actor: event.actor.clone(),
            to: event.to.clone(),
            group: event.group.clone(),
            event: event.event.clone(),
            milestone: event.milestone.clone(),
            summary,
        }
    }
}

/// Unique across processes and within one: time, process id and a counter.
fn new_id() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!(
        "{nanos:x}-{:x}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// The ledgers of one checkout.
pub(super) struct Ledger {
    dir: PathBuf,
    groups: Groups,
}

impl Ledger {
    pub(super) fn open(root: &Path) -> Result<Self, String> {
        let dir = root.join(LEDGER_DIR);
        let path = dir.join("groups.json");
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Self {
            dir,
            groups: Groups::parse(&text)?,
        })
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.jsonl"))
    }

    /// Writes `event` twice: in full to its group, and as a summary line to
    /// the overview.
    pub(super) fn append(&self, event: &Event) -> Result<(), String> {
        if !self.groups.has(&event.group) {
            return Err(format!(
                "ledger: \"{}\" is not a group in {LEDGER_DIR}/groups.json (a new group is a line there)",
                event.group
            ));
        }
        if !is_event_name(&event.event) {
            return Err(format!(
                "ledger: \"{}\" is not a `domain.type` event name",
                event.event
            ));
        }
        append_line(&self.file(&event.group), event)?;
        append_line(&self.file(OVERVIEW), &OverviewRow::of(event))
    }

    fn overview(&self) -> Vec<OverviewRow> {
        read_rows(&self.file(OVERVIEW))
    }

    /// The full row an overview line stands for.
    pub(super) fn full(&self, row: &OverviewRow) -> Option<Event> {
        read_rows::<Event>(&self.file(&row.group))
            .into_iter()
            .rev()
            .find(|event| event.id == row.id)
    }

    /// The group and milestone in progress: the newest `milestone.targeted`
    /// that no later `milestone.done` closed. Without one, the default group
    /// and no milestone.
    pub(super) fn current(&self) -> (String, String) {
        let rows = self.overview();
        let open = rows
            .iter()
            .enumerate()
            .rev()
            .find(|(_, row)| row.event == "milestone.targeted")
            .filter(|(at, row)| {
                !rows[at + 1..].iter().any(|later| {
                    later.event == "milestone.done" && later.milestone == row.milestone
                })
            });
        match open {
            Some((_, row)) => (row.group.clone(), row.milestone.clone()),
            None => (self.groups.default.clone(), String::new()),
        }
    }

    /// The newest event matching `keep` that carries a transcript, with that
    /// transcript's path.
    pub(super) fn newest_transcript(
        &self,
        keep: impl Fn(&OverviewRow) -> bool,
    ) -> Option<(Event, PathBuf)> {
        self.overview()
            .iter()
            .rev()
            .filter(|row| keep(row))
            .filter_map(|row| self.full(row))
            .find_map(|event| {
                let path = PathBuf::from(event.link("transcript")?);
                Some((event, path))
            })
    }
}

/// `domain.type`, each part kebab.
fn is_event_name(name: &str) -> bool {
    matches!(name.split_once('.'), Some((domain, kind)) if is_kebab(domain) && is_kebab(kind))
}

fn append_line<T: Serialize>(path: &Path, row: &T) -> Result<(), String> {
    let mut line = serde_json::to_string(row).map_err(|error| error.to_string())?;
    line.push('\n');
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(line.as_bytes()))
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Every row that parses. A torn line (a writer stopped mid-line) or a row of
/// another shape is skipped, never fatal: the ledger is telemetry.
fn read_rows<T: DeserializeOwned>(path: &Path) -> Vec<T> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// `cargo xtask ai emit <group> <event> <milestone> [detail…]` with the
/// optional `--host`, `--session`, `--actor` and `--to`.
pub(super) fn emit(root: &Path, args: &[String]) -> Result<(), String> {
    let mut positional = Vec::new();
    let mut flags = std::collections::HashMap::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.strip_prefix("--") {
            Some(flag @ ("host" | "session" | "actor" | "to")) => {
                let value = rest
                    .next()
                    .ok_or_else(|| format!("emit: --{flag} needs a value"))?;
                flags.insert(flag, value.clone());
            }
            Some(other) => return Err(format!("emit: unknown flag --{other}")),
            None => positional.push(arg.as_str()),
        }
    }
    let [group, event, milestone, detail @ ..] = positional.as_slice() else {
        return Err(
            "usage: cargo xtask ai emit <group> <event> <milestone> [detail…] (an empty milestone is \"\")".into(),
        );
    };
    if !milestone.is_empty() && !is_kebab(milestone) {
        return Err(format!(
            "emit: milestone \"{milestone}\" is not a kebab slug"
        ));
    }
    let env = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let host = flags
        .remove("host")
        .or_else(|| env("DPL_AI_HOST"))
        .or_else(|| env("CLAUDECODE").map(|_| "claude".into()))
        .ok_or("emit: say which host with --host claude|cursor")?;
    let session = flags
        .remove("session")
        .or_else(|| env("DPL_AI_SESSION"))
        .or_else(|| env("CLAUDE_CODE_SESSION_ID"))
        .unwrap_or_default();
    let mut row = Event::new(&host, &session, group, event);
    row.milestone = (*milestone).to_owned();
    row.detail = detail.join(" ");
    if let Some(actor) = flags.remove("actor") {
        row.actor = actor;
    }
    if let Some(to) = flags.remove("to") {
        row.to = to;
    }
    Ledger::open(root)?.append(&row)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::ai) const GROUPS: &str = r#"{
  "v": 1,
  "default": "code",
  "groups": [
    { "id": "planning", "title": "Planning" },
    { "id": "code", "title": "Code" }
  ]
}"#;

    /// A scratch checkout with a `groups.json`, removed when dropped.
    pub(in crate::ai) struct Scratch(pub(in crate::ai) PathBuf);

    impl Scratch {
        pub(in crate::ai) fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("dpl-ai-{name}-{}", new_id()));
            fs::create_dir_all(root.join(LEDGER_DIR)).unwrap();
            fs::write(root.join(LEDGER_DIR).join("groups.json"), GROUPS).unwrap();
            Self(root)
        }

        pub(in crate::ai) fn lines(&self, name: &str) -> Vec<serde_json::Value> {
            read_rows(&self.0.join(LEDGER_DIR).join(format!("{name}.jsonl")))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn every_event_lands_in_full_in_its_group_and_once_in_the_overview() {
        let scratch = Scratch::new("twice");
        let ledger = Ledger::open(&scratch.0).unwrap();
        let mut event = Event::new("claude", "s1", "code", "work.progress");
        event.milestone = "a1".into();
        event.detail = "x".repeat(SUMMARY_CHARS + 10);
        event.links.push(Link {
            rel: "transcript".into(),
            href: "t.jsonl".into(),
        });
        ledger.append(&event).unwrap();

        let full = scratch.lines("code");
        assert_eq!(full.len(), 1);
        assert_eq!(
            full[0]["detail"].as_str().unwrap().len(),
            SUMMARY_CHARS + 10
        );
        assert_eq!(full[0]["links"][0]["href"], "t.jsonl");
        let overview = ledger.overview();
        assert_eq!(overview.len(), 1);
        assert_eq!(overview[0].id, event.id);
        assert_eq!(overview[0].summary.chars().count(), SUMMARY_CHARS + 1);
        assert!(scratch.lines("overview")[0].get("links").is_none());
        assert_eq!(ledger.full(&overview[0]), Some(event));
    }

    #[test]
    fn a_group_added_as_data_is_written_with_no_code_change() {
        let scratch = Scratch::new("new-group");
        let ledger = Ledger::open(&scratch.0).unwrap();
        let video = Event::new("cursor", "s", "video", "work.progress");
        assert!(ledger.append(&video).unwrap_err().contains("not a group"));

        let with_video = GROUPS.replace(
            r#"{ "id": "code", "title": "Code" }"#,
            r#"{ "id": "code", "title": "Code" }, { "id": "video", "title": "Video" }"#,
        );
        fs::write(scratch.0.join(LEDGER_DIR).join("groups.json"), with_video).unwrap();
        Ledger::open(&scratch.0).unwrap().append(&video).unwrap();
        assert_eq!(scratch.lines("video").len(), 1);
    }

    #[test]
    fn groups_json_is_refused_when_it_cannot_be_trusted() {
        assert!(Groups::parse(GROUPS).is_ok());
        let cases = [
            (GROUPS.replace("\"v\": 1", "\"v\": 2"), "version"),
            (
                GROUPS.replace("\"default\": \"code\"", "\"default\": \"art\""),
                "default",
            ),
            (GROUPS.replace("\"planning\"", "\"code\""), "twice"),
            (GROUPS.replace("\"planning\"", "\"overview\""), "overview"),
            (GROUPS.replace("\"planning\"", "\"Plan ning\""), "kebab"),
            (GROUPS.replace("\"Planning\"", "\" \""), "title"),
            (
                GROUPS.replace("\"v\": 1,", "\"v\": 1, \"extra\": 0,"),
                "unknown field",
            ),
        ];
        for (text, why) in cases {
            let refusal = Groups::parse(&text).unwrap_err();
            assert!(refusal.contains(why), "{why}: {refusal}");
        }
    }

    #[test]
    fn the_milestone_in_progress_is_the_newest_target_not_yet_done() {
        let scratch = Scratch::new("current");
        let ledger = Ledger::open(&scratch.0).unwrap();
        assert_eq!(ledger.current(), ("code".into(), String::new()));
        let mut targeted = Event::new("claude", "s", "planning", "milestone.targeted");
        targeted.milestone = "a2".into();
        ledger.append(&targeted).unwrap();
        ledger
            .append(&Event::new("claude", "s", "code", "work.progress"))
            .unwrap();
        assert_eq!(ledger.current(), ("planning".into(), "a2".into()));
        let mut done = Event::new("claude", "s", "planning", "milestone.done");
        done.milestone = "a2".into();
        ledger.append(&done).unwrap();
        assert_eq!(ledger.current(), ("code".into(), String::new()));
    }

    #[test]
    fn a_torn_last_line_is_skipped_and_the_ledger_keeps_working() {
        let scratch = Scratch::new("torn");
        let ledger = Ledger::open(&scratch.0).unwrap();
        ledger
            .append(&Event::new("claude", "s", "code", "work.progress"))
            .unwrap();
        let overview = scratch.0.join(LEDGER_DIR).join("overview.jsonl");
        let mut text = fs::read_to_string(&overview).unwrap();
        text.push_str("{\"v\":1,\"id\":\"half");
        fs::write(&overview, text).unwrap();
        assert_eq!(ledger.overview().len(), 1);
    }

    #[test]
    fn event_names_are_domain_dot_type() {
        assert!(is_event_name("session.reengaged"));
        assert!(is_event_name("agent.handoff"));
        for bad in ["session", "Session.ended", "a.b.c", ".x", "x."] {
            assert!(!is_event_name(bad), "{bad}");
        }
    }
}
