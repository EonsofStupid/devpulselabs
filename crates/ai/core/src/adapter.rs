//! THE PROVIDER RUNTIME ADAPTER CONTRACT — one shape every live provider
//! speaks.
//!
//! CH1 contained no process transport, and live provider ownership was
//! blocked on the Chat provider-runtime ADR. This module is the answer.
//!
//! ## Why one contract and not a second Grok
//!
//! Grok grew a working runtime (`GrokAcpRuntime`) and Codex did not, so the
//! app ended up with a provider you can talk to and a provider that only
//! knows you are logged in. The instinct is to copy Grok's file. That yields
//! two runtimes with two vocabularies and two sets of signals, and the third
//! provider makes it three.
//!
//! Instead: the vocabulary below is provider-NEUTRAL, and each provider
//! implements [`ProviderRuntime`] over its own transport. The host then drives
//! every provider through one code path and emits ONE set of fabric signals,
//! so an operator's Codex turn and an operator's Grok turn are observable in
//! exactly the same way.
//!
//! Grok's existing types map onto these one-for-one — the vocabulary was
//! already neutral in shape, only Grok-named — so aligning it is a
//! translation, not a rewrite of a working runtime.
//!
//! ## The contract
//!
//! A runtime is a CHANNEL, never a blocking call: commands go in, events come
//! out, and the caller polls. Nothing here may block the UI thread, because
//! every implementation is driven from a frame.

use crate::activation::AccountSummary;
use crate::approval::PermissionMode;
use crate::provider::ProviderId;
use std::fmt;
use std::path::PathBuf;

/// What a connected runtime turned out to support.
///
/// Advertised by the provider at connect time, not assumed. A provider that
/// cannot list sessions is not broken — the surface simply must not offer it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RuntimeCapabilities {
    pub load_session: bool,
    pub list_sessions: bool,
    /// The runtime honours [`RuntimeCommand::SetPermissionMode`]. A runtime
    /// that does not is never sent one, so no setting is silently ignored.
    pub permission_modes: bool,
    /// The runtime answers the connector commands
    /// ([`RuntimeCommand::ListMcpServers`], [`RuntimeCommand::McpSignIn`],
    /// [`RuntimeCommand::ReloadMcpServers`]). Earns `Capability::Connectors`.
    pub connectors: bool,
}

/// One session as the PROVIDER describes it.
///
/// Distinct from chat's `SessionSummary`, which is how the APP describes a
/// session. The host translates; conflating them is how a provider's id
/// vocabulary leaks into the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSessionSummary {
    pub provider_session_id: String,
    pub title: Option<String>,
    pub working_directory: PathBuf,
    pub updated_at: Option<String>,
}

/// Persisted provider history, delivered only after an entire bounded load
/// succeeds. Native identities make replay distinguishable from live tokens.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeHistoryItem {
    pub provider_turn_id: String,
    pub provider_item_id: String,
    pub updates: Vec<RuntimeUpdate>,
}

/// A fragment of a turn, as it arrives.
#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeUpdate {
    UserText(String),
    AssistantText(String),
    ThoughtText(String),
    Tool(String),
    Plan(String),
    SessionInfo(String),
    AvailableCommands {
        count: usize,
    },
    Usage {
        used: u64,
        size: u64,
    },
    /// Anything the adapter recognised as real but has no typed slot for.
    /// Kept rather than dropped — an unknown update is evidence.
    Other(String),
}

/// Why a runtime could not do the thing.
///
/// Typed because the SURFACE reacts differently to each: a credential problem
/// offers sign-in, a launch problem offers install, backpressure is transient
/// and must not look like a failure the operator caused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeFailureKind {
    Launch,
    Protocol,
    CredentialUnavailable,
    Authentication,
    Unsupported,
    InvalidCommand,
    Backpressure,
    Timeout,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeFailure {
    pub kind: RuntimeFailureKind,
    pub reason: String,
    pub provider_session_id: Option<String>,
}

