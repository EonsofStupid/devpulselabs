//! The brainstorm board's host (BS1): the board, its folder and undo reach,
//! and the waves of ideas the AIs propose. The window gets a projection and
//! sends typed ops back.
//!
//! Retired merge 10c brought the waves from `37ad9611`, `30f5924c`,
//! `c0e9e8a0` and `93339167`:
//! - every AI that can propose is asked: Imagine (by API) and each AI with
//!   a live runtime, in a session the board owns;
//! - each answer lands under its own name, as its own undo step;
//! - a wave that never answers ends at a deadline, and a reply that comes
//!   after its wave ended lands nothing.

use super::{open_workflows, send_seam_command, Shared};
use dpl_ai_core::adapter::{RuntimeCommand, RuntimeFailure};
use dpl_ai_core::provider::ProviderId;
use dpl_chat_interactions::InteractionId;
use dpl_workflows::{BrainstormDoc, BrainstormOp, BrainstormOrigin};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

const UNDO_CAP: usize = 100;

/// How long any AI gets to answer before its wave is given up on. Generous,
/// because a coding agent may think a while and cutting it off wastes a real
/// answer; bounded, because the alternative is "thinking…" until restart.
pub(super) const WAVE_DEADLINE: Duration = Duration::from_secs(120);

/// The board, and each AI's side of it.
#[derive(Default)]
pub(super) struct State {
    /// The open board, if any. One per chat session; asking again surfaces
    /// it rather than replacing the operator's work.
    pub(super) board: Option<Board>,
    /// The sessions the board owns, one per AI. Kept apart from the
    /// operator's chats: a board prompt interleaved with an operator turn on
    /// one session would corrupt both.
    sessions: BTreeMap<ProviderId, BoardSession>,
}

impl State {
    /// Whether a wave is still out. A project switch waits for it.
    pub(super) fn busy(&self) -> bool {
        self.board
            .as_ref()
            .is_some_and(|board| !board.waves.is_empty())
    }
}

/// One open board and its undo reach (the composer checkpoint shape:
/// snapshots, dedupe at the call site, redo cleared by any new edit).
pub(super) struct Board {
    pub(super) dir: PathBuf,
    pub(super) doc: BrainstormDoc,
    undo: Vec<BrainstormDoc>,
    redo: Vec<BrainstormDoc>,
    /// The last honest status line (a refusal's issues, a promote note).
    status: Option<String>,
    /// The waves still out, at most one per proposer.
    waves: Vec<Wave>,
}

impl Board {
    pub(super) fn new(dir: PathBuf, doc: BrainstormDoc, status: Option<String>) -> Self {
        Self {
            dir,
            doc,
            undo: Vec::new(),
            redo: Vec::new(),
            status,
            waves: Vec::new(),
        }
    }

    /// Snapshot before an edit: dedupe, cap, and clear redo (the composer
    /// `checkpoint` contract).
    fn checkpoint(&mut self) {
        if self.undo.last() != Some(&self.doc) {
            if self.undo.len() >= UNDO_CAP {
                self.undo.remove(0);
            }
            self.undo.push(self.doc.clone());
        }
        self.redo.clear();
    }

    fn texts(&self) -> Vec<String> {
        self.doc
            .items
            .iter()
            .map(|item| item.text.clone())
            .collect()
    }

    fn thinking(&self, proposer: Proposer) -> bool {
        self.waves.iter().any(|wave| wave.proposer == proposer)
    }

    /// End `proposer`'s wave, returning it, or `None` when none is out: a
    /// reply to a wave that already ended lands nothing.
    fn end_wave(&mut self, proposer: Proposer) -> Option<Wave> {
        let index = self
            .waves
            .iter()
            .position(|wave| wave.proposer == proposer)?;
        Some(self.waves.remove(index))
    }

