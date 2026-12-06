//! The AGENT SEAM (R1v) — axum signals to HTTP endpoints.
//!
//! A localhost-only HTTP server bridging the typed `Fabric` (tokio
//! broadcast) ↔ HTTP, so chat seats (Claude / Codex / Grok) can observe and
//! drive the app: `GET /state` (where we are + the whole route registry),
//! `POST /command` (validated asks — an unknown route is refused BY NAME,
//! doctor-style, never invented), `GET /signals` (every shell event as an
//! SSE stream). The server runs on its own thread with its own runtime —
//! the egui thread is never touched. The fabric stays serde-free by design;
//! every wire shape lives HERE.
//!
//! R1w adds the COMP-DOCUMENT surface: `GET /comps` (the inbox census),
//! `GET /comp?dir=` (document + live doctor report), `POST /comp` (the
//! DOCTOR-GATED write — an invalid comp is refused with every issue named
//! and nothing touches disk), and `POST /command {"cmd":"render"}` +
//! `GET /render?dir=` (the ffmpeg stitch, off-thread, polled). Every rel
//! dir is JAILED inside the content root; renders only ever write the NEW
//! `render.mp4` — sources are never mutated.
//!
//! Security boundary (plan `ai-drives-the-app` §4.1, closing Known broken
//! 19): the bind is `127.0.0.1` only, and every request must carry this
//! launch's token (`Authorization: Bearer <token>`), which the app writes
//! only to its own `.userdata/seam.json` with the bound port. A request with
//! a browser `Origin`, or a `Host` that is not loopback, is refused, so no web
//! page can reach the seam through DNS rebinding.