impl RuntimeFailure {
    pub fn new(kind: RuntimeFailureKind, reason: impl Into<String>) -> Self {
        Self {
            kind,
            reason: reason.into(),
            provider_session_id: None,
        }
    }

    pub fn for_session(
        kind: RuntimeFailureKind,
        reason: impl Into<String>,
        provider_session_id: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            reason: reason.into(),
            provider_session_id: Some(provider_session_id.into()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Exactly the four the protocol defines. No `Other`: a permission choice
/// the app cannot name is one it must not offer.
pub enum RuntimePermissionOptionKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePermissionOption {
    /// Named `option_id` to match `RuntimeCommand::ResolvePermission`, so the
    /// value the operator picks and the value sent back read the same.
    pub option_id: String,
    pub label: String,
    pub kind: RuntimePermissionOptionKind,
}

/// What the operator asked the provider to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeCommand {
    ListSessions {
        cursor: Option<String>,
    },
    NewSession,
    LoadSession {
        provider_session_id: String,
    },
    Prompt {
        provider_session_id: String,
        text: String,
        /// The composer modes standing when this turn was sent, as canonical
        /// slugs (`extended-thinking`, `style`, …), so each adapter maps ONE
        /// vocabulary to its own wire and a mode it cannot carry can be named
        /// back to the operator rather than dropped in silence. Empty sends
        /// the turn exactly as before.
        modes: Vec<String>,
    },
    /// Ask what each model accepts. Until this answers, an adapter carries no
    /// mode it has not verified (retired merge 10a, `model/list`).
    ListModels,
    /// Ask which MCP servers the provider holds, one page at a time. A page
    /// with a cursor continues the list it came from.
    ListMcpServers {
        cursor: Option<String>,
    },
    /// Begin signing one server in. The answer is a link for the operator to
    /// open; completion arrives later as [`RuntimeEvent::McpSignInFinished`].
    McpSignIn {
        name: String,
    },
    /// Re-read the connector configuration from disk. The next list shows
    /// what changed.
    ReloadMcpServers,
    Cancel {
        provider_session_id: String,
    },
    ResolvePermission {
        request_id: u64,
        option_id: Option<String>,
    },
    /// What the provider may do from now on (applies from the next turn).
    SetPermissionMode {
        mode: PermissionMode,
    },
    Shutdown,
}

/// What the provider says back.
#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeEvent {
    Connected {
        capabilities: RuntimeCapabilities,
    },
    SessionsPage {
        sessions: Vec<RuntimeSessionSummary>,
        next_cursor: Option<String>,
        replace: bool,
    },
    SessionReady {
        provider_session_id: String,
        is_new: bool,
    },
    /// Atomic native attachment and history snapshot. Never account these
    /// updates as live tokens; a failed load emits no partial snapshot.
    SessionLoaded {
        session: RuntimeSessionSummary,
        items: Vec<RuntimeHistoryItem>,
    },
    TurnStarted {
        provider_session_id: String,
    },
    SessionUpdate {
        provider_session_id: String,
        update: RuntimeUpdate,
    },
    PermissionRequested {
        request_id: u64,
        provider_session_id: String,
        summary: String,
        options: Vec<RuntimePermissionOption>,
    },
    TurnFinished {
        provider_session_id: String,
        stop_reason: String,
    },
    /// What each model accepts, as the provider's own catalogue says
    /// (`model/list`). The default model decides what a mode may carry.
    ModelsListed {
        models: Vec<ModelCapabilities>,
    },
    /// The provider would not read its model catalogue. Every mode stays
    /// unverified, and so refused; the provider itself is fine, so this is
    /// never a [`RuntimeEvent::Failure`].
    ModelsRefused {
        reason: String,
    },
    /// One page of the provider's MCP servers. `replace` starts the list over
    /// (a first page); otherwise the page continues it. Not session-scoped: a
    /// connector belongs to the provider, not to one thread.
    McpServersListed {
        servers: Vec<crate::connector::McpServer>,
        next_cursor: Option<String>,
        replace: bool,
    },
    /// One server's connection changed, unprompted: a server can die after
    /// the list was taken.
    McpServerConnection {
        name: String,
        connection: crate::connector::McpConnection,
        failure: Option<String>,
    },
    /// Where to send the operator to sign `name` in. Held for them to open,
    /// never launched.
    McpSignInUrl {
        name: String,
        url: String,
    },
    /// A sign-in finished, for good or ill, including one the provider
    /// would not start.
    McpSignInFinished {
        name: String,
        success: bool,
        error: Option<String>,
    },
    /// A connector list or re-read the provider refused. The connectors stay
    /// as last known; the provider itself is fine, so this is never a
    /// [`RuntimeEvent::Failure`] (which would end the provider's session
    /// listing and mark it failed).
    McpListFailed {
        reason: String,
    },
    /// The account the provider's own CLI is signed in with, as the CLI
    /// reports it. `None` means signed out: nothing can be sent until the
    /// operator signs in, however healthy the process looks.
    Account(Option<AccountSummary>),
    Failure(RuntimeFailure),
    Stopped,
}

/// One model, as its provider's catalogue advertises it. Read strictly: a
/// capability not advertised here is not assumed, so no mode field is put on
/// a turn on the strength of a guess.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCapabilities {
    pub id: String,
    pub display_name: String,
    /// The one a turn uses when none is chosen.
    pub is_default: bool,
    /// The reasoning efforts this model accepts (an open, per-model set).
    pub reasoning_efforts: Vec<String>,
    pub default_reasoning_effort: Option<String>,
    pub supports_personality: bool,
}

