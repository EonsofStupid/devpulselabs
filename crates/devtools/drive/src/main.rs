//! The app-control server (plan `ai-drives-the-app` D1): MCP tools that let a
//! coding AI see and act on the operator's running DevPULSE through its
//! agent seam. Every action waits on the operator's approval card inside the
//! app. Developer-only (architecture.md §1, devtools): it depends on product
//! crates, never the reverse, and is never in the release build.
//!
//! `dpl-dev-drive mcp [--host claude|cursor]` serves `app_status`,
//! `app_snapshot`, `app_act` and `app_navigate` over stdio, in the shape of
//! `egui-pilot-ai-cli` (protocol `2025-06-18`, one JSON message per line).

mod seam;

use egui_pilot_ai_protocol::Action;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::process::ExitCode;

const PROTOCOL: &str = "2025-06-18";

/// The server's whole surface: four tools.
fn tools() -> Vec<Value> {
    let locator = json!({
        "type": "object",
        "description": "Which control: its `id` from app_snapshot (best), or its `name`, `role` or `text`.",
        "properties": {
            "id": {"type": "string"}, "name": {"type": "string"},
            "role": {"type": "string"}, "text": {"type": "string"}
        }
    });
    vec![
        json!({
            "name": "app_status",
            "description": "Where the operator is in DevPULSE right now: the current route, every hub and sub-route, and the AI providers.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {}}
        }),
        json!({
            "name": "app_snapshot",
            "description": "What is on the operator's screen: every tagged control with its id, role, name, value, state and the actions it accepts. Read it before acting; act on controls by their id.",
            "inputSchema": {
                "type": "object", "additionalProperties": false,
                "properties": {
                    "mode": {"type": "string", "enum": ["agent", "changes", "full"]},
                    "max_nodes": {"type": "integer", "minimum": 1, "maximum": 1000}
                }
            }
        }),
        json!({
            "name": "app_act",
            "description": "Act on DevPULSE: click, double-click, hover, fill, clear, type, press, drag-to or scroll, in order. The operator approves on a card in the app first (once, for this chat, or always); a refusal comes back with their note. Each action: {\"type\": \"click\", \"target\": {\"id\": \"…\"}}, {\"type\": \"fill\", \"target\": {…}, \"text\": \"…\"}, {\"type\": \"press\", \"key\": \"Enter\"}, {\"type\": \"drag-to\", \"source\": {…}, \"target\": {…}}, {\"type\": \"scroll\", \"delta_x\": 0, \"delta_y\": -200}.",
            "inputSchema": {
                "type": "object", "additionalProperties": false, "required": ["actions"],
                "properties": {"actions": {
                    "type": "array", "minItems": 1, "maxItems": 20,
                    "items": {"type": "object", "required": ["type"], "properties": {
                        "type": {"type": "string"}, "target": locator, "source": locator,
                        "text": {"type": "string"}, "key": {"type": "string"},
                        "delta_x": {"type": "number"}, "delta_y": {"type": "number"}
                    }}
                }}
            }
        }),
        json!({
            "name": "app_navigate",
            "description": "Open a hub and sub-route, as app_status lists them (for example `wiredfront/library`). Navigation changes no data, and the operator sees it happen.",
            "inputSchema": {
                "type": "object", "additionalProperties": false, "required": ["route"],
                "properties": {"route": {"type": "string", "pattern": "^[a-z0-9-]+/[a-z0-9-]+$"}}
            }
        }),
    ]
}

/// Who asks, as the app's card names them.
fn asker(host: &str) -> Value {
    json!({
        "host": host,
        "session": std::env::var("CLAUDE_CODE_SESSION_ID").unwrap_or_default(),
    })
}

/// The seam request one tool call makes: method, path and body.
pub(crate) fn request_for(
    tool: &str,
    arguments: &Value,
    host: &str,
) -> Result<(&'static str, &'static str, Option<Value>), String> {
    match tool {
        "app_status" => Ok(("GET", "/state", None)),
        "app_snapshot" => {
            let mut command = json!({"type": "snapshot"});
            if let Some(mode) = arguments.get("mode").and_then(Value::as_str) {
                command["mode"] = Value::String(mode.to_owned());
            }
            if let Some(max) = arguments.get("max_nodes").and_then(Value::as_u64) {
                command["max_nodes"] = Value::from(max);
            }
            Ok((
                "POST",
                "/pilot",
                Some(json!({"asker": asker(host), "command": command})),
            ))
        }
        "app_act" => {
            let actions = arguments
                .get("actions")
                .and_then(Value::as_array)
                .filter(|actions| !actions.is_empty())
                .ok_or("app_act needs a non-empty `actions` list")?;
            let mut steps = Vec::new();
            for (index, action) in actions.iter().enumerate() {
                // The protocol's own type checks the action before it leaves.
                let checked: Action = serde_json::from_value(action.clone())
                    .map_err(|e| format!("action {}: {e}", index + 1))?;
                steps.push(json!({"kind": "action", "action": checked}));
            }
            let run = format!(
                "drive-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_millis())
            );
            Ok((
                "POST",
                "/pilot",
                Some(json!({
                    "asker": asker(host),
                    "command": {"type": "run", "run_id": run, "flow": {"id": "drive", "steps": steps}}
                })),
            ))
        }
        "app_navigate" => {
            let route = arguments
                .get("route")
                .and_then(Value::as_str)
                .ok_or("app_navigate needs a `route` such as wiredfront/library")?;
            Ok((
                "POST",
                "/command",
                Some(json!({"cmd": "navigate", "route": route})),
            ))
        }
        other => Err(format!("there is no tool `{other}`")),
    }
}