use axum::extract::{Query, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use dpl_comp::Composition;
use dpl_estate::{Estate, Tree, KEY_SHELL_ROUTE, KEY_WIREDFRONT_LAST_COMP};
use dpl_fabric::{
    AiEvent, BuildEvent, CaptureEvent, CoachActor, CoachEvent, Fabric, IntentEvent, JobEvent,
    ProviderEvent, ShellEvent, Stamped,
};
use dpl_hub::{HubSpec, Route};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

/// The route REGISTRY — the only door from owned HTTP strings into
/// `'static` routes. Built from the same `HubSpec`s the shell registers,
/// so the seam can never name a surface the app doesn't have.
pub struct Registry {
    hubs: Vec<&'static HubSpec>,
}

impl Registry {
    pub fn new(hubs: Vec<&'static HubSpec>) -> Self {
        Self { hubs }
    }

    /// `"hub/sub"` → a real `Route`, or a refusal naming exactly what is
    /// unknown (the doctor law: refuse by name, never invent).
    pub fn resolve(&self, path: &str) -> Result<Route, String> {
        let Some((h, s)) = path.split_once('/') else {
            return Err(format!("route must be \"hub/sub\", got: {path}"));
        };
        let Some(spec) = self.hubs.iter().find(|x| x.id.0 == h) else {
            return Err(format!("unknown hub: {h}"));
        };
        let Some(sub) = spec.subroutes.iter().find(|x| x.id.0 == s) else {
            return Err(format!("unknown subroute: {h}/{s}"));
        };
        Ok(Route {
            hub: spec.id,
            sub: sub.id,
        })
    }

    /// The registry as wire JSON — what an agent reads to learn the map.
    fn hubs_json(&self) -> Value {
        Value::Array(
            self.hubs
                .iter()
                .map(|spec| {
                    json!({
                        "id": spec.id.0,
                        "label": spec.label,
                        "subs": spec.subroutes.iter().map(|s| json!({
                            "id": s.id.0,
                            "label": s.label,
                            "blurb": s.blurb,
                        })).collect::<Vec<_>>(),
                    })
                })
                .collect(),
        )
    }
}

/// `Route` on the wire: the same `"hub/sub"` string the CLI `--route`
/// flag speaks — one route grammar everywhere.
fn route_str(r: &Route) -> String {
    format!("{}/{}", r.hub.0, r.sub.0)
}

/// One shell event as wire JSON — the ENVELOPE (signal-doctrine law 4:
/// `domain` + `type` + payload; shell events are unstamped, the stamped
/// domains add `seq`/`ms`). Every variant is covered — a new fabric
/// variant fails compilation here instead of silently vanishing from SSE.
pub fn event_json(ev: &ShellEvent) -> Value {
    match ev {
        ShellEvent::RouteChanged { route } => {
            json!({"domain": "shell", "type": "route-changed", "route": route_str(route)})
        }
        ShellEvent::ViziwizSummon => json!({"domain": "shell", "type": "viziwiz-summon"}),
        ShellEvent::FullBleedRequest(on) => {
            json!({"domain": "shell", "type": "full-bleed", "on": on})
        }
        ShellEvent::NavigateRequest { route } => {
            json!({"domain": "shell", "type": "navigate-request", "route": route_str(route)})
        }
        ShellEvent::WindowRequest { target, .. } => {
            json!({"domain": "shell", "type": "window-request", "target": target.0})
        }
    }
}

/// One stamped capture signal in the envelope. camelCase payload —
/// exhaustive match: a new kind fails compilation here.
pub fn capture_json(st: &Stamped<CaptureEvent>) -> Value {
    let mut v = match &st.ev {
        CaptureEvent::Started { mode, target } => {
            json!({"type": "started", "mode": mode, "target": target})
        }
        CaptureEvent::Saved {
            rel_path,
            kind,
            name,
            location,
            source,
        } => json!({
            "type": "saved", "relPath": rel_path, "kind": kind,
            "name": name, "location": location, "source": source,
        }),
        CaptureEvent::Failed { error } => json!({"type": "failed", "error": error}),
        CaptureEvent::InboxChanged => json!({"type": "inboxChanged"}),
        CaptureEvent::PaletteVisibility { visible } => {
            json!({"type": "paletteVisibility", "visible": visible})
        }
        CaptureEvent::Recording { on, count } => {
            json!({"type": "recording", "on": on, "count": count})
        }
        CaptureEvent::Skipped { reason } => {
            json!({"type": "skipped", "reason": reason})
        }
    };
    v["domain"] = json!("capture");
    v["seq"] = json!(st.seq);
    v["ms"] = json!(st.ms);
    v
}

/// One stamped job transition in the envelope.
pub fn job_json(st: &Stamped<JobEvent>) -> Value {
    let mut v = match &st.ev {
        JobEvent::Queued { job, label } => {
            json!({"type": "queued", "job": job.0, "label": label})
        }
        JobEvent::Done { job, out } => json!({"type": "done", "job": job.0, "out": out}),
        JobEvent::Failed { job, error } => {
            json!({"type": "failed", "job": job.0, "error": error})
        }
    };
    v["domain"] = json!("jobs");
    v["seq"] = json!(st.seq);
    v["ms"] = json!(st.ms);
    v
}

/// One redacted provider lifecycle fact in the envelope.
pub fn provider_json(st: &Stamped<ProviderEvent>) -> Value {
    let mut v = match &st.ev {
        ProviderEvent::Selected { provider } => {
            json!({"type": "selected", "provider": provider.0})
        }
        ProviderEvent::ProfileConfigured {
            provider,
            profile_key,
        } => json!({
            "type": "profileConfigured", "provider": provider.0,
            "profileKey": profile_key
        }),
        ProviderEvent::ActivationRequested { provider, attempt } => json!({
            "type": "activationRequested", "provider": provider.0, "attempt": attempt.0
        }),
        ProviderEvent::ClientStarted {
            provider,
            attempt,
            client_version,
        } => json!({
            "type": "clientStarted", "provider": provider.0, "attempt": attempt.0,
            "clientVersion": client_version
        }),
        ProviderEvent::DeviceCodeReceived {
            provider,
            attempt,
            code_len,
        } => json!({
            "type": "deviceCodeReceived", "provider": provider.0,
            "attempt": attempt.0, "codeLength": code_len
        }),
        ProviderEvent::CodeCopied { provider, attempt } => json!({
            "type": "codeCopied", "provider": provider.0, "attempt": attempt.0
        }),
        ProviderEvent::SystemBrowserDispatched { provider, attempt } => json!({
            "type": "systemBrowserDispatched", "provider": provider.0,
            "attempt": attempt.0
        }),
        ProviderEvent::AuthorizationCompleted { provider, attempt } => json!({
            "type": "authorizationCompleted", "provider": provider.0, "attempt": attempt.0
        }),
        ProviderEvent::RuntimeStarted { provider, attempt } => json!({
            "type": "runtimeStarted", "provider": provider.0, "attempt": attempt.0
        }),
        ProviderEvent::VerificationRetryScheduled {
            provider,
            attempt,
            retry_index,
            max_retries,
            delay_ms,
        } => json!({
            "type": "verificationRetryScheduled", "provider": provider.0,
            "attempt": attempt.0, "retryIndex": retry_index,
            "maxRetries": max_retries, "delayMs": delay_ms
        }),
        ProviderEvent::Ready {
            provider,
            attempt,
            client_version,
            auth_method,
        } => json!({
            "type": "ready", "provider": provider.0, "attempt": attempt.0,
            "clientVersion": client_version, "authMethod": auth_method
        }),
        ProviderEvent::Failed {
            provider,
            attempt,
            stage,
            class,
            retryable,
        } => json!({
            "type": "failed", "provider": provider.0, "attempt": attempt.0,
            "stage": stage.label(), "class": class.label(), "retryable": retryable
        }),
        ProviderEvent::Cancelled { provider, attempt } => json!({
            "type": "cancelled", "provider": provider.0, "attempt": attempt.0
        }),
        ProviderEvent::Expired { provider, attempt } => json!({
            "type": "expired", "provider": provider.0, "attempt": attempt.0
        }),
    };
    v["domain"] = json!("providers");
    v["seq"] = json!(st.seq);
    v["ms"] = json!(st.ms);
    v
}

/// One BUILD-domain fact in the envelope (W10 — slide placement).
pub fn build_json(st: &Stamped<BuildEvent>) -> Value {
    let mut v = match &st.ev {
        BuildEvent::SlidePlaced {
            show,
            episode,
            chapter,
            slide,
        } => json!({
            "type": "slidePlaced",
            "show": show,
            "episode": episode,
            "chapter": chapter,
            "slide": slide,
        }),
        BuildEvent::EpisodeChanged { show, episode } => json!({
            "type": "episodeChanged",
            "show": show,
            "episode": episode,
        }),
        BuildEvent::CardStarted { slide } => json!({
            "type": "cardStarted",
            "slide": slide,
        }),
        BuildEvent::CardAdded { slide, node, kind } => json!({
            "type": "cardAdded",
            "slide": slide,
            "node": node,
            "kind": kind,
        }),
        BuildEvent::CardStyled {
            slide,
            node,
            kind,
            preset,
        } => json!({
            "type": "cardStyled",
            "slide": slide,
            "node": node,
            "kind": kind,
            "preset": preset,
        }),
        BuildEvent::CardAxisChanged { slide, node, axis } => json!({
            "type": "cardAxisChanged",
            "slide": slide,
            "node": node,
            "axis": axis,
        }),
        BuildEvent::CardSaved {
            show,
            episode,
            slide,
        } => json!({
            "type": "cardSaved",
            "show": show,
            "episode": episode,
            "slide": slide,
        }),
    };
    v["domain"] = json!("build");
    v["seq"] = json!(st.seq);
    v["ms"] = json!(st.ms);
    v
}

/// One COACH-domain fact in the envelope (Phase 1.5 — the coach speaks on
/// the record): touchpoint lifecycle from the operator coach.
pub fn coach_json(st: &Stamped<CoachEvent>) -> Value {
    let actor_str = |actor: &CoachActor| match actor {
        CoachActor::Operator => "operator",
        CoachActor::Agent => "agent",
        CoachActor::App => "app",
    };
    let mut v = match &st.ev {
        CoachEvent::Armed { coach_id } => json!({"type": "armed", "coachId": coach_id}),
        CoachEvent::Mounted { coach_id } => json!({"type": "mounted", "coachId": coach_id}),
        CoachEvent::Triggered {
            coach_id,
            trigger,
            actor,
        } => json!({
            "type": "triggered", "coachId": coach_id,
            "trigger": trigger, "actor": actor_str(actor),
        }),
        CoachEvent::Satisfied { coach_id } => json!({"type": "satisfied", "coachId": coach_id}),
        CoachEvent::Unmounted { coach_id, reason } => {
            json!({"type": "unmounted", "coachId": coach_id, "reason": reason})
        }
    };
    v["domain"] = json!("coach");
    v["seq"] = json!(st.seq);
    v["ms"] = json!(st.ms);
    v
}

/// One INTENT-domain fact in the envelope — privileged-mode transitions and
/// their refusals, the operator intent gate's audit trail.
pub fn intent_json(st: &Stamped<IntentEvent>) -> Value {
    let mut v = match &st.ev {
        IntentEvent::DeterminismChanged { mode, cause } => {
            let mode = match mode {
                dpl_intent::DeterminismMode::Behavioral => "behavioral",
                dpl_intent::DeterminismMode::Strict => "strict",
            };
            let cause = cause.map(|cause| match cause {
                dpl_intent::StrictCause::Operator(dpl_intent::IntentChannel::UiAcknowledged) => {
                    "ui-acknowledged"
                }
                dpl_intent::StrictCause::Operator(dpl_intent::IntentChannel::SlashCommand) => {
                    "slash-command"
                }
                dpl_intent::StrictCause::Evidence => "evidence",
            });
            json!({"type": "determinismChanged", "mode": mode, "cause": cause})
        }
        IntentEvent::IntentRefused { action, reason } => {
            json!({"type": "intentRefused", "action": action, "reason": reason})
        }
    };
    v["domain"] = json!("intent");
    v["seq"] = json!(st.seq);
    v["ms"] = json!(st.ms);
    v
}

/// The AI domain's envelope.
///
/// Doctrine law 4 — ONE envelope: the body fields here are the same set
/// `dpl_ledger::row_ai` writes to Parquet, so an agent watching `/signals`
/// and a query over the ledger see the same facts under the same names.
/// `call` rides every row so the four facts of one call join without a
/// self-join. Message content is absent by construction.
pub fn ai_json(st: &Stamped<AiEvent>) -> Value {
    let call = st.ev.call().0;
    let mut v = match &st.ev {
        AiEvent::CallStarted {
            provider,
            model,
            origin,
            observation,
            ..
        } => json!({
            "type": "callStarted",
            "observation": observation.label(),
            "provider": provider.0,
            "model": model,
            "surface": origin.surface,
            "hub": origin.route.map(|r| r.hub.0),
            "sub": origin.route.map(|r| r.sub.0),
            "subject": origin.subject,
        }),
        AiEvent::FirstToken { ttft_ms, .. } => json!({
            "type": "firstToken",
            "ttft_ms": ttft_ms,
        }),
        AiEvent::CallFinished {
            tokens_in,
            cache_read,
            cache_write,
            tokens_out,
            total_tokens,
            context_used,
            context_size,
            cost_micros,
            duration_ms,
            outcome,
            ..
        } => json!({
            "type": "callFinished",
            "tokens_in": tokens_in,
            "cache_read": cache_read,
            "cache_write": cache_write,
            "tokens_out": tokens_out,
            "total_tokens": total_tokens,
            "context_used": context_used,
            "context_size": context_size,
            "cost_micros": cost_micros,
            "duration_ms": duration_ms,
            "outcome": outcome.label(),
            "failure": outcome.failure().map(|f| f.label()),
        }),
        AiEvent::Disposition { kept, target, .. } => json!({
            "type": "disposition",
            "kept": kept,
            "target": target,
        }),
    };
    v["call"] = json!(call);
    v["domain"] = json!("ai");
    v["seq"] = json!(st.seq);
    v["ms"] = json!(st.ms);
    v
}

/// The seam's shared state: the one fabric, the registry, the last route
/// the seam HEARD arrive (RouteChanged is the truth of arrival), the
/// content root every rel dir is JAILED inside, the optional estate
/// (durable route + lastComp), and the render jobs.
pub struct SeamState {
    fabric: Fabric,
    registry: Registry,
    last_route: Mutex<Option<Route>>,
    root: PathBuf,
    /// Ring-0 estate — None when open failed; never invents durability.
    estate: Option<Arc<Estate>>,
    /// rel dir → the render's job on the fabric's JobBoard — the board is
    /// the status truth `GET /render` answers from.
    renders: Mutex<HashMap<String, dpl_fabric::JobId>>,
    /// This launch's token; every request carries it.
    token: String,
    /// Where `POST /pilot` hands an AI's drive request to the app's UI
    /// thread. Absent unless the app attached a driver (the devtools build).
    pilot: Mutex<Option<std::sync::mpsc::Sender<PilotCall>>>,
}

/// One drive request from an AI (plan `ai-drives-the-app` D1): the body as
/// sent, and where the app's answer goes. The app decides, through the
/// approval primitive, before anything acts.
pub struct PilotCall {
    pub body: Value,
    pub reply: std::sync::mpsc::Sender<Value>,
    /// When the seam stops waiting. An answer after it reaches no one, so
    /// the app closes the call's card then.
    pub deadline: std::time::Instant,
}

/// How long a drive request may wait: the operator decides on a card first.
const PILOT_WAIT: std::time::Duration = std::time::Duration::from_secs(15 * 60);

impl SeamState {
    /// Attaches the app's driver: `POST /pilot` answers from now on.
    pub fn attach_pilot(&self, sender: std::sync::mpsc::Sender<PilotCall>) {
        *self.pilot.lock().expect("seam pilot") = Some(sender);
    }
}

/// `POST /pilot`: an AI's request to see or act on the app, answered by the
/// app's UI thread. The wait runs off the async workers.
async fn post_pilot(State(s): State<Shared>, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    let sender = s.pilot.lock().expect("seam pilot").clone();
    let Some(sender) = sender else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"error": "driving the app is not in this build"})),
        );
    };
    let (reply, answer) = std::sync::mpsc::channel();
    let deadline = std::time::Instant::now() + PILOT_WAIT;
    if sender
        .send(PilotCall {
            body,
            reply,
            deadline,
        })
        .is_err()
    {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error": "the app is not listening"})),
        );
    }
    match tokio::task::spawn_blocking(move || answer.recv_timeout(PILOT_WAIT)).await {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)),
        Ok(Err(_)) => (
            StatusCode::GATEWAY_TIMEOUT,
            Json(json!({"error": "the app did not answer in time"})),
        ),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": error.to_string()})),
        ),
    }
}

