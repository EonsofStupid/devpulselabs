//! The MCP server: `fold_ask` and `fold_final` over stdio, in the shape of
//! `egui-pilot-ai-cli` (protocol `2025-06-18`, one JSON message per line).
//!
//! Each round gets its own card window, a child process, so a window that
//! fails never takes the server down. While a call waits for the operator,
//! the server answers pings, honours a cancel, and reports progress every
//! minute when the host asked for progress.

use crate::store;
use dpl_grant::fold::{
    FoldAsk, FoldKind, FoldRound, FoldStage, FoldStep, PictureNote, MAX_FOLD_CHOICES,
    MAX_FOLD_PICTURES, MAX_FOLD_QUESTIONS, MAX_FOLD_TEXT_BYTES,
};
use dpl_grant::MAX_LABEL_BYTES;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const PROTOCOL: &str = "2025-06-18";

/// The card windows, one per round.
pub(crate) trait Windows {
    /// Opens the round's card, unless it is open already.
    fn ensure(&mut self, path: &Path) -> Result<(), String>;
    /// Whether the round's card is still open.
    fn is_open(&mut self, path: &Path) -> bool;
    fn close(&mut self, path: &Path);
}

/// The real windows: `dpl-dev-fold card <round>`, one child each.
pub(crate) struct Children {
    exe: PathBuf,
    open: HashMap<PathBuf, Child>,
}

impl Children {
    pub(crate) fn new(exe: PathBuf) -> Self {
        Self {
            exe,
            open: HashMap::new(),
        }
    }
}