impl ModelCapabilities {
    /// Whether this model advertises `effort`, exactly as named.
    pub fn advertises_effort(&self, effort: &str) -> bool {
        self.reasoning_efforts.iter().any(|e| e == effort)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeSendError {
    /// The command queue is full. Transient — retry, never a failure to show.
    Full,
    /// The runtime is gone. Terminal for this handle.
    Closed,
}

impl fmt::Display for RuntimeSendError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full => formatter.write_str("the provider command queue is full"),
            Self::Closed => formatter.write_str("the provider runtime is closed"),
        }
    }
}

impl std::error::Error for RuntimeSendError {}

/// A live provider process, as the host sees it.
///
/// Deliberately tiny. Everything specific — the executable, the wire format,
/// the handshake, the retry policy — lives behind the implementation, because
/// that is the ONLY part that legitimately differs between providers.
///
/// `Send` because the host owns these in shared state.
pub trait ProviderRuntime: Send {
    /// Which provider this runtime speaks for. The host stamps every signal
    /// with it, so one code path can serve them all.
    fn provider(&self) -> ProviderId;

    /// Queue a command. Never blocks.
    fn try_send(&self, command: RuntimeCommand) -> Result<(), RuntimeSendError>;

    /// Take the next event, if one is waiting. Never blocks.
    fn try_event(&self) -> Result<Option<RuntimeEvent>, RuntimeSendError>;

    /// The capabilities the provider advertised at connect, if it has
    /// connected. `None` before `Connected` arrives — a runtime must not
    /// claim capability it has not been told it has.
    fn capabilities(&self) -> Option<RuntimeCapabilities>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_queue_is_transient_and_a_closed_runtime_is_not() {
        assert_eq!(
            RuntimeSendError::Full.to_string(),
            "the provider command queue is full"
        );
        assert_ne!(RuntimeSendError::Full, RuntimeSendError::Closed);
    }

    #[test]
    fn a_failure_can_name_the_session_it_belongs_to() {
        let loose = RuntimeFailure::new(RuntimeFailureKind::Launch, "no executable");
        assert_eq!(loose.provider_session_id, None);
        let scoped =
            RuntimeFailure::for_session(RuntimeFailureKind::Protocol, "bad frame", "session-1");
        assert_eq!(scoped.provider_session_id.as_deref(), Some("session-1"));
    }
}
