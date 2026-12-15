//! Saved chats: `.ai/chat/<host>/<yyyy-mm-dd>-<first words>-<id8>.jsonl`, a
//! copy of the host's transcript. One session keeps one file, overwritten at
//! each save. Git ignores the folder; saving costs no tokens.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) const CHAT_DIR: &str = ".ai/chat";
const WORDS: usize = 6;
/// How far into a transcript to look for the first prompt.
const SCAN: usize = 200;

/// Copies `transcript` into the chat folder and returns where it went.
pub(super) fn save(
    root: &Path,
    host: &str,
    session: &str,
    transcript: &Path,
) -> Result<PathBuf, String> {
    let bytes =
        fs::read(transcript).map_err(|error| format!("chat: {}: {error}", transcript.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let dir = root.join(CHAT_DIR).join(host);
    fs::create_dir_all(&dir).map_err(|error| format!("chat: {}: {error}", dir.display()))?;
    let id = id8(session, transcript);
    let target = match existing(&dir, &id) {
        Some(path) => path,
        None => dir.join(format!(
            "{}-{}-{id}.jsonl",
            first_date(&text).unwrap_or_else(|| super::utc_now()[..10].to_owned()),
            first_words(&text)
        )),
    };
    let staging = target.with_extension("jsonl.tmp");
    fs::write(&staging, &bytes)
        .and_then(|()| fs::rename(&staging, &target))
        .map_err(|error| format!("chat: {}: {error}", target.display()))?;
    Ok(target)
}

/// The first 8 characters of the session id; the transcript's file name when
/// the host gave no id.
fn id8(session: &str, transcript: &Path) -> String {
    let source = if session.is_empty() {
        transcript
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("session")
    } else {
        session
    };
    let id: String = source
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    if id.is_empty() {
        "session".into()
    } else {
        id
    }
}

/// The file this session already saved to, so its name never changes.
fn existing(dir: &Path, id: &str) -> Option<PathBuf> {
    let suffix = format!("-{id}.jsonl");
    fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(&suffix))
        })
}

fn entries(text: &str) -> impl Iterator<Item = Value> + '_ {
    text.lines()
        .take(SCAN)
        .filter_map(|line| serde_json::from_str(line).ok())
}

/// The date of the first entry that carries a `timestamp`.
fn first_date(text: &str) -> Option<String> {
    entries(text).find_map(|entry| {
        let stamp = entry.get("timestamp")?.as_str()?;
        let date = stamp.get(..10)?;
        let parts: Vec<&str> = date.split('-').collect();
        let valid = parts.len() == 3
            && parts
                .iter()
                .all(|part| part.chars().all(|c| c.is_ascii_digit()))
            && [4, 2, 2] == [parts[0].len(), parts[1].len(), parts[2].len()];
        valid.then(|| date.to_owned())
    })
}

/// Up to six words of the first prompt a person typed, kebab-cased; `chat`
/// when no prompt can be read (an unknown transcript format).
fn first_words(text: &str) -> String {
    entries(text)
        .filter_map(|entry| prompt_text(&entry))
        .map(|prompt| kebab_words(&strip_tags(&prompt)))
        .find(|words| !words.is_empty())
        .unwrap_or_else(|| "chat".into())
}

/// The text a person typed, if this entry is a prompt. Claude Code writes
/// `{"type":"user","message":{"content":…}}`; host notes (`isMeta`) and
/// compaction summaries are not prompts, nor are tool results. Codex writes
/// `{"type":"response_item","payload":{"role":"user","content":[{"type":
/// "input_text",…}]}}`, and its first one is the AGENTS.md text Codex adds
/// itself. Other hosts: `{"role":"user","content"|"text":"…"}`.
fn prompt_text(entry: &Value) -> Option<String> {
    let flagged = |key: &str| entry.get(key).and_then(Value::as_bool) == Some(true);
    if flagged("isMeta") || flagged("isCompactSummary") || flagged("isSidechain") {
        return None;
    }
    if entry.get("type").and_then(Value::as_str) == Some("user") {
        return content_text(entry.get("message")?.get("content")?);
    }
    if entry.get("type").and_then(Value::as_str) == Some("response_item") {
        let payload = entry.get("payload")?;
        if payload.get("role").and_then(Value::as_str) != Some("user") {
            return None;
        }
        let text = content_text(payload.get("content")?)?;
        return (!text.starts_with("# AGENTS.md instructions")).then_some(text);
    }
    if entry.get("role").and_then(Value::as_str) == Some("user") {
        return content_text(entry.get("content").or_else(|| entry.get("text"))?);
    }
    None
}

fn content_text(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) => {
            let text: Vec<&str> = parts
                .iter()
                .filter(|part| {
                    matches!(
                        part.get("type").and_then(Value::as_str),
                        Some("text" | "input_text")
                    )
                })
                .filter_map(|part| part.get("text").and_then(Value::as_str))
                .collect();
            (!text.is_empty()).then(|| text.join(" "))
        }
        _ => None,
    }
}