    /// Land `ideas` as `proposer`'s, as ONE undo step (a wave is one
    /// gesture), through the same `apply` every edit uses. Returns how many
    /// landed.
    fn land(&mut self, proposer: Proposer, ideas: Vec<String>) -> usize {
        let before = self.doc.clone();
        let mut landed = 0;
        for text in ideas {
            let id = (1..)
                .map(|n| format!("idea-{n}"))
                .find(|candidate| self.doc.items.iter().all(|item| &item.id != candidate))
                .expect("unbounded");
            let op = BrainstormOp::AddItem {
                id,
                text,
                parent: None,
                origin: BrainstormOrigin::Assist,
                proposer: Some(proposer.id()),
            };
            if dpl_workflows::apply(&mut self.doc, &op).is_ok() {
                landed += 1;
            }
        }
        if landed > 0 {
            // Checkpoint the board as it was, so the wave is one undo step
            // and a wave that landed nothing leaves the undo reach alone.
            let after = std::mem::replace(&mut self.doc, before);
            self.checkpoint();
            self.doc = after;
        }
        landed
    }

    fn save(&mut self, what: &str) {
        if let Err(error) = dpl_workflows::save_brainstorm(&self.dir, &self.doc) {
            self.status = Some(format!("{what} kept in memory — save failed: {error}"));
        }
    }
}

/// Who proposes: Imagine, by API, or an AI through its own runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proposer {
    Imagine,
    Ai(ProviderId),
}

impl Proposer {
    /// The id the board keeps (`BrainstormItem::proposer`).
    fn id(self) -> String {
        match self {
            Self::Imagine => "imagine".to_owned(),
            Self::Ai(provider) => provider.0.to_owned(),
        }
    }

    /// The name the operator reads.
    fn label(self) -> &'static str {
        match self {
            Self::Imagine => "Imagine",
            Self::Ai(provider) => dpl_ai_core::catalog::manifest(provider)
                .map_or(provider.0, |manifest| manifest.descriptor.short_label),
        }
    }
}

/// One proposer's ask, out until it answers, fails or passes the deadline.
struct Wave {
    proposer: Proposer,
    job: dpl_fabric::JobId,
    started: Instant,
    arrival: Arrival,
}

/// Imagine answers on a worker thread; an AI answers through its runtime's
/// events, which [`turn_finished`] lands. One wave type for both, so both
/// get the deadline.
enum Arrival {
    Worker(Receiver<Result<Vec<String>, String>>),
    Runtime,
}

/// The board's own session with one AI.
#[derive(Debug, Default)]
struct BoardSession {
    /// The AI's session id, once it is ready.
    id: Option<String>,
    /// Asked for and not ready yet: the next `SessionReady` from this AI is
    /// the board's, never a chat the operator did not start.
    requested: bool,
    /// A prompt waiting for the session to be ready. One press, one wave.
    parked: Option<String>,
    /// The reply so far. Text arrives in chunks; an idea needs the whole.
    reply: String,
}

/// Push the board's current truth into the window, after every change,
/// refusal included, so the surface never renders stale state.
pub(super) fn project(state: &mut Shared) {
    let view = match &state.brainstorm.board {
        Some(board) => dpl_chat_window::BrainstormView {
            doc: Some(board.doc.clone()),
            status: board.status.clone(),
            can_undo: !board.undo.is_empty(),
            can_redo: !board.redo.is_empty(),
        },
        None => dpl_chat_window::BrainstormView::default(),
    };
    state.window.observe_brainstorm(view);
}

/// Mint a fresh board in the content inbox (no-clobber) and project it.
pub(super) fn start(state: &mut Shared) {
    if let Some(board) = &mut state.brainstorm.board {
        board.status = Some("The board is already open — right here.".to_owned());
        project(state);
        return;
    }
    let scaffold = dpl_workflows::brainstorm_scaffolds()
        .into_iter()
        .next()
        .expect("the scaffold census is never empty");
    let inbox = dpl_roots::content_root().join("inbox");
    let dir = dpl_workflows::fresh_dir(&inbox, "brainstorm");
    let stem = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "brainstorm".to_owned());
    let doc = dpl_workflows::mint_brainstorm(&scaffold, &stem);
    let status = match dpl_workflows::save_brainstorm(&dir, &doc) {
        Ok(()) => "Board opened — type the massive idea and add it.".to_owned(),
        Err(error) => format!("Board opened in memory only — save failed: {error}"),
    };
    state.brainstorm.board = Some(Board::new(dir, doc, Some(status)));
    project(state);
}