/// A token for one launch: 256 bits from four OS-seeded hashers, the
/// workspace's one entropy source (`dpl-doc`'s ids, `dpl-roots`).
fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..4u64)
        .map(|part| {
            let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
            hasher.write_u64(part);
            hasher.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_nanos()),
            );
            hasher.write_u32(std::process::id());
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

/// Compares two tokens in time that does not depend on where they differ.
fn same_token(given: &str, token: &str) -> bool {
    given.len() == token.len()
        && given
            .bytes()
            .zip(token.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

/// The request check: loopback host, no browser origin, this launch's token.
async fn guard(State(s): State<Shared>, request: Request, next: Next) -> axum::response::Response {
    use axum::response::IntoResponse;
    let headers = request.headers();
    if headers.contains_key(header::ORIGIN) {
        return (
            StatusCode::FORBIDDEN,
            "a browser origin may not use the agent seam",
        )
            .into_response();
    }
    let loopback = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .is_some_and(|host| {
            let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
            name == "127.0.0.1" || name == "localhost"
        });
    if !loopback {
        return (
            StatusCode::FORBIDDEN,
            "the agent seam answers loopback only",
        )
            .into_response();
    }
    let authorized = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|given| same_token(given, &s.token));
    if !authorized {
        return (
            StatusCode::UNAUTHORIZED,
            "the agent seam needs this launch's token (.userdata/seam.json)",
        )
            .into_response();
    }
    next.run(request).await
}

type Shared = Arc<SeamState>;

/// The dir JAIL: a forward-slash rel path resolves component-wise inside
/// the content root, or is refused by name — `..`, absolute paths, and
/// drive-letter tricks never escape (the index dump-jail's spirit).
fn jail(root: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty() {
        return Err("dir must not be empty".into());
    }
    let mut out = root.to_path_buf();
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." || seg.contains(['\\', ':']) {
            return Err(format!("dir escapes the content root: {rel}"));
        }
        out.push(seg);
    }
    Ok(out)
}

/// The first free `inbox/comp-N` rel dir — the same convention the
/// editor's Save mints, so agent-born and operator-born comps colocate.
fn fresh_comp_rel(root: &Path) -> String {
    (1..)
        .map(|n| format!("comp-{n}"))
        .find(|name| !root.join("inbox").join(name).exists())
        .map(|name| format!("inbox/{name}"))
        .expect("unbounded")
}

/// The three endpoints on one router — also the unit-test seam (tower
/// oneshot drives this without a socket).
pub fn router(state: Shared) -> Router {
    Router::new()
        .route("/state", get(get_state))
        .route("/command", post(post_command))
        .route("/signals", get(get_signals))
        .route("/comps", get(get_comps))
        .route("/comp", get(get_comp).post(post_comp))
        .route("/render", get(get_render))
        .route("/pilot", post(post_pilot))
        .route_layer(middleware::from_fn_with_state(Arc::clone(&state), guard))
        .with_state(state)
}

/// Writes `{schema, port, token, pid}` where only this account can read it:
/// a client finds the seam, and proves it may use it, from this file alone.
fn write_token_file(path: &Path, port: u16, token: &str) -> Result<(), String> {
    let body = json!({
        "schema": "dpl.seam/1",
        "port": port,
        "token": token,
        "pid": std::process::id(),
    });
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(&body).map_err(|e| e.to_string())?
    );
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Build the shared state (public so tests and the app share one path).
/// `root` is the content root every rel dir is jailed inside.
/// `estate` is the Ring-0 durable store (None = open failed / drills).
/// `seed` is the shell's current route at spawn (preferred over hydrate)
/// so a RouteChanged published before the fold task subscribed is not lost.
pub fn seam_state(
    fabric: Fabric,
    registry: Registry,
    root: PathBuf,
    estate: Option<Arc<Estate>>,
    seed: Option<Route>,
) -> Shared {
    seam_state_with_token(fabric, registry, root, estate, seed, new_token())
}

fn seam_state_with_token(
    fabric: Fabric,
    registry: Registry,
    root: PathBuf,
    estate: Option<Arc<Estate>>,
    seed: Option<Route>,
    token: String,
) -> Shared {
    let last = seed.or_else(|| hydrated_route(estate.as_deref(), &registry));
    if let (Some(est), Some(route)) = (estate.as_ref(), last.as_ref()) {
        persist_shell_route(est, route);
    }
    Arc::new(SeamState {
        fabric,
        registry,
        last_route: Mutex::new(last),
        root,
        estate,
        renders: Mutex::new(HashMap::new()),
        token,
        pilot: Mutex::new(None),
    })
}

/// Read `shell/route` from the estate and resolve it through the registry.
/// Unknown or corrupt values are discarded — never invented.
pub fn hydrated_route(estate: Option<&Estate>, registry: &Registry) -> Option<Route> {
    let estate = estate?;
    let path: String = estate
        .get_json(Tree::State, KEY_SHELL_ROUTE)
        .ok()
        .flatten()?;
    registry.resolve(&path).ok()
}

fn persist_shell_route(estate: &Estate, route: &Route) {
    let path = route_str(route);
    if let Err(e) = estate.put_json(Tree::State, KEY_SHELL_ROUTE, &path) {
        tracing::warn!(%e, "estate put shell/route failed");
        return;
    }
    if let Err(e) = estate.persist() {
        tracing::warn!(%e, "estate persist shell/route failed");
    }
}

async fn get_state(State(s): State<Shared>) -> Json<Value> {
    let route = s
        .last_route
        .lock()
        .expect("seam route")
        .as_ref()
        .map(route_str);
    let last_comp = s.estate.as_ref().and_then(|e| {
        e.get_json::<String>(Tree::State, KEY_WIREDFRONT_LAST_COMP)
            .ok()
            .flatten()
    });
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "route": route,
        "estate": s.estate.is_some(),
        "lastComp": last_comp,
        "hubs": s.registry.hubs_json(),
        "registry": json!({ "providers": roster_json(&s.fabric) }),
    }))
}