fn call_tool(tool: &str, arguments: &Value, host: &str) -> Result<Value, String> {
    let (method, path, body) = request_for(tool, arguments, host)?;
    let wait = if tool == "app_act" {
        seam::ACT_WAIT
    } else {
        seam::READ_WAIT
    };
    seam::find()?.call(method, path, body.as_ref(), wait)
}

fn handle(request: &Value, host: &str) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let result = match method {
        "initialize" => json!({
            "protocolVersion": PROTOCOL,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "drive", "version": env!("CARGO_PKG_VERSION")}
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = request
                .pointer("/params/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let arguments = request
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match call_tool(name, &arguments, host) {
                Ok(value) => json!({"content": [{"type": "text", "text": value.to_string()}]}),
                Err(error) => json!({
                    "content": [{"type": "text", "text": json!({"error": error}).to_string()}],
                    "isError": true
                }),
            }
        }
        _ => {
            return json!({
                "jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": format!("unsupported MCP method `{method}`")}
            })
        }
    };
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn serve(host: &str) -> Result<(), String> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("reading from the host: {e}"))?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if request.get("id").is_none() {
            continue;
        }
        let response = handle(&request, host);
        let mut line =
            serde_json::to_vec(&response).map_err(|e| format!("writing to the host: {e}"))?;
        line.push(b'\n');
        stdout
            .write_all(&line)
            .and_then(|()| stdout.flush())
            .map_err(|e| format!("writing to the host: {e}"))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let host = arguments
        .iter()
        .position(|argument| argument == "--host")
        .and_then(|index| arguments.get(index + 1))
        .map_or("claude", String::as_str);
    let result = match arguments.first().map(String::as_str) {
        Some("mcp") => serve(host),
        _ => Err("usage: dpl-dev-drive mcp [--host claude|cursor]".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dpl-dev-drive: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_offers_exactly_four_tools() {
        let response = handle(&json!({"id": 1, "method": "tools/list"}), "claude");
        let names: Vec<&str> = response["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert_eq!(
            names,
            ["app_status", "app_snapshot", "app_act", "app_navigate"]
        );
        let unknown = handle(&json!({"id": 2, "method": "nope"}), "claude");
        assert_eq!(unknown["error"]["code"], -32601);
    }

    #[test]
    fn an_act_becomes_one_checked_run_through_the_pilot_route() {
        let (method, path, body) = request_for(
            "app_act",
            &json!({"actions": [
                {"type": "click", "target": {"name": "Save"}},
                {"type": "fill", "target": {"id": "shell/search"}, "text": "lesson"}
            ]}),
            "claude",
        )
        .expect("a request");
        assert_eq!((method, path), ("POST", "/pilot"));
        let body = body.expect("a body");
        assert_eq!(body["asker"]["host"], "claude");
        assert_eq!(body["command"]["type"], "run");
        let steps = body["command"]["flow"]["steps"].as_array().expect("steps");
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0]["kind"], "action");
        assert_eq!(steps[0]["action"]["type"], "click");
        assert_eq!(steps[1]["action"]["text"], "lesson");
    }

    #[test]
    fn a_wrong_action_is_refused_before_it_leaves() {
        let error = request_for(
            "app_act",
            &json!({"actions": [{"type": "fill", "target": {}}]}),
            "claude",
        )
        .expect_err("fill needs text");
        assert!(error.starts_with("action 1:"), "{error}");
        assert!(request_for("app_act", &json!({"actions": []}), "claude").is_err());
        assert!(request_for("app_navigate", &json!({}), "claude").is_err());
        assert!(request_for("elsewhere", &json!({}), "claude").is_err());
    }

    #[test]
    fn reads_and_navigation_take_their_own_routes() {
        assert_eq!(
            request_for("app_status", &json!({}), "claude").expect("status"),
            ("GET", "/state", None)
        );
        let (_, path, body) = request_for(
            "app_snapshot",
            &json!({"mode": "full", "max_nodes": 50}),
            "cursor",
        )
        .expect("snapshot");
        assert_eq!(path, "/pilot");
        let body = body.expect("body");
        assert_eq!(
            body["command"],
            json!({"type": "snapshot", "mode": "full", "max_nodes": 50})
        );
        assert_eq!(body["asker"]["host"], "cursor");
        let (_, path, body) = request_for(
            "app_navigate",
            &json!({"route": "wiredfront/library"}),
            "claude",
        )
        .expect("navigate");
        assert_eq!(path, "/command");
        assert_eq!(
            body,
            Some(json!({"cmd": "navigate", "route": "wiredfront/library"}))
        );
    }
}