/// Drops `<tag …>…</tag>` blocks (host notes such as `<system-reminder>` or
/// an editor selection) and any lone tag left over.
fn strip_tags(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else {
            rest = "";
            break;
        };
        let name: String = after[..close]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let tail = &after[close + 1..];
        let end = format!("</{name}>");
        rest = match (name.is_empty(), tail.find(&end)) {
            (false, Some(at)) => &tail[at + end.len()..],
            _ => tail,
        };
    }
    out.push_str(rest);
    out
}

fn kebab_words(text: &str) -> String {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(WORDS)
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::ledger::tests::Scratch;

    const CLAUDE: &str = concat!(
        r#"{"type":"user","isMeta":true,"message":{"content":"<local-command>x</local-command>"},"timestamp":"2026-12-03T09:00:00Z"}"#,
        "\n",
        r#"{"type":"user","message":{"content":[{"type":"text","text":"<ide_selection>fn a()</ide_selection>"},{"type":"text","text":"Fix the Run button, please: it asks twice!"}]},"timestamp":"2026-12-03T09:00:01Z"}"#,
        "\n",
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"On it."}]}}"#,
        "\n"
    );

    #[test]
    fn a_claude_chat_is_named_by_date_first_words_and_session() {
        let scratch = Scratch::new("chat-name");
        let transcript = scratch.0.join("t.jsonl");
        fs::write(&transcript, CLAUDE).unwrap();
        let saved = save(&scratch.0, "claude", "118c278c-2ffa", &transcript).unwrap();
        assert_eq!(
            saved,
            scratch
                .0
                .join(CHAT_DIR)
                .join("claude")
                .join("2026-12-03-fix-the-run-button-please-it-118c278c.jsonl")
        );
        assert_eq!(fs::read_to_string(&saved).unwrap(), CLAUDE);
    }

    #[test]
    fn one_session_keeps_one_file_and_each_save_overwrites_it() {
        let scratch = Scratch::new("chat-once");
        let transcript = scratch.0.join("t.jsonl");
        fs::write(&transcript, CLAUDE).unwrap();
        let first = save(&scratch.0, "claude", "abcdef12", &transcript).unwrap();
        let longer =
            format!("{CLAUDE}{{\"type\":\"user\",\"message\":{{\"content\":\"next\"}}}}\n");
        fs::write(&transcript, &longer).unwrap();
        let second = save(&scratch.0, "claude", "abcdef12", &transcript).unwrap();
        assert_eq!(first, second);
        assert_eq!(fs::read_to_string(&second).unwrap(), longer);
        let saved = fs::read_dir(scratch.0.join(CHAT_DIR).join("claude"))
            .unwrap()
            .count();
        assert_eq!(saved, 1, "no second file and no leftover staging file");
    }

    #[test]
    fn an_unreadable_prompt_is_named_chat_and_still_saved() {
        let scratch = Scratch::new("chat-unknown");
        let transcript = scratch.0.join("cursor-transcript.txt");
        fs::write(&transcript, "not json at all\n").unwrap();
        let saved = save(&scratch.0, "cursor", "", &transcript).unwrap();
        let name = saved.file_name().unwrap().to_str().unwrap().to_owned();
        assert!(name.ends_with("-chat-cursortr.jsonl"), "{name}");
        assert_eq!(&name[..2], "20", "dated today when no entry has a time");
    }

    #[test]
    fn host_notes_and_tags_never_become_the_name() {
        assert_eq!(
            strip_tags("<system-reminder>ignore me</system-reminder>real <b>words</b> here"),
            "real  here"
        );
        assert_eq!(strip_tags("a < b and c"), "a ");
        assert_eq!(strip_tags("x <br> y"), "x  y");
        let other_host = r#"{"role":"user","content":"Plan the ledger view"}"#;
        assert_eq!(first_words(other_host), "plan-the-ledger-view");
    }

    #[test]
    fn a_codex_chat_is_named_from_the_first_prompt_after_its_agents_text() {
        // The lines a live `codex exec` wrote on 2026-12-14, shortened.
        let codex = [
            r#"{"timestamp":"2026-12-15T02:49:21Z","type":"session_meta","payload":{"id":"01a2779a"}}"#,
            r##"{"timestamp":"2026-12-15T02:49:21Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for D:\\repo\n\n<INSTRUCTIONS>\n# The contract\n</INSTRUCTIONS>"}]}}"##,
            r#"{"timestamp":"2026-12-15T02:49:21Z","type":"response_item","payload":{"type":"message","role":"developer","content":[{"type":"input_text","text":"sandbox"}]}}"#,
            r#"{"timestamp":"2026-12-15T02:49:22Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>cwd</environment_context>"},{"type":"input_text","text":"Merge the next retired tag, please"}]}}"#,
        ]
        .join("\n");
        assert_eq!(first_words(&codex), "merge-the-next-retired-tag-please");
        assert_eq!(first_date(&codex).as_deref(), Some("2026-12-15"));
    }
}