/// THE ROSTER as wire JSON — what an agent reads to learn which experts
/// exist. An agent that cannot see the capability registry cannot route to
/// it (ADR-017 §3).
///
/// Hand-written rather than derived, exactly like `hubs_json` and
/// `event_json`: the fabric stays serde-free by design (this file's own
/// header), so the wire shape is owned HERE and the fabric owes it nothing.
/// Capabilities go out as stable slugs, never the human label.
fn roster_json(fabric: &Fabric) -> Value {
    Value::Array(
        fabric
            .provider_roster()
            .iter()
            .map(|p| {
                json!({
                    "id": p.id.0,
                    "label": p.label,
                    "activated": p.activated,
                    "note": p.note,
                    "capabilities": p
                        .capabilities
                        .iter()
                        .map(|c| c.slug())
                        .collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// The validated command door. Refusals are 422 with the issues NAMED —
/// an agent can read exactly why and correct itself. Success carries the
/// status + any extra payload fields.
fn handle_command(s: &Shared, body: &Value) -> Result<(StatusCode, Value), Vec<String>> {
    match body.get("cmd").and_then(|c| c.as_str()) {
        Some("navigate") => {
            let Some(path) = body.get("route").and_then(|r| r.as_str()) else {
                return Err(vec!["navigate needs a \"route\" string".into()]);
            };
            let route = s.registry.resolve(path).map_err(|e| vec![e])?;
            s.fabric
                .publish_shell(ShellEvent::NavigateRequest { route });
            Ok((StatusCode::OK, json!({})))
        }
        Some("viziwiz-summon") => {
            s.fabric.publish_shell(ShellEvent::ViziwizSummon);
            Ok((StatusCode::OK, json!({})))
        }
        Some("render") => start_render(s, body),
        Some(other) => Err(vec![format!("unknown cmd: {other}")]),
        None => Err(vec!["missing \"cmd\"".into()]),
    }
}

/// Kick the ffmpeg stitch render OFF-thread (the editor's Render chip,
/// over HTTP): the comp must load AND pass the doctor, every clip rel must
/// stay in jail, one render per comp at a time. Output is always the NEW
/// `<dir>/render.mp4` — sources are never mutated.
fn start_render(s: &Shared, body: &Value) -> Result<(StatusCode, Value), Vec<String>> {
    let Some(rel) = body.get("dir").and_then(|r| r.as_str()) else {
        return Err(vec!["render needs a \"dir\" string".into()]);
    };
    let dir = jail(&s.root, rel).map_err(|e| vec![e])?;
    // ST2b: no render into a library that is unplugged.
    let dir = dpl_comp::writable(&dir).map_err(|e| vec![e.to_string()])?;
    let comp = dpl_comp::load(&dir).map_err(|e| vec![format!("load {rel}: {e}")])?;
    let issues = dpl_comp::validate(&comp);
    if !issues.is_empty() {
        return Err(issues
            .iter()
            .map(|i| format!("{}: {}", i.path, i.message))
            .collect());
    }
    let mut clips = Vec::new();
    for layer in comp.tracks.iter().flat_map(|t| t.layers.iter()) {
        if let dpl_comp::Source::Artifact { rel: clip_rel } = &layer.source {
            let path = jail(&s.root, clip_rel).map_err(|e| vec![e])?;
            clips.push(dpl_engine_media::StitchClip {
                still: dpl_engine_media::is_still(&path),
                path,
                in_pt: layer.in_pt,
                out_pt: layer.out_pt,
            });
        }
    }
    if clips.is_empty() {
        return Err(vec![format!("no playable clips to render in {rel}")]);
    }
    let out = dir.join("render.mp4");
    let (w, h, fps) = (comp.w, comp.h, comp.fps);
    let state = Arc::clone(s);
    let key = rel.to_string();
    // Agent-driven renders signal like operator ones (signal-doctrine
    // law 3: EVERY mutation) — jobs transitions + Saved via SSE. The
    // JobBoard row is the polled status GET /render reads.
    let job = {
        let mut renders = s.renders.lock().expect("seam renders");
        if renders
            .get(rel)
            .and_then(|id| s.fabric.job(*id))
            .is_some_and(|r| r.running())
        {
            return Err(vec![format!("render already running for {rel}")]);
        }
        let job = s.fabric.mint_job();
        renders.insert(rel.to_string(), job);
        job
    };
    state.fabric.publish_job(dpl_fabric::JobEvent::Queued {
        job,
        label: format!("render {key}"),
    });
    std::thread::Builder::new()
        .name("dpl-seam-render".into())
        .spawn(move || {
            let result = dpl_engine_media::render_stitch(&clips, w, h, fps, &out);
            match &result {
                Ok(()) => {
                    state.fabric.publish_job(dpl_fabric::JobEvent::Done {
                        job,
                        out: out.display().to_string(),
                    });
                    let root = state.root.clone();
                    let rec = dpl_index::record_for_capture(&out, &root, "video", "render");
                    if let Ok(ix) = dpl_index::Index::open_default() {
                        if ix.upsert(&rec).is_ok() {
                            state
                                .fabric
                                .publish_capture(dpl_fabric::CaptureEvent::Saved {
                                    rel_path: rec.rel_path.clone(),
                                    kind: rec.kind.clone(),
                                    name: rec.name.clone(),
                                    location: rec.location.clone(),
                                    source: rec.source.clone(),
                                });
                        }
                    }
                }
                Err(e) => {
                    state.fabric.publish_job(dpl_fabric::JobEvent::Failed {
                        job,
                        error: e.clone(),
                    });
                }
            }
            // No trailing status write — the Done/Failed publish already
            // folded the JobBoard, and the board is the status truth.
        })
        .expect("spawn seam render thread");
    Ok((
        StatusCode::ACCEPTED,
        json!({"out": format!("{rel}/render.mp4")}),
    ))
}

async fn post_command(
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    match handle_command(&s, &body) {
        Ok((code, extra)) => {
            let mut v = json!({"ok": true});
            if let (Some(obj), Some(extra)) = (v.as_object_mut(), extra.as_object()) {
                for (k, val) in extra {
                    obj.insert(k.clone(), val.clone());
                }
            }
            (code, Json(v))
        }
        Err(issues) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"ok": false, "issues": issues})),
        ),
    }
}

/// Every `inbox/*/comp.json` under the root — unreadable ones NAMED with
/// their error, never hidden.
async fn get_comps(State(s): State<Shared>) -> Json<Value> {
    let inbox = s.root.join("inbox");
    let mut names: Vec<String> = std::fs::read_dir(&inbox)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut rows = Vec::new();
    for name in names {
        let dir = inbox.join(&name);
        if !dir.join("comp.json").is_file() {
            continue;
        }
        let rel = format!("inbox/{name}");
        match dpl_comp::load(&dir) {
            Ok(c) => rows.push(json!({
                "dir": rel,
                "clips": c.tracks.iter().map(|t| t.layers.len()).sum::<usize>(),
                "seconds": c.duration(),
            })),
            Err(e) => rows.push(json!({"dir": rel, "error": e.to_string()})),
        }
    }
    Json(json!({"comps": rows}))
}

/// The doctor's report as wire strings.
fn issue_strings(comp: &Composition) -> Vec<String> {
    dpl_comp::validate(comp)
        .iter()
        .map(|i| format!("{}: {}", i.path, i.message))
        .collect()
}

async fn get_comp(
    State(s): State<Shared>,
    Query(q): Query<HashMap<String, String>>,
) -> (StatusCode, Json<Value>) {
    let Some(rel) = q.get("dir") else {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"ok": false, "issues": ["missing ?dir="]})),
        );
    };
    let dir = match jail(&s.root, rel) {
        Ok(d) => d,
        Err(e) => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({"ok": false, "issues": [e]})),
            )
        }
    };
    match dpl_comp::load(&dir) {
        Ok(comp) => {
            let issues = issue_strings(&comp);
            let comp_json = serde_json::to_value(&comp).expect("comp json");
            (
                StatusCode::OK,
                Json(json!({"dir": rel, "comp": comp_json, "issues": issues})),
            )
        }
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(json!({"ok": false, "issues": [format!("load {rel}: {e}")]})),
        ),
    }
}

/// The DOCTOR-GATED write: an invalid comp is refused with every issue
/// named and NOTHING touches disk. An absent dir mints the first free
/// `inbox/comp-N` (the editor Save's own convention).
async fn post_comp(State(s): State<Shared>, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    let Some(comp_v) = body.get("comp") else {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"ok": false, "issues": ["missing \"comp\""]})),
        );
    };
    let comp: Composition = match serde_json::from_value(comp_v.clone()) {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({"ok": false, "issues": [format!("comp does not parse: {e}")]})),
            )
        }
    };
    let issues = issue_strings(&comp);
    if !issues.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"ok": false, "issues": issues})),
        );
    }
    let rel = body
        .get("dir")
        .and_then(|d| d.as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| fresh_comp_rel(&s.root));
    let dir = match jail(&s.root, &rel) {
        Ok(d) => d,
        Err(e) => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({"ok": false, "issues": [e]})),
            )
        }
    };
    match dpl_comp::save(&dir, &comp) {
        Ok(()) => (StatusCode::OK, Json(json!({"ok": true, "dir": rel}))),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"ok": false, "issues": [format!("save {rel}: {e}")]})),
        ),
    }
}

async fn get_render(
    State(s): State<Shared>,
    Query(q): Query<HashMap<String, String>>,
) -> (StatusCode, Json<Value>) {
    let Some(rel) = q.get("dir") else {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"ok": false, "issues": ["missing ?dir="]})),
        );
    };
    let row = s
        .renders
        .lock()
        .expect("seam renders")
        .get(rel.as_str())
        .and_then(|id| s.fabric.job(*id));
    let body = match row.as_ref().map(|r| &r.state) {
        None => json!({"dir": rel, "state": "idle"}),
        Some(dpl_fabric::JobState::Running) => json!({"dir": rel, "state": "running"}),
        Some(dpl_fabric::JobState::Done { .. }) => {
            json!({"dir": rel, "state": "done", "out": format!("{rel}/render.mp4")})
        }
        Some(dpl_fabric::JobState::Failed { error }) => {
            json!({"dir": rel, "state": "failed", "error": error})
        }
    };
    (StatusCode::OK, Json(body))
}