/// The operator asked for ideas: ask every proposer that can answer now,
/// each in its own wave. Another proposer thinking is no reason to refuse
/// this one; the same proposer thinking is, and it is said by name.
pub(super) fn assist(state: &mut Shared) {
    let Some(board) = &mut state.brainstorm.board else {
        return;
    };
    if !state.assist.enabled {
        board.status = Some("Assist is off — the ⚡ chip by the composer turns it on.".to_owned());
        project(state);
        return;
    }
    if board.doc.seed.trim().is_empty() {
        board.status = Some("Seed the board first — suggestions grow from the idea.".to_owned());
        project(state);
        return;
    }
    let mut asked = Vec::new();
    let mut still = Vec::new();
    match ask_imagine(state) {
        Asked::Yes => asked.push(Proposer::Imagine),
        Asked::StillThinking => still.push(Proposer::Imagine),
        Asked::No(_) => {}
    }
    let providers: Vec<ProviderId> = state.runtimes.keys().copied().collect();
    let mut failed = Vec::new();
    for provider in providers {
        match ask_ai(state, provider) {
            Asked::Yes => asked.push(Proposer::Ai(provider)),
            Asked::StillThinking => still.push(Proposer::Ai(provider)),
            Asked::No(reason) if !reason.is_empty() => failed.push(reason),
            Asked::No(_) => {}
        }
    }
    let names = |proposers: &[Proposer]| {
        proposers
            .iter()
            .map(|proposer| proposer.label())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut said = Vec::new();
    if !asked.is_empty() {
        said.push(format!("{} thinking…", names(&asked)));
    }
    if !still.is_empty() {
        said.push(format!("{} still thinking…", names(&still)));
    }
    said.extend(failed);
    if said.is_empty() {
        said.push(
            "No AI can propose right now — connect one, or set XAI_API_KEY for Imagine.".to_owned(),
        );
    }
    if let Some(board) = &mut state.brainstorm.board {
        board.status = Some(said.join(" "));
    }
    project(state);
}

enum Asked {
    Yes,
    StillThinking,
    No(String),
}

/// Imagine, by API on a worker thread, when this session has its key.
fn ask_imagine(state: &mut Shared) -> Asked {
    let Some(board) = &state.brainstorm.board else {
        return Asked::No(String::new());
    };
    if board.thinking(Proposer::Imagine) {
        return Asked::StillThinking;
    }
    let Some(key) = dpl_ai_imagine::resolve_api_key() else {
        return Asked::No(String::new());
    };
    let seed = board.doc.seed.clone();
    let existing = board.texts();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("devpulse-brainstorm-assist".into())
        .spawn(move || {
            use dpl_ai_imagine::SuggestClient as _;
            let result = dpl_ai_imagine::SystemImagineClient.suggest_ideas(&key, &seed, &existing);
            let _ = tx.send(result);
        });
    if spawned.is_err() {
        return Asked::No("Imagine's worker could not start.".to_owned());
    }
    begin_wave(state, Proposer::Imagine, Arrival::Worker(rx));
    Asked::Yes
}

/// An AI with a live runtime, in the board's own session with it. With no
/// session yet the board asks for one and parks the prompt until it is
/// ready: a press that needs a second press reads as broken.
fn ask_ai(state: &mut Shared, provider: ProviderId) -> Asked {
    let proposer = Proposer::Ai(provider);
    let Some(board) = &state.brainstorm.board else {
        return Asked::No(String::new());
    };
    if board.thinking(proposer) {
        return Asked::StillThinking;
    }
    let text = dpl_ai_imagine::suggest_prompt(&board.doc.seed, &board.texts());
    let session = state.brainstorm.sessions.entry(provider).or_default();
    session.reply.clear();
    let sent = match session.id.clone() {
        Some(provider_session_id) => {
            let sent = send_seam_command(
                state,
                provider,
                RuntimeCommand::Prompt {
                    provider_session_id: provider_session_id.clone(),
                    text,
                    modes: Vec::new(),
                },
            );
            if sent {
                super::ai_call_started(state, provider, &provider_session_id, "");
            }
            sent
        }
        None if session.requested => {
            session.parked = Some(text);
            true
        }
        None => {
            session.requested = true;
            session.parked = Some(text);
            send_seam_command(state, provider, RuntimeCommand::NewSession)
        }
    };
    if !sent {
        // Undo the parking, or the next SessionReady would fire a prompt
        // for a wave nobody is tracking.
        if let Some(session) = state.brainstorm.sessions.get_mut(&provider) {
            session.requested = false;
            session.parked = None;
        }
        return Asked::No(format!("{} could not be asked.", proposer.label()));
    }
    begin_wave(state, proposer, Arrival::Runtime);
    Asked::Yes
}

fn begin_wave(state: &mut Shared, proposer: Proposer, arrival: Arrival) {
    let job = state.fabric.mint_job();
    if let Some(board) = &mut state.brainstorm.board {
        board.waves.push(Wave {
            proposer,
            job,
            started: Instant::now(),
            arrival,
        });
    }
    state.fabric.publish_job(dpl_fabric::JobEvent::Queued {
        job,
        label: format!("brainstorm · {}", proposer.label()),
    });
}

/// Each frame: end one wave that answered on its worker, or that passed
/// the deadline. One per call, so each keeps its own undo step.
pub(super) fn poll(state: &mut Shared) -> bool {
    let Some(board) = &mut state.brainstorm.board else {
        return false;
    };
    let mut ready: Option<(usize, Result<Vec<String>, String>)> = None;
    for (index, wave) in board.waves.iter().enumerate() {
        // Overdue first, whatever the arrival: a proposer that never answers
        // is the one failure with no natural end.
        if wave.started.elapsed() > WAVE_DEADLINE {
            ready = Some((
                index,
                Err(format!(
                    "did not answer within {} s",
                    WAVE_DEADLINE.as_secs()
                )),
            ));
            break;
        }
        let Arrival::Worker(rx) = &wave.arrival else {
            continue;
        };
        // The probe IS the receive: keep what it found.
        match rx.try_recv() {
            Ok(result) => {
                ready = Some((index, result));
                break;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                ready = Some((index, Err("its worker stopped".to_owned())));
                break;
            }
        }
    }
    let Some((index, result)) = ready else {
        return false;
    };
    let wave = board.waves.remove(index);
    // An AI given up on is told to stop, and its half-written reply is
    // forgotten, so the next wave does not inherit it.
    if let (Proposer::Ai(provider), Err(_)) = (wave.proposer, &result) {
        if let Some(session) = state.brainstorm.sessions.get_mut(&provider) {
            session.reply.clear();
            session.parked = None;
            if let Some(provider_session_id) = session.id.clone() {
                send_seam_command(
                    state,
                    provider,
                    RuntimeCommand::Cancel {
                        provider_session_id: provider_session_id.clone(),
                    },
                );
                super::ai_call_finished(
                    state,
                    &provider_session_id,
                    super::AiOutcome::Error(super::AiFailureClass::Runtime),
                );
            }
        }
    }
    finish_wave(state, wave, result);
    true
}

/// Land a wave's result, or name why it brought nothing.
fn finish_wave(state: &mut Shared, wave: Wave, result: Result<Vec<String>, String>) {
    let Some(board) = &mut state.brainstorm.board else {
        return;
    };
    let label = wave.proposer.label();
    let event = match result {
        Ok(ideas) => {
            let landed = board.land(wave.proposer, ideas);
            let noun = if landed == 1 { "idea" } else { "ideas" };
            board.status = Some(format!(
                "{label} proposed {landed} {noun} — yours to keep or cut."
            ));
            board.save("Proposals");
            dpl_fabric::JobEvent::Done {
                job: wave.job,
                out: format!("{landed} ideas"),
            }
        }
        Err(reason) => {
            // Named, not swallowed: answering in prose and never answering
            // are different problems, and only one is worth asking again.
            board.status = Some(format!("{label}: {reason}."));
            dpl_fabric::JobEvent::Failed {
                job: wave.job,
                error: reason,
            }
        }
    };
    state.fabric.publish_job(event);
    project(state);
}

// ── the board's sessions on the seam ────────────────────────────────────
// Each hook answers whether the event was the board's. They run first in
// the seam's arms, so a board session never reaches the operator's chats.

fn owns(state: &Shared, provider: ProviderId, provider_session_id: &str) -> bool {
    state
        .brainstorm
        .sessions
        .get(&provider)
        .and_then(|session| session.id.as_deref())
        == Some(provider_session_id)
}

/// A session became ready. When the board asked for it, it is the board's:
/// claimed before any projection, and its parked prompt goes out.
pub(super) fn session_ready(
    state: &mut Shared,
    provider: ProviderId,
    provider_session_id: &str,
) -> bool {
    let Some(session) = state.brainstorm.sessions.get_mut(&provider) else {
        return false;
    };
    if !session.requested {
        return false;
    }
    session.requested = false;
    session.id = Some(provider_session_id.to_owned());
    tracing::info!(%provider, "board session ready");
    let Some(text) = session.parked.take() else {
        return true;
    };
    let sent = send_seam_command(
        state,
        provider,
        RuntimeCommand::Prompt {
            provider_session_id: provider_session_id.to_owned(),
            text,
            modes: Vec::new(),
        },
    );
    if sent {
        super::ai_call_started(state, provider, provider_session_id, "");
    } else {
        end_without_answer(state, provider, "could not be asked");
    }
    true
}

/// A chunk of an answer on a board session: kept for the board.
pub(super) fn text(
    state: &mut Shared,
    provider: ProviderId,
    provider_session_id: &str,
    chunk: &str,
) -> bool {
    if !owns(state, provider, provider_session_id) {
        return false;
    }
    super::ai_first_token(state, provider_session_id);
    if let Some(session) = state.brainstorm.sessions.get_mut(&provider) {
        session.reply.push_str(chunk);
    }
    true
}

/// A board turn ended: read the whole reply through the one idea parser,
/// and land it under the AI's name, if its wave is still out.
pub(super) fn turn_finished(
    state: &mut Shared,
    provider: ProviderId,
    provider_session_id: &str,
) -> bool {
    if !owns(state, provider, provider_session_id) {
        return false;
    }
    super::ai_call_finished(state, provider_session_id, super::AiOutcome::Ok);
    let reply = state
        .brainstorm
        .sessions
        .get_mut(&provider)
        .map(|session| std::mem::take(&mut session.reply))
        .unwrap_or_default();
    let proposer = Proposer::Ai(provider);
    let Some(board) = &mut state.brainstorm.board else {
        return true;
    };
    // The wave this answers ends here. A reply after the deadline gave up
    // on it lands nothing: a board must not change from a wave declared
    // over (`93339167`).
    let Some(wave) = board.end_wave(proposer) else {
        tracing::info!(%provider, "board reply arrived with no wave out; dropped");
        return true;
    };
    let result = dpl_ai_imagine::ideas_from_lines(&reply, &board.texts())
        .map_err(|reason| format!("answered, but {reason}"));
    finish_wave(state, wave, result);
    true
}

/// A board turn failed: its wave ends with the AI's reason.
pub(super) fn failure(state: &mut Shared, provider: ProviderId, failure: &RuntimeFailure) -> bool {
    let Some(provider_session_id) = failure.provider_session_id.as_deref() else {
        return false;
    };
    if !owns(state, provider, provider_session_id) {
        return false;
    }
    super::ai_call_finished(
        state,
        provider_session_id,
        super::AiOutcome::Error(super::AiFailureClass::Runtime),
    );
    end_without_answer(state, provider, &failure.reason);
    true
}

/// A board turn asked to use a tool. Proposing ideas needs none, so it is
/// declined, and the board says so; the turn carries on without it.
pub(super) fn permission(
    state: &mut Shared,
    provider: ProviderId,
    provider_session_id: &str,
    request_id: u64,
) -> bool {
    if !owns(state, provider, provider_session_id) {
        return false;
    }
    send_seam_command(
        state,
        provider,
        RuntimeCommand::ResolvePermission {
            request_id,
            option_id: None,
        },
    );
    if let Some(board) = &mut state.brainstorm.board {
        board.status = Some(format!(
            "{} asked to use a tool; the board declined, so it answers from what it knows.",
            Proposer::Ai(provider).label()
        ));
    }
    project(state);
    true
}

/// The AI's runtime ended: its board session is gone with it, and a wave
/// still out ends now rather than at the deadline.
pub(super) fn stopped(state: &mut Shared, provider: ProviderId) {
    if state.brainstorm.sessions.remove(&provider).is_some() {
        end_without_answer(state, provider, "stopped before it answered");
    }
}

fn end_without_answer(state: &mut Shared, provider: ProviderId, reason: &str) {
    if let Some(session) = state.brainstorm.sessions.get_mut(&provider) {
        session.reply.clear();
        session.parked = None;
    }
    let Some(board) = &mut state.brainstorm.board else {
        return;
    };
    if let Some(wave) = board.end_wave(Proposer::Ai(provider)) {
        finish_wave(state, wave, Err(reason.to_owned()));
    }
}

// ── the operator's edits ────────────────────────────────────────────────

/// The ONE write path: checkpoint → apply → save → project. A refused op
/// rolls the checkpoint back and names its issues.
pub(super) fn apply_op(state: &mut Shared, op: &BrainstormOp) {
    let Some(board) = &mut state.brainstorm.board else {
        return;
    };
    board.checkpoint();
    match dpl_workflows::apply(&mut board.doc, op) {
        Ok(()) => {
            board.status = None;
            board.save("Edit");
        }
        Err(issues) => {
            // The checkpoint pushed a snapshot equal to the unchanged doc;
            // pop it so a refusal never pollutes the undo reach.
            board.undo.pop();
            board.status = Some(
                issues
                    .iter()
                    .map(|issue| issue.message.as_str())
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
        }
    }
    project(state);
}

/// Undo or redo, persisted like any edit.
pub(super) fn history_jump(state: &mut Shared, back: bool) {
    let Some(board) = &mut state.brainstorm.board else {
        return;
    };
    let (from, to) = if back {
        (&mut board.undo, &mut board.redo)
    } else {
        (&mut board.redo, &mut board.undo)
    };
    if let Some(previous) = from.pop() {
        to.push(std::mem::replace(&mut board.doc, previous));
        board.status = None;
        if let Err(error) = dpl_workflows::save_brainstorm(&board.dir, &board.doc) {
            board.status = Some(format!("History jump unsaved — {error}"));
        }
    } else {
        board.status = Some(
            if back {
                "Nothing to undo."
            } else {
                "Nothing to redo."
            }
            .to_owned(),
        );
    }
    project(state);
}

/// Save the converged board's intake answers, announce them, and open them
/// in the workflow editor.
pub(super) fn promote(state: &mut Shared, ctx: &egui::Context) {
    let Some(board) = &mut state.brainstorm.board else {
        return;
    };
    let announce = match dpl_workflows::distill(&board.doc) {
        Ok(prefill) => match dpl_workflows::save_intake_prefill(&board.dir, &prefill) {
            Ok(()) => {
                board.status = Some(format!(
                    "Promoted — {} intake answers staged in {}.",
                    prefill.len(),
                    board.dir.display()
                ));
                Some((prefill.len(), board.dir.clone()))
            }
            Err(error) => {
                board.status = Some(format!("Promote failed to save: {error}"));
                None
            }
        },
        Err(issues) => {
            board.status = Some(
                issues
                    .iter()
                    .map(|issue| issue.message.as_str())
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
            None
        }
    };
    // The promote is a durable transcript fact, not only a status line the
    // next op overwrites.
    if let Some((answers, dir)) = announce {
        let interaction = InteractionId(state.next_interaction_id);
        state.next_interaction_id = state.next_interaction_id.saturating_add(1);
        if let Err(error) = state.window.register_brainstorm_promoted(
            interaction,
            answers,
            &dir.display().to_string(),
        ) {
            tracing::warn!(%error, "the promote announce could not register");
        }
        open_workflows(
            state,
            ctx,
            dpl_fabric::WorkflowRequest::OpenIntakeSource(dir.join(dpl_workflows::PREFILL_FILE)),
        );
    }
    project(state);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::project::tests::{host, scratch};
    use dpl_ai_core::adapter::{
        ProviderRuntime, RuntimeCapabilities, RuntimeEvent, RuntimeFailureKind, RuntimeSendError,
    };
    use std::sync::{Arc, Mutex};

    const CODEX: ProviderId = dpl_ai_codex::PROVIDER;
    const BOARD: &str = "board-thread";

    /// A live AI that keeps every command it is sent.
    struct Recording(Arc<Mutex<Vec<RuntimeCommand>>>);

    impl ProviderRuntime for Recording {
        fn provider(&self) -> ProviderId {
            CODEX
        }
        fn try_send(&self, command: RuntimeCommand) -> Result<(), RuntimeSendError> {
            self.0.lock().unwrap().push(command);
            Ok(())
        }
        fn try_event(&self) -> Result<Option<RuntimeEvent>, RuntimeSendError> {
            Ok(None)
        }
        fn capabilities(&self) -> Option<RuntimeCapabilities> {
            None
        }
    }

    /// A host with a live Codex and an open, seeded board.
    fn live(tag: &str, seed: &str) -> (Shared, Arc<Mutex<Vec<RuntimeCommand>>>) {
        let root = scratch(tag);
        let mut state = host(&root.join("machine"));
        let sent = Arc::new(Mutex::new(Vec::new()));
        state
            .runtimes
            .insert(CODEX, Box::new(Recording(Arc::clone(&sent))));
        let scaffold = dpl_workflows::brainstorm_scaffold("breakdown").expect("registered");
        let mut doc = dpl_workflows::mint_brainstorm(&scaffold, "waves");
        doc.seed = seed.to_owned();
        state.brainstorm.board = Some(Board::new(root.join("board"), doc, None));
        state.assist.enabled = true;
        (state, sent)
    }

    /// Ask Codex and let its board session come up.
    fn asked(state: &mut Shared) {
        assert!(matches!(ask_ai(state, CODEX), Asked::Yes));
        assert!(session_ready(state, CODEX, BOARD));
    }

    fn reply(state: &mut Shared, text: &str) -> bool {
        assert!(super::text(state, CODEX, BOARD, text));
        turn_finished(state, CODEX, BOARD)
    }

    fn board(state: &Shared) -> &Board {
        state.brainstorm.board.as_ref().expect("open")
    }

    #[test]
    fn an_ai_is_asked_in_the_boards_own_session_and_its_ideas_land_under_its_name() {
        let (mut state, sent) = live("board-wave", "a launch video");
        assert!(matches!(ask_ai(&mut state, CODEX), Asked::Yes));
        assert!(matches!(ask_ai(&mut state, CODEX), Asked::StillThinking));
        assert_eq!(*sent.lock().unwrap(), [RuntimeCommand::NewSession]);

        assert!(session_ready(&mut state, CODEX, BOARD));
        assert!(
            !session_ready(&mut state, CODEX, "operator-chat"),
            "only the session the board asked for is the board's"
        );
        let prompt = sent.lock().unwrap().last().cloned();
        assert!(
            matches!(&prompt, Some(RuntimeCommand::Prompt { provider_session_id, text, .. })
                if provider_session_id == BOARD && text.contains("a launch video")),
            "{prompt:?}"
        );
        assert!(
            !super::text(&mut state, CODEX, "operator-chat", "not ours"),
            "an operator chat's words stay in the chat"
        );
        assert!(reply(
            &mut state,
            "Here are some angles:\n- Open on the failure\n"
        ));
        let board = board(&state);
        assert!(board.waves.is_empty(), "an answer ends its wave");
        let proposers: Vec<_> = board
            .doc
            .items
            .iter()
            .map(|item| (item.text.as_str(), item.proposer.as_deref()))
            .collect();
        assert_eq!(proposers, [("Open on the failure", Some("codex"))]);
        assert_eq!(board.undo.len(), 1, "a wave is one undo step");
        assert_eq!(
            board.status.as_deref(),
            Some("Codex proposed 1 idea — yours to keep or cut.")
        );
    }

    #[test]
    fn an_overdue_wave_is_cancelled_and_its_late_reply_lands_nothing() {
        let (mut state, sent) = live("board-deadline", "a launch video");
        asked(&mut state);
        state.brainstorm.board.as_mut().unwrap().waves[0].started =
            Instant::now() - WAVE_DEADLINE - Duration::from_secs(1);
        assert!(poll(&mut state));
        assert_eq!(
            sent.lock().unwrap().last(),
            Some(&RuntimeCommand::Cancel {
                provider_session_id: BOARD.into()
            })
        );
        assert_eq!(
            board(&state).status.as_deref(),
            Some("Codex: did not answer within 120 s.")
        );
        assert!(reply(&mut state, "- Too late\n"));
        assert!(
            board(&state).doc.items.is_empty(),
            "a board must not change from a wave declared over"
        );
    }

    #[test]
    fn prose_is_named_and_a_tool_ask_is_declined() {
        let (mut state, sent) = live("board-prose", "a launch video");
        asked(&mut state);
        assert!(permission(&mut state, CODEX, BOARD, 7));
        assert!(!permission(&mut state, CODEX, "operator-chat", 8));
        assert_eq!(
            sent.lock().unwrap().last(),
            Some(&RuntimeCommand::ResolvePermission {
                request_id: 7,
                option_id: None
            })
        );
        let paragraph = "I'd be glad to help. Before I start I want to understand who \
                         the audience is and how long the video should run, because the \
                         framing changes a great deal between a teaser and a walkthrough.";
        assert!(reply(&mut state, paragraph));
        let board = board(&state);
        assert!(board.doc.items.is_empty() && board.undo.is_empty());
        assert_eq!(
            board.status.as_deref(),
            Some("Codex: answered, but the reply held no usable idea lines.")
        );
    }

    #[test]
    fn a_failed_or_stopped_ai_ends_its_wave_and_forgets_its_session() {
        let (mut state, _) = live("board-failure", "a launch video");
        asked(&mut state);
        let refused = RuntimeFailure {
            kind: RuntimeFailureKind::Protocol,
            reason: "Codex refused turn/start".into(),
            provider_session_id: Some(BOARD.into()),
        };
        assert!(failure(&mut state, CODEX, &refused));
        assert!(board(&state).waves.is_empty());
        assert_eq!(
            board(&state).status.as_deref(),
            Some("Codex: Codex refused turn/start.")
        );

        assert!(matches!(ask_ai(&mut state, CODEX), Asked::Yes));
        stopped(&mut state, CODEX);
        assert!(board(&state).waves.is_empty());
        assert_eq!(
            board(&state).status.as_deref(),
            Some("Codex: stopped before it answered.")
        );
        assert!(
            !session_ready(&mut state, CODEX, "board-thread-2"),
            "a restarted AI's sessions are its chats until the board asks again"
        );
    }

    #[test]
    fn an_empty_seed_asks_no_one() {
        let (mut state, sent) = live("board-unseeded", "  ");
        assist(&mut state);
        assert!(sent.lock().unwrap().is_empty());
        assert_eq!(
            board(&state).status.as_deref(),
            Some("Seed the board first — suggestions grow from the idea.")
        );
    }
}
