//! The app's driver (plan `ai-drives-the-app` D1): an AI's request from the
//! agent seam (`POST /pilot`) reaches the app's own pilot runtime only once
//! the approval primitive allows it. Reads (a snapshot, the status) answer at
//! once; an action is blocked until a kept grant covers it or the operator
//! allows it on the approval card. Developer-only: the devtools build.

use dpl_coldlight::patterns::grant::{fold_card, FoldAction, FoldDraft};
use dpl_grant::fold::{FoldAsk, FoldKind, FoldRound, FoldStep};
use dpl_grant::{gate, Asker, Gate, Grant, Request, Scope};
use dpl_seam::PilotCall;
use egui_pilot_ai_runtime::protocol::{
    Action, ClientCommand, CommandEnvelope, HandshakeRequest, Locator, RequestId, ServerMessage,
    SessionId, Step, PROTOCOL_VERSION,
};
use egui_pilot_ai_transport::ChannelClient;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Who asks, as the seam's caller declares it.
fn asker(body: &Value) -> Asker {
    let text = |key: &str| {
        body.pointer(&format!("/asker/{key}"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let host = text("host");
    Asker {
        host: if host.is_empty() {
            "an AI".to_owned()
        } else {
            host
        },
        session: text("session"),
        project: None,
    }
}

/// What a body asks the runtime to do. Only reads and runs pass the seam.
pub(crate) fn command(body: &Value) -> Result<ClientCommand, String> {
    let command = body
        .get("command")
        .cloned()
        .ok_or("the body names no command")?;
    let command: ClientCommand =
        serde_json::from_value(command).map_err(|error| format!("the command: {error}"))?;
    match command {
        ClientCommand::Snapshot(_) | ClientCommand::Status | ClientCommand::Run { .. } => {
            Ok(command)
        }
        _ => Err("only snapshot, status and run pass the seam".to_owned()),
    }
}

fn target(locator: &Locator) -> String {
    locator
        .name
        .clone()
        .or_else(|| locator.text.clone())
        .or_else(|| locator.id.as_ref().map(|id| id.to_string()))
        .unwrap_or_else(|| "a control".to_owned())
}

/// One action in the operator's words.
fn describe(action: &Action) -> String {
    match action {
        Action::Click { target: t, .. } => format!("click \u{201c}{}\u{201d}", target(t)),
        Action::DoubleClick { target: t } => format!("double-click \u{201c}{}\u{201d}", target(t)),
        Action::Hover { target: t } => format!("hover over \u{201c}{}\u{201d}", target(t)),
        Action::Fill { target: t, text } => {
            format!(
                "fill \u{201c}{}\u{201d} with \u{201c}{text}\u{201d}",
                target(t)
            )
        }
        Action::Clear { target: t } => format!("clear \u{201c}{}\u{201d}", target(t)),
        Action::Type { target: t, text } => {
            format!(
                "type \u{201c}{text}\u{201d} into \u{201c}{}\u{201d}",
                target(t)
            )
        }
        Action::Press { key, .. } => format!("press {key}"),
        Action::DragTo { source, target: t } => format!(
            "drag \u{201c}{}\u{201d} onto \u{201c}{}\u{201d}",
            target(source),
            target(t)
        ),
        Action::Scroll { delta_y, .. } => format!("scroll by {delta_y}"),
        other => format!("{other:?}"),
    }
}

/// The grant kind of an action, kebab-case with a dot.
fn kind(action: &Action) -> &'static str {
    match action {
        Action::Click { .. } => "app.click",
        Action::DoubleClick { .. } => "app.double-click",
        Action::Hover { .. } => "app.hover",
        Action::Fill { .. } => "app.fill",
        Action::Clear { .. } => "app.clear",
        Action::Type { .. } => "app.type",
        Action::Press { .. } => "app.press",
        Action::DragTo { .. } => "app.drag",
        Action::Scroll { .. } => "app.scroll",
        _ => "app.other",
    }
}

/// The request a run makes: one kind when every action shares it, else a
/// whole flow; and every step, in order, for the card.
pub(crate) fn request_for(command: &ClientCommand, asker: Asker) -> Option<(Request, String)> {
    let ClientCommand::Run { flow, .. } = command else {
        return None;
    };
    let actions: Vec<&Action> = flow
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Action { action } => Some(action),
            _ => None,
        })
        .collect();
    let kinds: Vec<&str> = actions.iter().map(|action| kind(action)).collect();
    let action = match kinds.first() {
        Some(first) if kinds.iter().all(|k| k == first) => (*first).to_owned(),
        Some(_) => "app.flow".to_owned(),
        None => "app.check".to_owned(),
    };
    let lines: Vec<String> = actions
        .iter()
        .enumerate()
        .map(|(index, action)| format!("{}. {}", index + 1, describe(action)))
        .collect();
    let target = lines.join("\n");
    Some((
        Request {
            action,
            target: target.clone(),
            asker,
        },
        if lines.is_empty() {
            "Check the screen (no action)".to_owned()
        } else {
            target
        },
    ))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// The grants folder: `<account>/.userdata/.ai/grants`.
fn grants_dir() -> Option<PathBuf> {
    dpl_roots::try_layout()
        .ok()
        .map(|layout| layout.ai.join("grants"))
}

fn load_grants() -> Vec<Grant> {
    let Some(dir) = grants_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .filter_map(|text| Grant::from_json(&text).ok())
        .collect()
}

/// One action waiting on the operator.
struct Pending {
    call: PilotCall,
    command: ClientCommand,
    request: Request,
    round: FoldRound,
    draft: FoldDraft,
}

pub(crate) struct Drive {
    calls: Receiver<PilotCall>,
    seam: Sender<PilotCall>,
    client: ChannelClient,
    session: SessionId,
    nonce: String,
    build: String,
    greeted: bool,
    next: u64,
    waiting: HashMap<String, Sender<Value>>,
    queue: VecDeque<PilotCall>,
    pending: Option<Pending>,
    grants: Option<Vec<Grant>>,
}

impl Drive {
    /// The driver for one runtime. A forwarder thread wakes the UI when the
    /// seam hands over a call, so an idle window still answers.
    pub(crate) fn new(
        ctx: &egui::Context,
        client: ChannelClient,
        session: SessionId,
        nonce: String,
        build: &str,
    ) -> Self {
        let (seam, from_seam) = mpsc::channel::<PilotCall>();
        let (to_ui, calls) = mpsc::channel::<PilotCall>();
        let repaint = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("dpl-drive".into())
            .spawn(move || {
                while let Ok(call) = from_seam.recv() {
                    if to_ui.send(call).is_err() {
                        return;
                    }
                    repaint.request_repaint();
                }
            });
        if let Err(error) = spawned {
            tracing::error!(%error, "the driver's forwarder did not start");
        }
        Self {
            calls,
            seam,
            client,
            session,
            nonce,
            build: build.to_owned(),
            greeted: false,
            next: 0,
            waiting: HashMap::new(),
            queue: VecDeque::new(),
            pending: None,
            grants: None,
        }
    }

    /// Where the seam hands this driver its calls.
    pub(crate) fn calls(&self) -> Sender<PilotCall> {
        self.seam.clone()
    }

    fn send(&mut self, command: ClientCommand) -> Result<String, String> {
        self.next += 1;
        let id = format!("drive-{}", self.next);
        self.client
            .try_send(CommandEnvelope {
                request_id: RequestId::new(id.clone()),
                session: self.session.clone(),
                command,
            })
            .map_err(|error| error.to_string())?;
        Ok(id)
    }

    fn forward(&mut self, ctx: &egui::Context, command: ClientCommand, reply: Sender<Value>) {
        match self.send(command) {
            Ok(id) => {
                self.waiting.insert(id, reply);
                ctx.request_repaint();
            }
            Err(error) => {
                let _ = reply.send(json!({"status": "error", "error": error}));
            }
        }
    }

    fn take_call(&mut self) -> Option<PilotCall> {
        self.queue
            .pop_front()
            .or_else(|| self.calls.try_recv().ok())
    }

    /// One frame: greet the runtime, pass its answers back, route new calls,
    /// and paint the approval card while one waits.
    pub(crate) fn frame(&mut self, ctx: &egui::Context) {
        if !self.greeted {
            let greeting = ClientCommand::Handshake(HandshakeRequest {
                protocol: PROTOCOL_VERSION,
                build: self.build.clone(),
                session_nonce: self.nonce.clone(),
                required_capabilities: Vec::new(),
                trace_level: Default::default(),
            });
            self.greeted = self.send(greeting).is_ok();
        }
        while let Ok(Some(message)) = self.client.try_receive() {
            if let ServerMessage::Response { envelope } = message {
                if let Some(reply) = self.waiting.remove(envelope.request_id.0.as_str()) {
                    let answer = serde_json::to_value(&envelope.outcome).unwrap_or_else(
                        |error| json!({"status": "error", "error": error.to_string()}),
                    );
                    let _ = reply.send(answer);
                }
            }
        }
        while self.pending.is_none() {
            let Some(call) = self.take_call() else {
                break;
            };
            self.route(ctx, call);
        }
        if self.pending.is_some() {
            self.paint(ctx);
        }
        if !self.waiting.is_empty() {
            // The runtime acts over frames; keep them coming until it answers.
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn route(&mut self, ctx: &egui::Context, call: PilotCall) {
        let command = match command(&call.body) {
            Ok(command) => command,
            Err(error) => {
                let _ = call.reply.send(json!({"status": "error", "error": error}));
                return;
            }
        };
        let asker = asker(&call.body);
        let Some((request, shown)) = request_for(&command, asker) else {
            // A read: no card.
            self.forward(ctx, command, call.reply);
            return;
        };
        let grants = self.grants.get_or_insert_with(load_grants);
        if let Gate::Granted(grant) = gate(grants, &request) {
            tracing::info!(grant, action = %request.action, "drive: allowed by a kept grant");
            self.forward(ctx, command, call.reply);
            return;
        }
        let asked = FoldRound::ask(
            FoldAsk {
                id: format!("grant-request-{}", now_ms()),
                kind: FoldKind::Permission,
                host: request.asker.host.clone(),
                session: request.asker.session.clone(),
                question: format!("{} wants to act in DevPULSE", request.asker.host),
                choices: Vec::new(),
                example: shown,
                scopes: vec![Scope::Once, Scope::Session, Scope::Always],
            },
            now_ms(),
        );
        match asked {
            Ok(round) => {
                let draft = FoldDraft::new(&round);
                self.pending = Some(Pending {
                    call,
                    command,
                    request,
                    round,
                    draft,
                });
                ctx.request_repaint();
            }
            Err(error) => {
                let _ = call
                    .reply
                    .send(json!({"status": "error", "error": error.to_string()}));
            }
        }
    }

    fn paint(&mut self, ctx: &egui::Context) {
        let mut action = None;
        if let Some(pending) = self.pending.as_mut() {
            egui::Modal::new(egui::Id::new("dpl-drive-approval")).show(ctx, |ui| {
                ui.set_width(720.0);
                ui.set_min_height(380.0);
                action = fold_card(ui, &pending.round, &mut pending.draft);
            });
        }
        let Some(action) = action else {
            return;
        };
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        match action {
            FoldAction::Approve(scope) => {
                let scope = scope.unwrap_or(Scope::Once);
                let _ = pending.round.apply(
                    now_ms(),
                    FoldStep::Approve {
                        text: pending.round.current_text().to_owned(),
                        scope: Some(scope),
                    },
                );
                if scope != Scope::Once {
                    self.keep(&pending.request, scope);
                }
                self.forward(ctx, pending.command, pending.call.reply);
            }
            FoldAction::Reject => {
                let note = pending.draft.note.trim().to_owned();
                let _ = pending.call.reply.send(json!({
                    "status": "refused",
                    "note": note,
                    "next": "The operator said no. Do not retry this action; their note says why."
                }));
            }
            FoldAction::Send | FoldAction::ApproveEdited => {
                // A permission card offers neither; keep it open.
                self.pending = Some(pending);
            }
        }
        ctx.request_repaint();
    }

    /// Keeps a grant the operator gave, in `.userdata/.ai/grants/<id>.json`.
    fn keep(&mut self, request: &Request, scope: Scope) {
        let id = format!("grant-{}-{}", now_ms(), self.next);
        let Ok(grant) = Grant::keep(request, scope, &id, now_ms()) else {
            return;
        };
        if let Some(dir) = grants_dir() {
            if let Err(error) = dpl_doc::save_json(&dir, &format!("{id}.json"), &grant) {
                tracing::error!(%error, "drive: the grant was not kept");
            }
        }
        self.grants.get_or_insert_with(Vec::new).push(grant);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(steps: Value) -> Value {
        json!({
            "asker": {"host": "claude", "session": "s1"},
            "command": {"type": "run", "run_id": "r1", "flow": {"id": "drive", "steps": steps}}
        })
    }

    #[test]
    fn only_reads_and_runs_pass_the_seam() {
        assert!(command(&json!({"command": {"type": "status"}})).is_ok());
        assert!(command(&json!({"command": {"type": "snapshot"}})).is_ok());
        assert!(command(&run(json!([]))).is_ok());
        assert!(command(&json!({"command": {"type": "stop"}})).is_err());
        assert!(command(&json!({"command": {"type": "capture", "name": "x"}})).is_err());
        assert!(command(&json!({})).is_err());
    }

    #[test]
    fn a_run_becomes_one_request_named_in_plain_words() {
        let body = run(json!([
            {"kind": "action", "action": {"type": "click", "target": {"name": "Save"}}},
            {"kind": "action", "action": {"type": "click", "target": {"id": "shell/rail/library"}}}
        ]));
        let command = command(&body).expect("a run");
        let (request, shown) = request_for(&command, asker(&body)).expect("an action");
        assert_eq!(request.action, "app.click");
        assert_eq!(request.asker.host, "claude");
        assert_eq!(request.asker.session, "s1");
        assert_eq!(
            shown,
            "1. click \u{201c}Save\u{201d}\n2. click \u{201c}shell/rail/library\u{201d}"
        );
    }

    #[test]
    fn mixed_actions_are_one_flow_and_reads_need_no_card() {
        let body = run(json!([
            {"kind": "action", "action": {"type": "click", "target": {"name": "Title"}}},
            {"kind": "action", "action": {"type": "fill", "target": {"name": "Title"}, "text": "Hello"}}
        ]));
        let (request, shown) =
            request_for(&command(&body).expect("a run"), asker(&body)).expect("an action");
        assert_eq!(request.action, "app.flow");
        assert!(shown.contains("fill \u{201c}Title\u{201d} with \u{201c}Hello\u{201d}"));
        let read = command(&json!({"command": {"type": "snapshot"}})).expect("a read");
        assert!(request_for(&read, asker(&json!({}))).is_none());
        assert_eq!(asker(&json!({})).host, "an AI");
    }
}