async fn get_signals(
    State(s): State<Shared>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // ALL domains, one envelope stream (signal-doctrine law 4): shell +
    // capture + jobs + providers + build + coach + intent merged — the
    // whole nervous system.
    let shell = BroadcastStream::new(s.fabric.subscribe_shell()).filter_map(|ev| {
        // Lagged receivers skip (signals are lossy by design); closed ends.
        ev.ok()
            .map(|ev| Ok(Event::default().data(event_json(&ev).to_string())))
    });
    let capture = BroadcastStream::new(s.fabric.subscribe_capture()).filter_map(|ev| {
        ev.ok()
            .map(|st| Ok(Event::default().data(capture_json(&st).to_string())))
    });
    let jobs = BroadcastStream::new(s.fabric.subscribe_jobs()).filter_map(|ev| {
        ev.ok()
            .map(|st| Ok(Event::default().data(job_json(&st).to_string())))
    });
    let providers = BroadcastStream::new(s.fabric.subscribe_providers()).filter_map(|ev| {
        ev.ok()
            .map(|st| Ok(Event::default().data(provider_json(&st).to_string())))
    });
    let build = BroadcastStream::new(s.fabric.subscribe_build()).filter_map(|ev| {
        ev.ok()
            .map(|st| Ok(Event::default().data(build_json(&st).to_string())))
    });
    let coach = BroadcastStream::new(s.fabric.subscribe_coach()).filter_map(|ev| {
        ev.ok()
            .map(|st| Ok(Event::default().data(coach_json(&st).to_string())))
    });
    let intent = BroadcastStream::new(s.fabric.subscribe_intent()).filter_map(|ev| {
        ev.ok()
            .map(|st| Ok(Event::default().data(intent_json(&st).to_string())))
    });
    let ai = BroadcastStream::new(s.fabric.subscribe_ai()).filter_map(|ev| {
        ev.ok()
            .map(|st| Ok(Event::default().data(ai_json(&st).to_string())))
    });
    let stream = shell.merge(
        capture.merge(jobs.merge(providers.merge(build.merge(coach.merge(intent.merge(ai)))))),
    );
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// Bind the seam on `port`; when another program holds it — a second
/// DevPULSE window on this computer (R314) — take a free port instead, so
/// this window still has its seam and the other keeps the usual one.
async fn bind(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            tokio::net::TcpListener::bind(("127.0.0.1", 0)).await
        }
        other => other,
    }
}

/// What the seam boots with.
pub struct SeamBoot {
    pub fabric: Fabric,
    pub registry: Registry,
    /// The content root every rel dir is jailed inside.
    pub root: PathBuf,
    pub estate: Option<Arc<Estate>>,
    /// The shell's route at spawn, when it is the operator's own.
    pub seed: Option<Route>,
    pub port: u16,
    /// Where a client reads this launch's port and token.
    pub token_file: PathBuf,
    /// The app's driver, in the devtools build only (`POST /pilot`).
    pub pilot: Option<std::sync::mpsc::Sender<PilotCall>>,
}

/// Boot the seam on its own named thread + runtime. A failed bind logs and
/// ends the thread — the app never dies for a busy port.
pub fn spawn(boot: SeamBoot) -> std::thread::JoinHandle<()> {
    let SeamBoot {
        fabric,
        registry,
        root,
        estate,
        seed,
        port,
        token_file,
        pilot,
    } = boot;
    std::thread::Builder::new()
        .name("dpl-seam".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("seam runtime");
            rt.block_on(async move {
                let state = seam_state(fabric, registry, root, estate, seed);
                if let Some(sender) = pilot {
                    state.attach_pilot(sender);
                }
                // Fold arrivals into last_route so GET /state answers
                // "where is the operator" without asking the UI thread.
                let fold = Arc::clone(&state);
                let mut rx = fold.fabric.subscribe_shell();
                tokio::spawn(async move {
                    loop {
                        match rx.recv().await {
                            Ok(ShellEvent::RouteChanged { route }) => {
                                if let Some(est) = fold.estate.as_ref() {
                                    persist_shell_route(est, &route);
                                }
                                *fold.last_route.lock().expect("seam route") = Some(route);
                            }
                            Ok(_) => {}
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                        }
                    }
                });
                let listener = match bind(port).await {
                    Ok(l) => l,
                    Err(e) => {
                        tracing::error!(%e, port, "agent seam bind failed — seam disabled");
                        return;
                    }
                };
                let bound = listener.local_addr().map(|a| a.port()).unwrap_or(port);
                if let Err(e) = write_token_file(&token_file, bound, &state.token) {
                    tracing::error!(%e, "agent seam token file not written — seam disabled");
                    return;
                }
                if bound == port {
                    tracing::info!(port, "agent seam listening on 127.0.0.1");
                } else {
                    tracing::info!(
                        port = bound,
                        taken = port,
                        "agent seam listening on 127.0.0.1 — its usual port belongs to another DevPULSE window"
                    );
                }
                if let Err(e) = axum::serve(listener, router(state)).await {
                    tracing::error!(%e, "agent seam server exited");
                }
            });
        })
        .expect("spawn seam thread")
}

#[cfg(test)]
mod envelope_tests {
    use super::*;

    #[test]
    fn the_capture_envelope_is_pinned_per_kind() {
        let st = Stamped {
            seq: 7,
            ms: 1234,
            ev: CaptureEvent::Saved {
                rel_path: "inbox/pix.png".into(),
                kind: "image".into(),
                name: "pix.png".into(),
                location: "inbox".into(),
                source: "viziwiz".into(),
            },
        };
        assert_eq!(
            capture_json(&st),
            json!({
                "domain": "capture", "seq": 7, "ms": 1234, "type": "saved",
                "relPath": "inbox/pix.png", "kind": "image", "name": "pix.png",
                "location": "inbox", "source": "viziwiz",
            })
        );
        let st = Stamped {
            seq: 8,
            ms: 1300,
            ev: CaptureEvent::InboxChanged,
        };
        assert_eq!(
            capture_json(&st),
            json!({"domain": "capture", "seq": 8, "ms": 1300, "type": "inboxChanged"})
        );
        let st = Stamped {
            seq: 9,
            ms: 1400,
            ev: CaptureEvent::PaletteVisibility { visible: true },
        };
        assert_eq!(
            capture_json(&st)["type"],
            json!("paletteVisibility"),
            "camelCase kinds — the envelope law"
        );
        // The recorder FACTS (steps/session state + skip) ride the same
        // envelope so agents watching `/signals` see a recording live.
        let st = Stamped {
            seq: 10,
            ms: 1500,
            ev: CaptureEvent::Recording { on: true, count: 3 },
        };
        assert_eq!(
            capture_json(&st),
            json!({"domain": "capture", "seq": 10, "ms": 1500,
                   "type": "recording", "on": true, "count": 3})
        );
        let st = Stamped {
            seq: 11,
            ms: 1600,
            ev: CaptureEvent::Skipped {
                reason: "nothing changed".into(),
            },
        };
        assert_eq!(
            capture_json(&st),
            json!({"domain": "capture", "seq": 11, "ms": 1600,
                   "type": "skipped", "reason": "nothing changed"})
        );
    }

    #[test]
    fn the_job_envelope_is_pinned() {
        let st = Stamped {
            seq: 3,
            ms: 900,
            ev: JobEvent::Queued {
                job: dpl_fabric::JobId(2),
                label: "render".into(),
            },
        };
        assert_eq!(
            job_json(&st),
            json!({
                "domain": "jobs", "seq": 3, "ms": 900,
                "type": "queued", "job": 2, "label": "render",
            })
        );
    }

    #[test]
    fn the_build_envelope_is_pinned() {
        let st = Stamped {
            seq: 5,
            ms: 1500,
            ev: BuildEvent::SlidePlaced {
                show: "devpulse-news".into(),
                episode: "ep1".into(),
                chapter: "intro".into(),
                slide: "title-neon".into(),
            },
        };
        assert_eq!(
            build_json(&st),
            json!({
                "domain": "build", "seq": 5, "ms": 1500,
                "type": "slidePlaced",
                "show": "devpulse-news", "episode": "ep1",
                "chapter": "intro", "slide": "title-neon",
            })
        );
    }

    #[test]
    fn the_card_authored_envelope_is_pinned() {
        let st = Stamped {
            seq: 6,
            ms: 1600,
            ev: BuildEvent::CardSaved {
                show: "".into(),
                episode: "".into(),
                slide: "authored-draft-1".into(),
            },
        };
        assert_eq!(
            build_json(&st),
            json!({
                "domain": "build", "seq": 6, "ms": 1600,
                "type": "cardSaved",
                "show": "", "episode": "",
                "slide": "authored-draft-1",
            })
        );
    }

