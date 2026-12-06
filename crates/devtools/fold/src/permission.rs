//! The permission hook (plan `ai-folder` §4.5b): Claude Code runs it just
//! before it would show a permission prompt. The card shows what Claude
//! wants to do, read-only, with Allow and Deny, and the hook prints the
//! decision in the shape Claude expects.
//!
//! Every failure prints nothing, so Claude's own prompt follows: a broken
//! card can never allow anything.

use crate::{card, store};
use dpl_grant::fold::{FoldAsk, FoldKind, FoldRound, FoldStage, MAX_FOLD_TEXT_BYTES};
use serde_json::{json, Value};
use std::io::Read;

/// What one permission request asks.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Request {
    pub(crate) tool: String,
    pub(crate) input: Value,
    pub(crate) session: String,
}

/// Reads the hook's input. `None` when it is not a permission request.
pub(crate) fn parse(text: &str) -> Result<Option<Request>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| format!("the hook input: {error}"))?;
    if value.get("hook_event_name").and_then(Value::as_str) != Some("PermissionRequest") {
        return Ok(None);
    }
    let tool = value
        .get("tool_name")
        .and_then(Value::as_str)
        .ok_or("the permission request names no tool_name")?;
    Ok(Some(Request {
        tool: tool.to_owned(),
        input: value.get("tool_input").cloned().unwrap_or(Value::Null),
        session: value
            .get("session_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    }))
}

/// The card's question and the read-only text: what Claude wants to do,
/// in the operator's terms first, then exactly.
pub(crate) fn describe(tool: &str, input: &Value) -> (String, String) {
    let field = |key: &str| input.get(key).and_then(Value::as_str).unwrap_or_default();
    let (question, text) = match tool {
        "Bash" | "PowerShell" => {
            let mut text = field("command").to_owned();
            if !field("description").is_empty() {
                text = format!("{}\n\n{text}", field("description"));
            }
            ("Claude wants to run a command".to_owned(), text)
        }
        "Write" => (
            "Claude wants to write a file".to_owned(),
            format!("{}\n\n{}", field("file_path"), field("content")),
        ),
        "Edit" => (
            "Claude wants to change a file".to_owned(),
            format!(
                "{}\n\nReplace:\n{}\n\nWith:\n{}",
                field("file_path"),
                field("old_string"),
                field("new_string")
            ),
        ),
        "WebFetch" => (
            "Claude wants to read a web page".to_owned(),
            format!("{}\n\n{}", field("url"), field("prompt")),
        ),
        other => (
            format!("Claude wants to use {other}"),
            serde_json::to_string_pretty(input).unwrap_or_default(),
        ),
    };
    (question, cut(text))
}

/// Keeps the text inside a card's bound, cut on a character boundary.
fn cut(mut text: String) -> String {
    const NOTE: &str = "\n\n… (cut: the full input is longer than the card shows)";
    if text.len() <= MAX_FOLD_TEXT_BYTES {
        return text;
    }
    let mut end = MAX_FOLD_TEXT_BYTES - NOTE.len();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.push_str(NOTE);
    text
}

/// What the hook prints for a finished round: allow, deny with the note, or
/// nothing, so Claude's own prompt follows.
pub(crate) fn decision(round: &FoldRound) -> Option<Value> {
    let decision = match round.stage() {
        FoldStage::Approved => json!({"behavior": "allow"}),
        FoldStage::Rejected => {
            let note = round.rejection().unwrap_or_default().trim();
            let message = if note.is_empty() {
                "The operator denied this in the approval card.".to_owned()
            } else {
                format!("The operator denied this in the approval card: {note}")
            };
            json!({"behavior": "deny", "message": message})
        }
        _ => return None,
    };
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": decision
        }
    }))
}

/// The hook: shows the card, then prints the decision. Errors go to stderr
/// and print no decision.
pub(crate) fn run() {
    if let Err(error) = ask() {
        eprintln!("dpl-dev-fold permission: {error}");
    }
}