impl Windows for Children {
    fn ensure(&mut self, path: &Path) -> Result<(), String> {
        if self.is_open(path) {
            return Ok(());
        }
        // A window's own errors land beside its round, never on the MCP pipe.
        let log = std::fs::File::create(path.with_extension("log"))
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let mut command = Command::new(&self.exe);
        command
            .arg("card")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log);
        let child = dpl_proc::quiet(&mut command)
            .spawn()
            .map_err(|error| format!("the card window did not start: {error}"))?;
        self.open.insert(path.to_path_buf(), child);
        Ok(())
    }

    fn is_open(&mut self, path: &Path) -> bool {
        self.open
            .get_mut(path)
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    fn close(&mut self, path: &Path) {
        if let Some(mut child) = self.open.remove(path) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Children {
    fn drop(&mut self) {
        for (_, mut child) in self.open.drain() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// One line from the host, or the end of its input.
pub(crate) enum Incoming {
    Message(Value),
    End,
}

/// How a wait ended.
enum Waited {
    Moved(FoldRound),
    Cancelled,
    End,
}

pub(crate) struct Server<W: Windows, O: Write> {
    root: PathBuf,
    host: String,
    session: String,
    windows: W,
    out: O,
    inbox: Receiver<Incoming>,
    backlog: VecDeque<Value>,
    poll: Duration,
    progress_every: Duration,
}

/// Serves the host on stdin and stdout until its input ends. `root` is the
/// checkout when the host names it (Cursor's `${workspaceFolder}`).
pub(crate) fn serve(host: &str, root: Option<&Path>) -> Result<(), String> {
    let root = match root {
        Some(start) => store::find_root(start)?,
        None => store::repo_root()?,
    };
    let exe = std::env::current_exe().map_err(|error| format!("this program's path: {error}"))?;
    let (sender, inbox) = mpsc::channel();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(message) = serde_json::from_str(&line) {
                if sender.send(Incoming::Message(message)).is_err() {
                    return;
                }
            }
        }
        let _ = sender.send(Incoming::End);
    });
    let session = std::env::var("CLAUDE_CODE_SESSION_ID").unwrap_or_default();
    Server::new(
        root,
        host,
        &session,
        Children::new(exe),
        std::io::stdout(),
        inbox,
    )
    .run()
}

impl<W: Windows, O: Write> Server<W, O> {
    pub(crate) fn new(
        root: PathBuf,
        host: &str,
        session: &str,
        windows: W,
        out: O,
        inbox: Receiver<Incoming>,
    ) -> Self {
        Self {
            root,
            host: host.to_owned(),
            session: session.to_owned(),
            windows,
            out,
            inbox,
            backlog: VecDeque::new(),
            poll: Duration::from_millis(250),
            progress_every: Duration::from_secs(60),
        }
    }

    pub(crate) fn run(mut self) -> Result<(), String> {
        loop {
            let message = match self.backlog.pop_front() {
                Some(message) => message,
                None => match self.inbox.recv() {
                    Ok(Incoming::Message(message)) => message,
                    Ok(Incoming::End) | Err(_) => return Ok(()),
                },
            };
            if message.get("id").is_none() {
                continue;
            }
            match self.handle(&message)? {
                Some(response) => self.write(&response)?,
                None => return Ok(()),
            }
        }
    }

    fn write(&mut self, message: &Value) -> Result<(), String> {
        serde_json::to_writer(&mut self.out, message)
            .map_err(|error| format!("writing to the host: {error}"))?;
        self.out
            .write_all(b"\n")
            .and_then(|()| self.out.flush())
            .map_err(|error| format!("writing to the host: {error}"))
    }

    /// One request's response; `None` when the host went away mid-call.
    fn handle(&mut self, request: &Value) -> Result<Option<Value>, String> {
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let result = match method {
            "initialize" => json!({
                "protocolVersion": PROTOCOL,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "fold", "version": env!("CARGO_PKG_VERSION")}
            }),
            "ping" => json!({}),
            "tools/list" => json!({"tools": tools()}),
            "tools/call" => {
                let params = request.get("params").cloned().unwrap_or_default();
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let arguments = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let token = params.pointer("/_meta/progressToken").cloned();
                let called = match name {
                    "fold_ask" => self.ask(&arguments, &id, token),
                    "fold_final" => self.finalize(&arguments, &id, token),
                    other => Err(format!("there is no tool `{other}`")),
                };
                match called {
                    Ok(Some(outcome)) => tool_text(&outcome, false),
                    Ok(None) => return Ok(None),
                    Err(error) => tool_text(&json!({"error": error}), true),
                }
            }
            _ => {
                return Ok(Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": -32601, "message": format!("unsupported MCP method `{method}`")}
                })))
            }
        };
        Ok(Some(json!({"jsonrpc": "2.0", "id": id, "result": result})))
    }

    fn ask(
        &mut self,
        arguments: &Value,
        id: &Value,
        token: Option<Value>,
    ) -> Result<Option<Value>, String> {
        let text = |key: &str| {
            arguments
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let kind = match text("kind").as_deref() {
            None | Some("question") => FoldKind::Question,
            Some("requirement") => FoldKind::Requirement,
            Some("choices") => FoldKind::Choices,
            Some(other) => {
                return Err(format!(
                    "`{other}` is not a kind: use question, requirement or choices"
                ))
            }
        };
        // A choices round's questions take the same shape as Claude Code's
        // multiple-choice tool, so every AI asks the same way.
        let questions = if kind == FoldKind::Choices {
            crate::permission::questions_from(arguments)?
        } else {
            Vec::new()
        };
        let choices = match arguments.get("choices") {
            None => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(str::to_owned)
                        .ok_or("each choice is text")
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err("choices is a list of text".to_owned()),
        };
        let pictures = pictures_from(arguments)?;
        let round = FoldRound::ask(
            FoldAsk {
                pictures,
                id: store::new_id(kind),
                kind,
                host: self.host.clone(),
                session: self.session.clone(),
                question: text("question").ok_or("a question is needed")?,
                choices,
                example: text("example").unwrap_or_default(),
                scopes: Vec::new(),
                questions,
            },
            store::now_ms(),
        )
        .map_err(|error| error.to_string())?;
        let path = store::path_of(&self.root, &round.id)?;
        store::save(&path, &round)?;
        self.windows.ensure(&path)?;
        self.wait(&path, id, token, FoldStage::Asked)
    }

    fn finalize(
        &mut self,
        arguments: &Value,
        id: &Value,
        token: Option<Value>,
    ) -> Result<Option<Value>, String> {
        let round_id = arguments
            .get("round")
            .and_then(Value::as_str)
            .ok_or("the round's id is needed")?;
        let text = arguments
            .get("text")
            .and_then(Value::as_str)
            .ok_or("the folded text is needed")?;
        let path = store::path_of(&self.root, round_id)?;
        let mut round = store::load(&path)?;
        round
            .apply(
                store::now_ms(),
                FoldStep::Final {
                    text: text.to_owned(),
                },
            )
            .map_err(|error| error.to_string())?;
        store::save(&path, &round)?;
        // The operator may have closed the card while the AI folded.
        self.windows.ensure(&path)?;
        self.wait(&path, id, token, FoldStage::Folded)
    }

    /// Waits until the round leaves `stage`, its window closes, the call is
    /// cancelled, or the host goes away.
    fn wait(
        &mut self,
        path: &Path,
        id: &Value,
        token: Option<Value>,
        stage: FoldStage,
    ) -> Result<Option<Value>, String> {
        let mut progress_at = Instant::now();
        let mut progress = 0u64;
        let waited = loop {
            // The window first, then the round: a step the window wrote as
            // it closed is read before the close is recorded.
            let open = self.windows.is_open(path);
            let mut round = store::load(path)?;
            if round.stage() != stage {
                break Waited::Moved(round);
            }
            if !open {
                round
                    .apply(store::now_ms(), FoldStep::Close)
                    .map_err(|error| error.to_string())?;
                store::save(path, &round)?;
                break Waited::Moved(round);
            }
            match self.inbox.recv_timeout(self.poll) {
                Ok(Incoming::Message(message)) => {
                    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
                    if method == "notifications/cancelled"
                        && message.pointer("/params/requestId") == Some(id)
                    {
                        break Waited::Cancelled;
                    }
                    if method == "ping" {
                        if let Some(ping) = message.get("id") {
                            self.write(&json!({"jsonrpc": "2.0", "id": ping, "result": {}}))?;
                        }
                    } else if message.get("id").is_some() {
                        self.backlog.push_back(message);
                    }
                }
                Ok(Incoming::End) | Err(RecvTimeoutError::Disconnected) => break Waited::End,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if let Some(token) = &token {
                if progress_at.elapsed() >= self.progress_every {
                    progress += 1;
                    progress_at = Instant::now();
                    self.write(&json!({
                        "jsonrpc": "2.0",
                        "method": "notifications/progress",
                        "params": {
                            "progressToken": token,
                            "progress": progress,
                            "message": "Waiting for the operator's answer in the card window"
                        }
                    }))?;
                }
            }
        };
        match waited {
            Waited::Moved(round) => Ok(Some(outcome(&round))),
            Waited::Cancelled | Waited::End => {
                self.windows.close(path);
                let mut round = store::load(path)?;
                if !round.stage().is_done() {
                    round
                        .apply(store::now_ms(), FoldStep::Close)
                        .map_err(|error| error.to_string())?;
                    store::save(path, &round)?;
                }
                Ok(match waited {
                    Waited::Cancelled => Some(json!({
                        "round": round.id,
                        "stage": "closed",
                        "next": "The call was cancelled, and the card is closed."
                    })),
                    _ => None,
                })
            }
        }
    }
}

/// The `pictures` argument (R326): each an absolute path to a file that is
/// there, checked before a window opens; the round checks its ending.
fn pictures_from(arguments: &Value) -> Result<Vec<String>, String> {
    let items = match arguments.get("pictures") {
        None => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => return Err("pictures is a list of file paths".to_owned()),
    };
    items
        .iter()
        .map(|item| {
            let path = item.as_str().ok_or("each picture is a file path")?;
            let file = Path::new(path);
            if !file.is_absolute() {
                return Err(format!("`{path}` is not an absolute path"));
            }
            if !file.is_file() {
                return Err(format!("`{path}` is not a file on this computer"));
            }
            Ok(path.to_owned())
        })
        .collect()
}

/// The notes pinned on a round's pictures, as the AI reads them (R326):
/// each with its picture's path, its number from 1, its place as fractions
/// across and down (0 to 1, to four places), and its words.
pub(crate) fn notes_value(pictures: &[String], notes: &[PictureNote]) -> Value {
    let place = |at: f32| (f64::from(at) * 10_000.0).round() / 10_000.0;
    Value::Array(
        notes
            .iter()
            .enumerate()
            .map(|(index, note)| {
                json!({
                    "picture": pictures.get(note.picture).map_or("", String::as_str),
                    "n": index + 1,
                    "x": place(note.x),
                    "y": place(note.y),
                    "text": note.text,
                })
            })
            .collect(),
    )
}

fn tool_text(value: &Value, error: bool) -> Value {
    let mut result = json!({"content": [{"type": "text", "text": value.to_string()}]});
    if error {
        result["isError"] = Value::Bool(true);
    }
    result
}

/// What the AI is told when a wait ends, and what to do next.
/// What the AI reads back: the round's verdict, with the notes the
/// operator pinned on its pictures when there are any (R326).
fn outcome(round: &FoldRound) -> Value {
    let mut value = verdict(round);
    let answered = matches!(
        round.stage(),
        FoldStage::Answered | FoldStage::Approved | FoldStage::Rejected
    );
    if answered && !round.notes().is_empty() {
        value["notes"] = notes_value(round.pictures(), round.notes());
    }
    value
}

fn verdict(round: &FoldRound) -> Value {
    let base = |stage: &str, next: &str| json!({"round": round.id, "stage": stage, "next": next});
    match round.stage() {
        FoldStage::Answered => {
            let (choice, text, note) = round.last_answer().unwrap_or((None, "", ""));
            let mut value = base(
                "answered",
                "Fold the operator's choice, edits and note into one version, then call \
                 fold_final with this round and that text. Do not act on it yet.",
            );
            value["choice"] = choice
                .and_then(|index| round.choices().get(index))
                .map_or(Value::Null, |picked| Value::String(picked.clone()));
            value["text"] = Value::String(text.to_owned());
            value["note"] = Value::String(note.to_owned());
            value
        }
        FoldStage::Approved if round.kind == FoldKind::Choices => {
            let mut value = base(
                "answered",
                "The operator answered. Each question's answer is in answers: the picked \
                 labels joined by \", \", or their own words.",
            );
            value["answers"] = Value::Object(
                round
                    .questions()
                    .iter()
                    .zip(round.picks())
                    .map(|(question, pick)| {
                        (
                            question.question.clone(),
                            Value::String(question.answer(pick)),
                        )
                    })
                    .collect(),
            );
            value
        }
        FoldStage::Approved => {
            let mut value = base(
                "approved",
                "Approved. Go ahead with approved_text exactly as written.",
            );
            value["approved_text"] =
                Value::String(round.approved_text().unwrap_or_default().to_owned());
            if let Some((choice, text, note)) = round.last_answer() {
                if round.approved_text() == Some(text) {
                    // Approved with the operator's own changes.
                    value["choice"] = choice
                        .and_then(|index| round.choices().get(index))
                        .map_or(Value::Null, |picked| Value::String(picked.clone()));
                    value["note"] = Value::String(note.to_owned());
                    value["edited"] = Value::Bool(true);
                }
            }
            value
        }
        FoldStage::Rejected => {
            let mut value = base(
                "rejected",
                "The operator said no. Do not go ahead; their note says why.",
            );
            value["note"] = Value::String(round.rejection().unwrap_or_default().to_owned());
            value
        }
        FoldStage::Closed => base(
            "closed",
            "The operator closed the card without answering. Do not go ahead; ask again \
             later or in the chat.",
        ),
        FoldStage::Asked | FoldStage::Folded => base("waiting", "The round is still open."),
    }
}

/// The server's whole surface: two tools.
fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "fold_ask",
            "description": "Ask the operator in a separate card window and wait for the answer. \
                The card shows the question and any choices on the left, and an example the \
                operator can edit on the right. With `pictures` (absolute paths to PNG, JPEG or \
                WebP files: a design reference, a proof shot), the card shows them beside the \
                question; the operator zooms, pans and pins numbered notes on them, and the \
                answer carries `notes`: each with its picture, its number, its place as \
                fractions across and down (0 to 1) and its words. The answer is one of: approved as is (go ahead \
                with approved_text), answered (fold their choice, edits and note into one \
                version and call fold_final), rejected, or closed. Use kind `requirement` for \
                text proposed for docs/requirements.md. Use kind `choices` with `questions` \
                (each: question, header, options of {label, description, preview}, multiSelect) \
                for multiple choice: the operator picks, and answers come back per question.",
            "inputSchema": {
                "type": "object",
                "required": ["question"],
                "additionalProperties": false,
                "properties": {
                    "question": {"type": "string", "maxLength": MAX_LABEL_BYTES},
                    "choices": {
                        "type": "array",
                        "maxItems": MAX_FOLD_CHOICES,
                        "items": {"type": "string", "maxLength": MAX_LABEL_BYTES}
                    },
                    "example": {"type": "string", "maxLength": MAX_FOLD_TEXT_BYTES},
                    "pictures": {
                        "type": "array",
                        "maxItems": MAX_FOLD_PICTURES,
                        "items": {"type": "string", "maxLength": MAX_LABEL_BYTES}
                    },
                    "kind": {"type": "string", "enum": ["question", "requirement", "choices"]},
                    "questions": {
                        "type": "array",
                        "maxItems": MAX_FOLD_QUESTIONS,
                        "items": {
                            "type": "object",
                            "required": ["question", "options"],
                            "properties": {
                                "question": {"type": "string", "maxLength": MAX_LABEL_BYTES},
                                "header": {"type": "string", "maxLength": MAX_LABEL_BYTES},
                                "multiSelect": {"type": "boolean"},
                                "options": {
                                    "type": "array",
                                    "minItems": 1,
                                    "maxItems": MAX_FOLD_CHOICES,
                                    "items": {
                                        "type": "object",
                                        "required": ["label"],
                                        "properties": {
                                            "label": {"type": "string", "maxLength": MAX_LABEL_BYTES},
                                            "description": {"type": "string", "maxLength": MAX_LABEL_BYTES},
                                            "preview": {"type": "string", "maxLength": MAX_FOLD_TEXT_BYTES}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }),
        json!({
            "name": "fold_final",
            "description": "Show the operator your one folded version of their answer, and \
                wait for the verdict: approved (go ahead with approved_text), answered again \
                (they edited it: fold again), rejected, or closed.",
            "inputSchema": {
                "type": "object",
                "required": ["round", "text"],
                "additionalProperties": false,
                "properties": {
                    "round": {"type": "string", "pattern": "^[a-z0-9-]+$"},
                    "text": {"type": "string", "maxLength": MAX_FOLD_TEXT_BYTES}
                }
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::scratch::Scratch;
    use std::sync::mpsc::Sender;

    /// A stand-in window: each time the server looks, it takes the next
    /// scripted operator step when it is the operator's turn.
    #[derive(Default)]
    struct Operator {
        /// Each entry is one turn: the steps the window saves together, or
        /// `None` when the operator closes the window.
        script: VecDeque<Option<Vec<FoldStep>>>,
        opened: usize,
        closed: bool,
    }

    impl Windows for Operator {
        fn ensure(&mut self, _path: &Path) -> Result<(), String> {
            self.opened += 1;
            self.closed = false;
            Ok(())
        }

        fn is_open(&mut self, path: &Path) -> bool {
            if self.closed {
                return false;
            }
            let mut round = store::load(path).expect("round");
            if round.stage().operator_turn() {
                match self.script.pop_front() {
                    // `None` in the script: the operator closes the window.
                    Some(None) => {
                        self.closed = true;
                        return false;
                    }
                    Some(Some(steps)) => {
                        for step in steps {
                            round.apply(store::now_ms(), step).expect("scripted step");
                        }
                        store::save(path, &round).expect("save");
                    }
                    None => {}
                }
            }
            true
        }

        fn close(&mut self, _path: &Path) {
            self.closed = true;
        }
    }

    fn request(id: u64, method: &str, params: Value) -> Incoming {
        Incoming::Message(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
    }

    fn call(id: u64, tool: &str, arguments: Value) -> Incoming {
        request(
            id,
            "tools/call",
            json!({"name": tool, "arguments": arguments}),
        )
    }

    /// Runs the server over `messages` (then the end of input) and returns
    /// every line it wrote.
    fn drive(scratch: &Scratch, operator: Operator, messages: Vec<Incoming>) -> Vec<Value> {
        let (sender, inbox): (Sender<Incoming>, _) = mpsc::channel();
        for message in messages {
            sender.send(message).expect("queued");
        }
        sender.send(Incoming::End).expect("end");
        let mut out = Vec::new();
        let mut server = Server::new(
            scratch.root().to_path_buf(),
            "claude",
            "s1",
            operator,
            &mut out,
            inbox,
        );
        server.poll = Duration::from_millis(1);
        server.run().expect("serves");
        String::from_utf8(out)
            .expect("utf-8")
            .lines()
            .map(|line| serde_json::from_str(line).expect("json line"))
            .collect()
    }

    fn tool_result(response: &Value) -> Value {
        let text = response
            .pointer("/result/content/0/text")
            .and_then(Value::as_str)
            .expect("tool text");
        serde_json::from_str(text).expect("tool json")
    }

    #[test]
    fn the_handshake_offers_exactly_the_two_tools() {
        let scratch = Scratch::new();
        let lines = drive(
            &scratch,
            Operator::default(),
            vec![
                request(1, "initialize", json!({})),
                request(2, "tools/list", json!({})),
                request(3, "nope", json!({})),
            ],
        );
        assert_eq!(lines[0]["result"]["protocolVersion"], PROTOCOL);
        let names: Vec<&str> = lines[1]["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert_eq!(names, ["fold_ask", "fold_final"]);
        assert_eq!(lines[2]["error"]["code"], -32601);
    }

    #[test]
    fn a_fold_runs_end_to_end_against_a_stand_in_window() {
        let scratch = Scratch::new();
        let operator = Operator {
            script: VecDeque::from([Some(vec![FoldStep::Answer {
                notes: Vec::new(),
                choice: Some(1),
                text: "Kinds are Rust, once.".to_owned(),
                note: "shorter".to_owned(),
                picks: Vec::new(),
            }])]),
            ..Operator::default()
        };
        let asked = call(
            1,
            "fold_ask",
            json!({"question": "Right?", "choices": ["Yes", "Change it"], "example": "Kinds are Rust."}),
        );
        let lines = drive(&scratch, operator, vec![asked]);
        let answer = tool_result(&lines[0]);
        assert_eq!(answer["stage"], "answered");
        assert_eq!(answer["choice"], "Change it");
        assert_eq!(answer["text"], "Kinds are Rust, once.");
        assert_eq!(answer["note"], "shorter");

        // The same server process would keep the window; a second run reads
        // the round from disk, as a restarted server would.
        let round = answer["round"].as_str().expect("round id").to_owned();
        let operator = Operator {
            script: VecDeque::from([Some(vec![FoldStep::Approve {
                text: "Kinds are Rust, registered once.".to_owned(),
                scope: None,
            }])]),
            ..Operator::default()
        };
        let folded = call(
            2,
            "fold_final",
            json!({"round": round, "text": "Kinds are Rust, registered once."}),
        );
        let lines = drive(&scratch, operator, vec![folded]);
        let verdict = tool_result(&lines[0]);
        assert_eq!(verdict["stage"], "approved");
        assert_eq!(verdict["approved_text"], "Kinds are Rust, registered once.");

        let saved =
            store::load(&store::path_of(scratch.root(), &round).expect("path")).expect("round");
        assert_eq!(
            saved.steps().len(),
            4,
            "ask, answer, final, approve: all kept"
        );
        assert_eq!(saved.host, "claude");
        assert_eq!(saved.session, "s1");
    }

    #[test]
    fn approving_with_changes_ends_the_round_in_one_answer() {
        let scratch = Scratch::new();
        let edited = "Kinds are Rust, once each.";
        let operator = Operator {
            script: VecDeque::from([Some(vec![
                FoldStep::Answer {
                    notes: Vec::new(),
                    choice: Some(1),
                    text: edited.to_owned(),
                    note: "this is final".to_owned(),
                    picks: Vec::new(),
                },
                FoldStep::Approve {
                    text: edited.to_owned(),
                    scope: None,
                },
            ])]),
            ..Operator::default()
        };
        let asked = call(
            1,
            "fold_ask",
            json!({"question": "Right?", "choices": ["Yes", "Change it"], "example": "Kinds are Rust."}),
        );
        let lines = drive(&scratch, operator, vec![asked]);
        let result = tool_result(&lines[0]);
        assert_eq!(result["stage"], "approved", "no folding round");
        assert_eq!(result["approved_text"], edited);
        assert_eq!(result["edited"], true);
        assert_eq!(result["choice"], "Change it");
        assert_eq!(result["note"], "this is final");
    }

    #[test]
    fn closing_the_window_ends_the_round_as_closed() {
        let scratch = Scratch::new();
        let operator = Operator {
            script: VecDeque::from([None]),
            ..Operator::default()
        };
        let lines = drive(
            &scratch,
            operator,
            vec![call(1, "fold_ask", json!({"question": "Right?"}))],
        );
        let result = tool_result(&lines[0]);
        assert_eq!(result["stage"], "closed");
        let round = store::load(
            &store::path_of(scratch.root(), result["round"].as_str().expect("id")).expect("path"),
        )
        .expect("round");
        assert_eq!(round.stage(), FoldStage::Closed);
    }

    #[test]
    fn a_wait_answers_pings_honours_a_cancel_and_keeps_other_requests() {
        let scratch = Scratch::new();
        let lines = drive(
            &scratch,
            Operator::default(),
            vec![
                call(1, "fold_ask", json!({"question": "Right?"})),
                request(2, "ping", json!({})),
                request(3, "tools/list", json!({})),
                Incoming::Message(json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/cancelled",
                    "params": {"requestId": 1}
                })),
            ],
        );
        assert_eq!(lines[0]["id"], 2, "the ping is answered during the wait");
        assert_eq!(lines[1]["id"], 1);
        assert_eq!(tool_result(&lines[1])["stage"], "closed");
        assert_eq!(lines[2]["id"], 3, "the queued request is answered after");
    }

    #[test]
    fn bad_calls_come_back_as_tool_errors() {
        let scratch = Scratch::new();
        let lines = drive(
            &scratch,
            Operator::default(),
            vec![
                call(1, "fold_ask", json!({"choices": ["a"]})),
                call(
                    2,
                    "fold_ask",
                    json!({"question": "q", "kind": "permission"}),
                ),
                call(3, "fold_final", json!({"round": "../x", "text": "t"})),
                call(
                    4,
                    "fold_final",
                    json!({"round": "question-1-1", "text": "t"}),
                ),
                call(5, "elsewhere", json!({})),
            ],
        );
        for line in &lines {
            assert_eq!(line["result"]["isError"], true, "{line}");
        }
        assert_eq!(lines.len(), 5);
    }

    /// Any AI asks multiple choice through `fold_ask` and gets the answers
    /// per question, in the same words Claude's own tool would.
    #[test]
    fn a_choices_round_tells_the_ai_each_answer() {
        use dpl_grant::fold::{choices_text, ChoicePick};
        let arguments = json!({
            "question": "Two things",
            "kind": "choices",
            "questions": [
                {"question": "Where?", "header": "Where", "multiSelect": false,
                 "options": [{"label": "Native window"}, {"label": "VS Code panel"}]},
                {"question": "Measure what?", "multiSelect": true,
                 "options": [{"label": "Tokens"}, {"label": "Time"}]}
            ]
        });
        let questions = crate::permission::questions_from(&arguments).expect("reads");
        let mut round = FoldRound::ask(
            FoldAsk {
                pictures: Vec::new(),
                id: "choices-1-1".to_owned(),
                kind: FoldKind::Choices,
                host: "cursor".to_owned(),
                session: "s".to_owned(),
                question: "Two things".to_owned(),
                choices: Vec::new(),
                example: String::new(),
                scopes: Vec::new(),
                questions,
            },
            1,
        )
        .expect("asks");
        let picks = vec![
            ChoicePick {
                picked: vec![0],
                other: String::new(),
            },
            ChoicePick {
                picked: vec![0, 1],
                other: String::new(),
            },
        ];
        let text = choices_text(round.questions(), &picks);
        round
            .apply(
                2,
                FoldStep::Answer {
                    notes: Vec::new(),
                    choice: None,
                    text: text.clone(),
                    note: String::new(),
                    picks,
                },
            )
            .expect("answers");
        round
            .apply(3, FoldStep::Approve { text, scope: None })
            .expect("approves");
        let told = outcome(&round);
        assert_eq!(told["stage"], "answered");
        assert_eq!(told["answers"]["Where?"], "Native window");
        assert_eq!(told["answers"]["Measure what?"], "Tokens, Time");
    }

    /// R326: a picture is an absolute path to a file that is there, checked
    /// before any window opens.
    #[test]
    fn pictures_are_files_on_this_computer() {
        let scratch = Scratch::new();
        let shot = scratch.root().join("reference.png");
        std::fs::write(&shot, b"not decoded here").expect("a file");
        let shot = shot.to_string_lossy().into_owned();
        assert_eq!(
            pictures_from(&json!({"pictures": [shot.clone()]})),
            Ok(vec![shot])
        );
        assert_eq!(pictures_from(&json!({})), Ok(Vec::new()));
        assert!(pictures_from(&json!({"pictures": ["reference.png"]}))
            .is_err_and(|error| error.contains("absolute")));
        let gone = scratch
            .root()
            .join("gone.png")
            .to_string_lossy()
            .into_owned();
        assert!(pictures_from(&json!({"pictures": [gone]}))
            .is_err_and(|error| error.contains("not a file")));
        assert!(pictures_from(&json!({"pictures": "one.png"})).is_err());
    }

    /// R326: the answer carries the notes, each with its picture's path,
    /// its number from 1, its place and its words.
    #[test]
    fn an_answer_carries_the_notes_on_its_pictures() {
        let mut round = FoldRound::ask(
            FoldAsk {
                pictures: vec!["D:/shots/reference.png".to_owned()],
                id: "question-1-1".to_owned(),
                kind: FoldKind::Question,
                host: "claude".to_owned(),
                session: "s".to_owned(),
                question: "Is this layout right?".to_owned(),
                choices: Vec::new(),
                example: "As drawn.".to_owned(),
                scopes: Vec::new(),
                questions: Vec::new(),
            },
            1,
        )
        .expect("asks");
        round
            .apply(
                2,
                FoldStep::Answer {
                    choice: None,
                    text: "As drawn.".to_owned(),
                    note: String::new(),
                    picks: Vec::new(),
                    notes: vec![PictureNote {
                        picture: 0,
                        x: 0.123_456,
                        y: 0.5,
                        text: "the rail is too wide".to_owned(),
                    }],
                },
            )
            .expect("answers");
        let told = outcome(&round);
        assert_eq!(told["stage"], "answered");
        assert_eq!(
            told["notes"],
            json!([{
                "picture": "D:/shots/reference.png",
                "n": 1,
                "x": 0.1235,
                "y": 0.5,
                "text": "the rail is too wide"
            }])
        );
        let plain = FoldRound::ask(
            FoldAsk {
                pictures: Vec::new(),
                id: "question-1-2".to_owned(),
                kind: FoldKind::Question,
                host: "claude".to_owned(),
                session: "s".to_owned(),
                question: "Right?".to_owned(),
                choices: Vec::new(),
                example: String::new(),
                scopes: Vec::new(),
                questions: Vec::new(),
            },
            1,
        )
        .expect("asks");
        assert!(outcome(&plain).get("notes").is_none());
    }
}