    #[test]
    fn the_coach_envelope_is_pinned() {
        let st = Stamped {
            seq: 21,
            ms: 3300,
            ev: CoachEvent::Triggered {
                coach_id: "lesson-1/step-2".into(),
                trigger: "press".into(),
                actor: CoachActor::Operator,
            },
        };
        assert_eq!(
            coach_json(&st),
            json!({
                "domain": "coach", "seq": 21, "ms": 3300,
                "type": "triggered", "coachId": "lesson-1/step-2",
                "trigger": "press", "actor": "operator",
            })
        );
        let st = Stamped {
            seq: 22,
            ms: 3400,
            ev: CoachEvent::Satisfied {
                coach_id: "lesson-1/step-2".into(),
            },
        };
        assert_eq!(
            coach_json(&st),
            json!({
                "domain": "coach", "seq": 22, "ms": 3400,
                "type": "satisfied", "coachId": "lesson-1/step-2",
            })
        );
    }

    #[test]
    fn the_intent_envelope_is_pinned() {
        let st = Stamped {
            seq: 30,
            ms: 4100,
            ev: IntentEvent::DeterminismChanged {
                mode: dpl_intent::DeterminismMode::Strict,
                cause: Some(dpl_intent::StrictCause::Operator(
                    dpl_intent::IntentChannel::SlashCommand,
                )),
            },
        };
        assert_eq!(
            intent_json(&st),
            json!({
                "domain": "intent", "seq": 30, "ms": 4100,
                "type": "determinismChanged", "mode": "strict",
                "cause": "slash-command",
            })
        );
        let st = Stamped {
            seq: 31,
            ms: 4200,
            ev: IntentEvent::IntentRefused {
                action: "strict".into(),
                reason: "synthetic-input".into(),
            },
        };
        assert_eq!(
            intent_json(&st),
            json!({
                "domain": "intent", "seq": 31, "ms": 4200,
                "type": "intentRefused", "action": "strict",
                "reason": "synthetic-input",
            })
        );
        let st = Stamped {
            seq: 32,
            ms: 4300,
            ev: IntentEvent::DeterminismChanged {
                mode: dpl_intent::DeterminismMode::Behavioral,
                cause: None,
            },
        };
        assert_eq!(
            intent_json(&st),
            json!({
                "domain": "intent", "seq": 32, "ms": 4300,
                "type": "determinismChanged", "mode": "behavioral",
                "cause": null,
            })
        );
    }

    #[test]
    fn ai_envelopes_are_pinned_and_carry_no_message_content() {
        let started = ai_json(&Stamped {
            seq: 40,
            ms: 5000,
            ev: AiEvent::CallStarted {
                call: dpl_fabric::CallId(39),
                provider: dpl_ai_core::provider::ProviderId("claude"),
                model: "claude-opus-5".into(),
                origin: dpl_fabric::Origin {
                    route: Some(Route {
                        hub: dpl_hub::HubId("workbench"),
                        sub: dpl_hub::SubId("author"),
                    }),
                    surface: "author-editor",
                    subject: Some("slide-7".into()),
                },
                observation: dpl_fabric::Observation::Live,
            },
        });
        assert_eq!(
            started,
            json!({
                "domain": "ai", "seq": 40, "ms": 5000, "call": 39,
                "type": "callStarted", "provider": "claude",
                "observation": "live",
                "model": "claude-opus-5", "surface": "author-editor",
                "hub": "workbench", "sub": "author", "subject": "slide-7",
            })
        );

        let finished = ai_json(&Stamped {
            seq: 41,
            ms: 5100,
            ev: AiEvent::CallFinished {
                call: dpl_fabric::CallId(39),
                tokens_in: Some(1200),
                cache_read: Some(800),
                cache_write: None,
                tokens_out: Some(450),
                total_tokens: Some(1650),
                context_used: None,
                context_size: None,
                cost_micros: None,
                duration_ms: 2_100,
                outcome: dpl_fabric::AiOutcome::Error(dpl_fabric::AiFailureClass::RateLimit),
            },
        });
        assert_eq!(
            finished,
            json!({
                "domain": "ai", "seq": 41, "ms": 5100, "call": 39,
                "type": "callFinished", "tokens_in": 1200,
                "cache_read": 800, "cache_write": null, "tokens_out": 450,
                "total_tokens": 1650, "context_used": null, "context_size": null,
                "cost_micros": null, "duration_ms": 2100,
                "outcome": "error", "failure": "rate-limit",
            })
        );

        // Law 4 — ONE envelope: the seam's field names are exactly the
        // ledger's, so `/signals` and a ledger query never disagree.
        let row = dpl_ledger::row_ai(&Stamped {
            seq: 41,
            ms: 5100,
            ev: AiEvent::CallFinished {
                call: dpl_fabric::CallId(39),
                tokens_in: Some(1200),
                cache_read: Some(800),
                cache_write: None,
                tokens_out: Some(450),
                total_tokens: Some(1650),
                context_used: None,
                context_size: None,
                cost_micros: None,
                duration_ms: 2_100,
                outcome: dpl_fabric::AiOutcome::Error(dpl_fabric::AiFailureClass::RateLimit),
            },
        });
        let body: Value = serde_json::from_str(&row.body).unwrap();
        for key in [
            "call",
            "tokens_in",
            "cache_read",
            "cache_write",
            "tokens_out",
            "total_tokens",
            "context_used",
            "context_size",
            "cost_micros",
            "duration_ms",
            "outcome",
            "failure",
        ] {
            assert_eq!(
                body.get(key),
                finished.get(key),
                "ledger row and seam envelope disagree on `{key}`"
            );
        }
        assert_eq!(row.domain, finished["domain"].as_str().unwrap());
        assert_eq!(row.type_name, finished["type"].as_str().unwrap());
    }

    #[test]
    fn provider_envelopes_are_redacted_and_pinned() {
        let st = Stamped {
            seq: 14,
            ms: 2200,
            ev: ProviderEvent::DeviceCodeReceived {
                provider: dpl_ai_core::provider::ProviderId("grok"),
                attempt: dpl_fabric::ActivationAttemptId(12),
                code_len: 9,
            },
        };
        let value = provider_json(&st);
        assert_eq!(
            value,
            json!({
                "domain": "providers", "seq": 14, "ms": 2200,
                "type": "deviceCodeReceived", "provider": "grok",
                "attempt": 12, "codeLength": 9,
            })
        );
        let encoded = value.to_string();
        assert!(!encoded.contains("userCode"));
        assert!(!encoded.contains("verificationUrl"));
        assert!(!encoded.contains("token"));
    }

    #[test]
    fn shell_events_carry_the_domain_now() {
        assert_eq!(
            event_json(&ShellEvent::ViziwizSummon)["domain"],
            json!("shell")
        );
    }
}