fn ask() -> Result<(), String> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| format!("the hook input: {error}"))?;
    let Some(request) = parse(&text)? else {
        return Ok(());
    };
    let root = store::repo_root()?;
    let (question, example) = describe(&request.tool, &request.input);
    let round = FoldRound::ask(
        FoldAsk {
            id: store::new_id(FoldKind::Permission),
            kind: FoldKind::Permission,
            host: "claude".to_owned(),
            session: request.session,
            question,
            choices: vec!["Allow".to_owned(), "Deny".to_owned()],
            example,
            scopes: Vec::new(),
        },
        store::now_ms(),
    )
    .map_err(|error| error.to_string())?;
    let path = store::path_of(&root, &round.id)?;
    store::save(&path, &round)?;
    card::run(path.clone(), card::Options::default())?;
    if let Some(decision) = decision(&store::load(&path)?) {
        println!("{decision}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpl_grant::fold::FoldStep;

    /// Claude's input, as its hooks docs describe it (read 2026-12-04).
    const BASH: &str = r#"{
        "session_id": "abc123",
        "transcript_path": "/tmp/t.jsonl",
        "cwd": "/repo",
        "permission_mode": "default",
        "hook_event_name": "PermissionRequest",
        "tool_name": "Bash",
        "tool_input": {"command": "git push", "description": "Push the branch"}
    }"#;

    fn round_for(tool: &str, input: &Value) -> FoldRound {
        let (question, example) = describe(tool, input);
        FoldRound::ask(
            FoldAsk {
                id: "permission-1-1".to_owned(),
                kind: FoldKind::Permission,
                host: "claude".to_owned(),
                session: "abc123".to_owned(),
                question,
                choices: vec!["Allow".to_owned(), "Deny".to_owned()],
                example,
                scopes: Vec::new(),
            },
            1,
        )
        .expect("asks")
    }

    #[test]
    fn a_recorded_request_parses_and_reads_plainly() {
        let request = parse(BASH).expect("parses").expect("a permission request");
        assert_eq!(request.tool, "Bash");
        assert_eq!(request.session, "abc123");
        let (question, text) = describe(&request.tool, &request.input);
        assert_eq!(question, "Claude wants to run a command");
        assert_eq!(text, "Push the branch\n\ngit push");
        let other = parse(&BASH.replace("PermissionRequest", "PreToolUse")).expect("parses");
        assert_eq!(other, None, "another event is not ours");
        assert!(parse("{\"hook_event_name\": \"PermissionRequest\"}").is_err());
    }

    #[test]
    fn allow_deny_and_closed_print_what_claude_expects() {
        let input = parse(BASH).expect("parses").expect("request").input;
        let mut allowed = round_for("Bash", &input);
        let shown = allowed.current_text().to_owned();
        allowed
            .apply(
                2,
                FoldStep::Approve {
                    text: shown,
                    scope: None,
                },
            )
            .expect("allow");
        assert_eq!(
            decision(&allowed),
            Some(json!({"hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {"behavior": "allow"}
            }}))
        );

        let mut denied = round_for("Bash", &input);
        denied
            .apply(
                2,
                FoldStep::Reject {
                    note: " not on main ".to_owned(),
                },
            )
            .expect("deny");
        let printed = decision(&denied).expect("a decision");
        assert_eq!(
            printed["hookSpecificOutput"]["decision"]["behavior"],
            "deny"
        );
        assert_eq!(
            printed["hookSpecificOutput"]["decision"]["message"],
            "The operator denied this in the approval card: not on main"
        );

        let mut closed = round_for("Bash", &input);
        closed.apply(2, FoldStep::Close).expect("close");
        assert_eq!(
            decision(&closed),
            None,
            "closed: Claude's own prompt follows"
        );
        assert_eq!(decision(&round_for("Bash", &input)), None);
    }

    #[test]
    fn other_tools_show_their_input_and_long_input_is_cut() {
        let (question, text) = describe("mcp__x__y", &json!({"a": 1}));
        assert_eq!(question, "Claude wants to use mcp__x__y");
        assert!(text.contains("\"a\": 1"));
        let (_, edit) = describe(
            "Edit",
            &json!({"file_path": "a.rs", "old_string": "x", "new_string": "y"}),
        );
        assert_eq!(edit, "a.rs\n\nReplace:\nx\n\nWith:\ny");
        let long = "é".repeat(MAX_FOLD_TEXT_BYTES);
        let (_, cut_text) = describe("Bash", &json!({"command": long}));
        assert!(cut_text.len() <= MAX_FOLD_TEXT_BYTES);
        assert!(cut_text.ends_with("longer than the card shows)"));
    }
}