#[cfg(test)]
mod tests {
    /// R314: a second window finds the seam's port taken and binds a free
    /// one instead of going without a seam.
    #[test]
    fn a_taken_port_falls_back_to_a_free_one() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let first = super::bind(0).await.unwrap();
            let taken = first.local_addr().unwrap().port();
            let second = super::bind(taken).await.unwrap();
            let got = second.local_addr().unwrap().port();
            assert_ne!(got, taken, "the second listener has a port of its own");
            assert_ne!(got, 0);
        });
    }

    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use dpl_hub::{HubId, SubId, SubRoute};
    use tower::util::ServiceExt;

    static SPEC: HubSpec = HubSpec {
        id: HubId("wiredfront"),
        label: "wiredFRONT",
        icon: "•",
        tone: dpl_coldlight::Tone::Magenta,
        subroutes: &[
            SubRoute {
                id: SubId("editor"),
                label: "Editor",
                blurb: "the editor",
            },
            SubRoute {
                id: SubId("library"),
                label: "Library",
                blurb: "the shelf",
            },
        ],
    };

    /// A fresh throwaway content root per test tag — parallel-safe.
    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dpl-seam-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("inbox")).expect("temp root");
        dir
    }

    /// The token every test request carries.
    const TOKEN: &str = "test-token";

    /// A request from a client that read `.userdata/seam.json`.
    fn authed() -> axum::http::request::Builder {
        Request::builder()
            .header("host", "127.0.0.1:7341")
            .header("authorization", format!("Bearer {TOKEN}"))
    }

    fn test_state_at(root: PathBuf) -> (Fabric, Shared) {
        let fabric = Fabric::new();
        let state = seam_state_with_token(
            fabric.clone(),
            Registry::new(vec![&SPEC]),
            root,
            None,
            None,
            TOKEN.to_owned(),
        );
        (fabric, state)
    }

    #[tokio::test]
    async fn a_request_without_the_token_or_from_a_browser_is_refused() {
        let get = |builder: axum::http::request::Builder| {
            builder
                .method("GET")
                .uri("/state")
                .body(Body::empty())
                .expect("request")
        };
        let cases = [
            (
                get(Request::builder().header("host", "127.0.0.1:7341")),
                StatusCode::UNAUTHORIZED,
            ),
            (
                get(Request::builder()
                    .header("host", "127.0.0.1:7341")
                    .header("authorization", "Bearer wrong-token")),
                StatusCode::UNAUTHORIZED,
            ),
            (
                get(authed().header("origin", "https://evil.example")),
                StatusCode::FORBIDDEN,
            ),
            (
                get(Request::builder()
                    .header("host", "evil.example:7341")
                    .header("authorization", format!("Bearer {TOKEN}"))),
                StatusCode::FORBIDDEN,
            ),
            (get(authed()), StatusCode::OK),
            (
                get(authed().header("host", "localhost:7341")),
                StatusCode::OK,
            ),
        ];
        for (request, status) in cases {
            let (_, state) = test_state();
            let resp = router(state).oneshot(request).await.expect("response");
            assert_eq!(resp.status(), status);
        }
    }

    #[tokio::test]
    async fn the_pilot_route_answers_only_with_a_driver_attached() {
        let pilot = || {
            authed()
                .method("POST")
                .uri("/pilot")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"command": {"type": "status"}}).to_string(),
                ))
                .expect("request")
        };
        let (_, state) = test_state();
        let resp = router(state).oneshot(pilot()).await.expect("response");
        assert_eq!(resp.status(), StatusCode::NOT_FOUND, "not in this build");

        let (_, state) = test_state();
        let (sender, calls) = std::sync::mpsc::channel::<PilotCall>();
        state.attach_pilot(sender);
        let app = std::thread::spawn(move || {
            let call = calls.recv().expect("a call");
            assert_eq!(call.body["command"]["type"], "status");
            call.reply.send(json!({"answered": true})).expect("reply");
        });
        let resp = router(state).oneshot(pilot()).await.expect("response");
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(body_json(resp).await["answered"], true);
        app.join().expect("app thread");
    }

    #[test]
    fn tokens_are_long_unique_and_compared_whole() {
        let one = new_token();
        assert_eq!(one.len(), 64);
        assert_ne!(one, new_token());
        assert!(same_token(&one, &one));
        assert!(!same_token(&one, &one[..63]));
        assert!(!same_token("a", "b"));
    }

    #[test]
    fn the_token_file_names_the_port_and_the_token() {
        let dir = std::env::temp_dir().join(format!("dpl-seam-token-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("seam.json");
        write_token_file(&file, 7342, "abc").expect("written");
        let value: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).expect("read")).expect("json");
        assert_eq!(value["schema"], "dpl.seam/1");
        assert_eq!(value["port"], 7342);
        assert_eq!(value["token"], "abc");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn estate_at(tag: &str) -> Arc<Estate> {
        let dir =
            std::env::temp_dir().join(format!("dpl-seam-estate-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Arc::new(Estate::open(&dir).expect("estate open"))
    }

    /// For tests that never touch disk — the root is stored, not used.
    fn test_state() -> (Fabric, Shared) {
        test_state_at(std::env::temp_dir())
    }

    fn post_json(uri: &str, body: Value) -> Request<Body> {
        authed()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("request")
    }

    async fn body_json(resp: axum::response::Response) -> Value {
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("body");
        serde_json::from_slice(&bytes).expect("json")
    }

    #[test]
    fn the_resolver_accepts_registered_and_refuses_unknown_by_name() {
        let reg = Registry::new(vec![&SPEC]);
        let route = reg.resolve("wiredfront/editor").expect("known route");
        assert_eq!(route.hub.0, "wiredfront");
        assert_eq!(route.sub.0, "editor");
        assert!(reg.resolve("nope/editor").unwrap_err().contains("nope"));
        assert!(reg
            .resolve("wiredfront/nowhere")
            .unwrap_err()
            .contains("wiredfront/nowhere"));
        assert!(reg.resolve("slashless").unwrap_err().contains("hub/sub"));
    }

    #[tokio::test]
    async fn a_valid_navigate_publishes_onto_the_real_fabric() {
        let (fabric, state) = test_state();
        let mut rx = fabric.subscribe_shell();
        let resp = router(state)
            .oneshot(post_json(
                "/command",
                json!({"cmd": "navigate", "route": "wiredfront/library"}),
            ))
            .await
            .expect("response");
        assert_eq!(resp.status(), StatusCode::OK);
        match rx.try_recv().expect("published") {
            ShellEvent::NavigateRequest { route } => assert_eq!(route.sub.0, "library"),
            other => panic!("wrong event: {other:?}"),
        }
    }

    /// The Pass-A live round: an authored card fact rides the REAL `/signals`
    /// SSE stream, one envelope, stamped — the whole point of building the
    /// authoring surface signal-first. `get_signals` subscribes eagerly, so
    /// opening the stream registers the receiver before we publish; the read
    /// is bounded so a regression fails fast instead of hanging.
    #[tokio::test]
    async fn a_card_authored_fact_reaches_the_live_signals_stream() {
        let (fabric, state) = test_state();
        let resp = router(state)
            .oneshot(
                authed()
                    .method("GET")
                    .uri("/signals")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(resp.status(), StatusCode::OK);

        // The exact publish the Editor makes after minting a draft. Only the
        // draft id is a fact at this point in the flow (§3.7).
        fabric.publish_build(BuildEvent::CardStarted {
            slide: "authored-draft-1".into(),
        });

        let mut body = resp.into_body().into_data_stream();
        let deadline = std::time::Duration::from_secs(5);
        let envelope = tokio::time::timeout(deadline, async {
            loop {
                let chunk = body
                    .next()
                    .await
                    .expect("stream open")
                    .expect("chunk bytes");
                let text = String::from_utf8(chunk.to_vec()).expect("utf8");
                // Skip SSE keep-alive comments (`:` lines); take the first data.
                if let Some(line) = text.lines().find_map(|l| l.strip_prefix("data: ")) {
                    break serde_json::from_str::<Value>(line).expect("json envelope");
                }
            }
        })
        .await
        .expect("a signal arrived before the timeout");

        assert_eq!(
            envelope["domain"], "build",
            "authoring fact rides the build domain"
        );
        assert_eq!(envelope["type"], "cardStarted");
        assert_eq!(envelope["slide"], "authored-draft-1");
    }

    #[tokio::test]
    async fn an_unknown_route_is_refused_422_and_publishes_nothing() {
        let (fabric, state) = test_state();
        let mut rx = fabric.subscribe_shell();
        let resp = router(state)
            .oneshot(post_json(
                "/command",
                json!({"cmd": "navigate", "route": "nope/nowhere"}),
            ))
            .await
            .expect("response");
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = body_json(resp).await;
        assert_eq!(body["ok"], json!(false));
        assert!(body["issues"][0].as_str().expect("issue").contains("nope"));
        assert!(rx.try_recv().is_err(), "a refusal must publish nothing");
    }

    #[tokio::test]
    async fn state_carries_the_registry_and_the_heard_route() {
        let (fabric, state) = test_state();
        // Nothing heard yet → route is null.
        let resp = router(Arc::clone(&state))
            .oneshot(authed().uri("/state").body(Body::empty()).expect("request"))
            .await
            .expect("response");
        let body = body_json(resp).await;
        assert_eq!(body["route"], Value::Null);
        assert_eq!(body["estate"], json!(false));
        assert_eq!(body["lastComp"], Value::Null);
        assert_eq!(body["hubs"][0]["id"], json!("wiredfront"));
        assert_eq!(body["hubs"][0]["subs"][1]["id"], json!("library"));
        // Hearing an arrival fills it (the fold the spawn task performs).
        let route = state.registry.resolve("wiredfront/editor").expect("route");
        *state.last_route.lock().expect("route") = Some(route);
        let _ = fabric; // the fabric outlives the state in the app
        let resp = router(state)
            .oneshot(authed().uri("/state").body(Body::empty()).expect("request"))
            .await
            .expect("response");
        assert_eq!(body_json(resp).await["route"], json!("wiredfront/editor"));
    }

    #[tokio::test]
    async fn the_seam_projects_the_roster() {
        let (fabric, state) = test_state();
        // An agent reading before anything is activated sees an empty list —
        // present and honest, never a missing key it has to guess about.
        let resp = router(Arc::clone(&state))
            .oneshot(authed().uri("/state").body(Body::empty()).expect("request"))
            .await
            .expect("response");
        assert_eq!(body_json(resp).await["registry"]["providers"], json!([]));

        fabric.publish_provider_roster(vec![dpl_fabric::ProviderCapability {
            id: dpl_ai_core::provider::ProviderId("claude"),
            label: "Claude Code".into(),
            activated: true,
            note: Some("local transcripts only".into()),
            capabilities: std::collections::BTreeSet::from([
                dpl_ai_core::capability::Capability::ReadSessions,
                dpl_ai_core::capability::Capability::PageHistory,
            ]),
            summary: String::new(),
            since: "2021-01-28".into(),
            presence: dpl_fabric::ProviderPresence::Ready,
        }]);
        let resp = router(state)
            .oneshot(authed().uri("/state").body(Body::empty()).expect("request"))
            .await
            .expect("response");
        let body = body_json(resp).await;
        let provider = &body["registry"]["providers"][0];
        assert_eq!(provider["id"], json!("claude"));
        assert_eq!(provider["label"], json!("Claude Code"));
        assert_eq!(provider["activated"], json!(true));
        assert_eq!(provider["note"], json!("local transcripts only"));
        // STABLE slugs, never the human label — an agent routes on these.
        assert_eq!(
            provider["capabilities"],
            json!(["read-sessions", "page-history"]),
            "the capability SET crosses the wire, in the vocabulary that is stored"
        );
    }

    #[test]
    fn hydrate_accepts_registry_routes_and_refuses_invented_ones() {
        let est = estate_at("hydrate");
        let reg = Registry::new(vec![&SPEC]);
        est.put_json(
            Tree::State,
            KEY_SHELL_ROUTE,
            &"wiredfront/editor".to_string(),
        )
        .unwrap();
        est.persist().unwrap();
        let route = hydrated_route(Some(est.as_ref()), &reg).expect("known");
        assert_eq!(route.sub.0, "editor");
        est.put_json(Tree::State, KEY_SHELL_ROUTE, &"nope/nowhere".to_string())
            .unwrap();
        assert!(
            hydrated_route(Some(est.as_ref()), &reg).is_none(),
            "unknown routes must never hydrate"
        );
        est.put_json(
            Tree::State,
            KEY_SHELL_ROUTE,
            &"not-json-was-string-ok".to_string(),
        )
        .unwrap();
        // Valid JSON string but unknown path — still refuse.
        est.put_json(
            Tree::State,
            KEY_SHELL_ROUTE,
            &"wiredfront/ghost".to_string(),
        )
        .unwrap();
        assert!(hydrated_route(Some(est.as_ref()), &reg).is_none());
        assert!(hydrated_route(None, &reg).is_none());
    }

    #[tokio::test]
    async fn state_reads_last_comp_and_hydrated_route_from_estate() {
        let est = estate_at("state-fields");
        est.put_json(
            Tree::State,
            KEY_SHELL_ROUTE,
            &"wiredfront/library".to_string(),
        )
        .unwrap();
        est.put_json(
            Tree::State,
            KEY_WIREDFRONT_LAST_COMP,
            &"inbox/comp-9".to_string(),
        )
        .unwrap();
        est.persist().unwrap();
        let fabric = Fabric::new();
        let state = seam_state_with_token(
            fabric,
            Registry::new(vec![&SPEC]),
            std::env::temp_dir(),
            Some(est),
            None,
            TOKEN.to_owned(),
        );
        let resp = router(state)
            .oneshot(authed().uri("/state").body(Body::empty()).expect("request"))
            .await
            .expect("response");
        let body = body_json(resp).await;
        assert_eq!(body["estate"], json!(true));
        assert_eq!(body["route"], json!("wiredfront/library"));
        assert_eq!(body["lastComp"], json!("inbox/comp-9"));
    }

    #[test]
    fn persist_shell_route_survives_reopen() {
        let dir =
            std::env::temp_dir().join(format!("dpl-seam-estate-reopen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let reg = Registry::new(vec![&SPEC]);
        {
            let est = Estate::open(&dir).unwrap();
            let route = reg.resolve("wiredfront/editor").unwrap();
            persist_shell_route(&est, &route);
        }
        let est2 = Estate::open(&dir).unwrap();
        let route = hydrated_route(Some(&est2), &reg).expect("survived");
        assert_eq!(route_str(&route), "wiredfront/editor");
    }

    #[test]
    fn the_jail_refuses_every_escape_by_name() {
        let root = Path::new("C:/somewhere/content");
        assert!(jail(root, "inbox/comp-1").is_ok());
        for bad in [
            "../out",
            "inbox/../../out",
            "C:/abs",
            "a\\b",
            "",
            "inbox//x",
        ] {
            assert!(jail(root, bad).is_err(), "must refuse {bad:?}");
        }
    }

    fn demo_comp(clip_rel: &str, out_pt: f32) -> Composition {
        let mut comp = Composition::default_1080p30();
        comp.tracks[0].layers.push(dpl_comp::Layer::plain(
            "clip-1",
            dpl_comp::Source::Artifact {
                rel: clip_rel.into(),
            },
            0.0,
            0.0,
            out_pt,
        ));
        comp
    }

    #[tokio::test]
    async fn an_invalid_comp_is_refused_and_nothing_is_written() {
        let root = temp_root("invalid-comp");
        let (_fabric, state) = test_state_at(root.clone());
        // Zero-length layer — the doctor names it, the disk stays empty.
        let comp = demo_comp("inbox/a.mp4", 0.0);
        let resp = router(state)
            .oneshot(post_json(
                "/comp",
                json!({"comp": serde_json::to_value(&comp).expect("json")}),
            ))
            .await
            .expect("response");
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = body_json(resp).await;
        assert!(body["issues"][0]
            .as_str()
            .expect("issue")
            .contains("clip-1"));
        assert!(
            !root.join("inbox").join("comp-1").exists(),
            "a refused comp must write nothing"
        );
    }

    #[tokio::test]
    async fn a_valid_post_mints_a_dir_and_round_trips_through_get() {
        let root = temp_root("valid-comp");
        let (_fabric, state) = test_state_at(root.clone());
        let comp = demo_comp("inbox/a.mp4", 5.0);
        let resp = router(Arc::clone(&state))
            .oneshot(post_json(
                "/comp",
                json!({"comp": serde_json::to_value(&comp).expect("json")}),
            ))
            .await
            .expect("response");
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(body["dir"], json!("inbox/comp-1"));
        assert!(root.join("inbox/comp-1/comp.json").is_file());
        // GET /comp returns the same document, doctor-clean.
        let resp = router(Arc::clone(&state))
            .oneshot(
                authed()
                    .uri("/comp?dir=inbox/comp-1")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(
            body["comp"]["tracks"][0]["layers"][0]["id"],
            json!("clip-1")
        );
        assert_eq!(body["issues"], json!([]));
        // GET /comps lists it with its duration.
        let resp = router(state)
            .oneshot(authed().uri("/comps").body(Body::empty()).expect("request"))
            .await
            .expect("response");
        let body = body_json(resp).await;
        assert_eq!(body["comps"][0]["dir"], json!("inbox/comp-1"));
        assert_eq!(body["comps"][0]["clips"], json!(1));
    }

    #[tokio::test]
    async fn a_render_with_no_playable_clips_is_refused() {
        let root = temp_root("render-empty");
        let (_fabric, state) = test_state_at(root.clone());
        // An element-only comp is valid SHAPE but has nothing to stitch.
        let mut comp = Composition::default_1080p30();
        comp.tracks[0].layers.push(dpl_comp::Layer::plain(
            "el-1",
            dpl_comp::Source::Element { id: "spark".into() },
            0.0,
            0.0,
            2.0,
        ));
        dpl_comp::save(&root.join("inbox/only-elements"), &comp).expect("save");
        let resp = router(state)
            .oneshot(post_json(
                "/command",
                json!({"cmd": "render", "dir": "inbox/only-elements"}),
            ))
            .await
            .expect("response");
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = body_json(resp).await;
        assert!(body["issues"][0]
            .as_str()
            .expect("issue")
            .contains("no playable clips"));
    }

    #[test]
    fn every_event_variant_has_a_pinned_wire_shape() {
        let route = Route {
            hub: HubId("wiredfront"),
            sub: SubId("editor"),
        };
        assert_eq!(
            event_json(&ShellEvent::RouteChanged { route }),
            json!({"domain": "shell", "type": "route-changed", "route": "wiredfront/editor"})
        );
        assert_eq!(
            event_json(&ShellEvent::NavigateRequest { route }),
            json!({"domain": "shell", "type": "navigate-request", "route": "wiredfront/editor"})
        );
        assert_eq!(
            event_json(&ShellEvent::ViziwizSummon),
            json!({"domain": "shell", "type": "viziwiz-summon"})
        );
        assert_eq!(
            event_json(&ShellEvent::FullBleedRequest(true)),
            json!({"domain": "shell", "type": "full-bleed", "on": true})
        );
        assert_eq!(
            event_json(&ShellEvent::WindowRequest {
                target: dpl_fabric::AppWindowKey("chat.primary"),
                action: dpl_fabric::AppWindowAction::OpenOrFocus,
            }),
            json!({"domain": "shell", "type": "window-request", "target": "chat.primary"})
        );
    }
}
