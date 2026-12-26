//! Provider registry and provider-neutral Chat state.
//!
//! CH1 contained no process transport, and live provider ownership was
//! blocked on the Chat provider-runtime ADR. The runtime adapter contract
//! every live provider implements lives in `dpl_ai_core::adapter`; this crate
//! holds each registered provider's conversations, keyed by its id.

use dpl_ai_core::activation::{AccountSummary, ActivationState};
use dpl_ai_core::capability::Capability;
use dpl_ai_core::event::ChatEventContent;
use dpl_ai_core::provider::ProviderId;
use dpl_ai_core::registration::{OnMachine, ProviderRegistration};
use dpl_ai_core::turn::TurnId;
use dpl_chat_core::{
    ChatEvent, ChatEventId, ChatSessionId, SessionGroup, SessionState, SessionSummary,
};
mod archive;

use std::collections::{BTreeMap, HashSet};
use std::fmt;

#[derive(Debug, Clone)]
struct ProviderEntry {
    registration: ProviderRegistration,
    sessions: Vec<SessionSummary>,
    events: Vec<ChatEvent>,
    active_session: Option<ChatSessionId>,
    drafts: BTreeMap<Option<ChatSessionId>, String>,
}

#[derive(Debug, Clone)]
pub struct ProviderView {
    pub registration: ProviderRegistration,
    pub sessions: Vec<SessionSummary>,
    pub events: Vec<ChatEvent>,
    pub active_session: Option<ChatSessionId>,
    pub draft: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    DuplicateProvider(ProviderId),
    UnknownProvider(ProviderId),
    UnknownSession {
        provider: ProviderId,
        session: ChatSessionId,
    },
    CapabilityNotDeclared {
        provider: ProviderId,
        capability: Capability,
    },
    SessionProviderMismatch {
        expected: ProviderId,
        actual: ProviderId,
    },
    /// A chat's name must have words in it, and no more than
    /// [`MAX_TITLE_CHARS`] characters.
    InvalidTitle {
        provider: ProviderId,
        session: ChatSessionId,
    },
}

/// The longest name a person may give a chat.
pub const MAX_TITLE_CHARS: usize = 200;

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateProvider(id) => write!(f, "provider {id} was registered twice"),
            Self::UnknownProvider(id) => write!(f, "provider {id} is not registered"),
            Self::UnknownSession { provider, session } => {
                write!(f, "session {session} is not registered for {provider}")
            }
            Self::CapabilityNotDeclared {
                provider,
                capability,
            } => write!(f, "{provider} did not declare capability {capability:?}"),
            Self::SessionProviderMismatch { expected, actual } => {
                write!(f, "session belongs to {actual}, not {expected}")
            }
            Self::InvalidTitle { provider, session } => write!(
                f,
                "session {session} of {provider} needs a name of 1 to {MAX_TITLE_CHARS} characters"
            ),
        }
    }
}

impl std::error::Error for RegistryError {}

#[derive(Debug, Clone, Default)]
pub struct ChatRuntime {
    providers: Vec<ProviderEntry>,
    selected_provider: Option<ProviderId>,
    // Opaque conversations do not register providers or import authority.
    archived_unavailable_providers: Vec<serde_json::Value>,
}

impl ChatRuntime {
    pub fn try_from_registrations(
        registrations: impl IntoIterator<Item = ProviderRegistration>,
    ) -> Result<Self, RegistryError> {
        let mut seen = HashSet::new();
        let mut providers = Vec::new();

        for registration in registrations {
            let provider_id = registration.manifest.descriptor.id;
            if !seen.insert(provider_id) {
                return Err(RegistryError::DuplicateProvider(provider_id));
            }
            providers.push(ProviderEntry {
                registration,
                sessions: Vec::new(),
                events: Vec::new(),
                active_session: None,
                drafts: BTreeMap::new(),
            });
        }

        let selected_provider = providers
            .first()
            .map(|entry| entry.registration.manifest.descriptor.id);
        Ok(Self {
            providers,
            selected_provider,
            archived_unavailable_providers: Vec::new(),
        })
    }

    pub fn provider_views(&self) -> Vec<ProviderView> {
        self.providers
            .iter()
            .map(|entry| ProviderView {
                registration: entry.registration.clone(),
                sessions: entry.sessions.clone(),
                events: entry.events.clone(),
                active_session: entry.active_session,
                draft: entry
                    .drafts
                    .get(&entry.active_session)
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect()
    }

    pub fn provider_view(&self, provider_id: ProviderId) -> Option<ProviderView> {
        self.providers
            .iter()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .map(Self::view)
    }

    pub const fn selected_provider_id(&self) -> Option<ProviderId> {
        self.selected_provider
    }

    pub fn selected_provider(&self) -> Option<ProviderView> {
        let selected = self.selected_provider?;
        self.providers
            .iter()
            .find(|entry| entry.registration.manifest.descriptor.id == selected)
            .map(Self::view)
    }

    pub fn select_provider(&mut self, provider_id: ProviderId) -> Result<(), RegistryError> {
        if self
            .providers
            .iter()
            .any(|entry| entry.registration.manifest.descriptor.id == provider_id)
        {
            self.selected_provider = Some(provider_id);
            Ok(())
        } else {
            Err(RegistryError::UnknownProvider(provider_id))
        }
    }

    pub fn select_session(
        &mut self,
        provider_id: ProviderId,
        session_id: ChatSessionId,
    ) -> Result<(), RegistryError> {
        let entry = self
            .providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))?;
        let session = entry
            .sessions
            .iter_mut()
            .find(|session| session.id == session_id)
            .ok_or(RegistryError::UnknownSession {
                provider: provider_id,
                session: session_id,
            })?;
        if session.group != SessionGroup::Pinned {
            session.group = SessionGroup::Active;
        }
        entry.active_session = Some(session_id);
        self.selected_provider = Some(provider_id);
        Ok(())
    }

    pub fn upsert_session(
        &mut self,
        provider_id: ProviderId,
        session: SessionSummary,
    ) -> Result<(), RegistryError> {
        if session.provider_id != provider_id {
            return Err(RegistryError::SessionProviderMismatch {
                expected: provider_id,
                actual: session.provider_id,
            });
        }
        let entry = self.entry_mut(provider_id)?;
        if let Some(existing) = entry
            .sessions
            .iter_mut()
            .find(|existing| existing.id == session.id)
        {
            *existing = session;
        } else {
            entry.sessions.push(session);
        }
        if entry.active_session.is_none() {
            entry.active_session = entry.sessions.first().map(|item| item.id);
        }
        Ok(())
    }

    /// Give one chat a new name. The name is trimmed; an empty or overlong
    /// one is refused and the old name stays.
    pub fn rename_session(
        &mut self,
        provider_id: ProviderId,
        session_id: ChatSessionId,
        title: &str,
    ) -> Result<(), RegistryError> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
            return Err(RegistryError::InvalidTitle {
                provider: provider_id,
                session: session_id,
            });
        }
        let entry = self.entry_mut(provider_id)?;
        let session = entry
            .sessions
            .iter_mut()
            .find(|session| session.id == session_id)
            .ok_or(RegistryError::UnknownSession {
                provider: provider_id,
                session: session_id,
            })?;
        session.title = title.to_owned();
        Ok(())
    }

    pub fn set_session_state(
        &mut self,
        provider_id: ProviderId,
        session_id: ChatSessionId,
        state: SessionState,
    ) -> Result<(), RegistryError> {
        let entry = self.entry_mut(provider_id)?;
        let session = entry
            .sessions
            .iter_mut()
            .find(|session| session.id == session_id)
            .ok_or(RegistryError::UnknownSession {
                provider: provider_id,
                session: session_id,
            })?;
        session.state = state;
        Ok(())
    }

    /// Commit one completely loaded native snapshot without restoring other
    /// sessions or importing provider authority. The host saves the previous
    /// project revision before replacement and attaches the live binding only
    /// after this succeeds. Every draft, including inactive drafts, survives.
    pub fn replace_session_history(
        &mut self,
        provider_id: ProviderId,
        session: SessionSummary,
        events: Vec<ChatEvent>,
    ) -> Result<(), String> {
        if session.provider_id != provider_id
            || events
                .iter()
                .any(|event| event.provider_id != provider_id || event.session_id != session.id)
        {
            return Err("Native history contains mismatched provider/session identities".into());
        }
        let mut next = self.clone();
        let entry = next
            .entry_mut(provider_id)
            .map_err(|error| error.to_string())?;
        if entry.sessions.iter().any(|old| {
            (old.id == session.id && old.provider_session_id != session.provider_session_id)
                || (old.id != session.id
                    && session.provider_session_id.is_some()
                    && old.provider_session_id == session.provider_session_id)
        }) {
            return Err(
                "Native history would change or duplicate an existing session identity".into(),
            );
        }
        let id = session.id;
        next.upsert_session(provider_id, session)
            .map_err(|error| error.to_string())?;
        let entry = next
            .entry_mut(provider_id)
            .map_err(|error| error.to_string())?;
        entry.events.retain(|event| event.session_id != id);
        entry.events.extend(events);
        entry.active_session = Some(id);
        next.selected_provider = Some(provider_id);
        // The same bounds, duplicate-ID checks and content validation as a
        // durable project save. Validate the clone, never read-only restore it.
        next.archive()?;
        *self = next;
        Ok(())
    }

    pub fn append_event(
        &mut self,
        provider_id: ProviderId,
        event: ChatEvent,
    ) -> Result<(), RegistryError> {
        if event.provider_id != provider_id {
            return Err(RegistryError::SessionProviderMismatch {
                expected: provider_id,
                actual: event.provider_id,
            });
        }
        let entry = self.entry_mut(provider_id)?;
        if !entry
            .sessions
            .iter()
            .any(|session| session.id == event.session_id)
        {
            return Err(RegistryError::UnknownSession {
                provider: provider_id,
                session: event.session_id,
            });
        }
        entry.events.push(event);
        Ok(())
    }

    pub fn append_assistant_chunk(
        &mut self,
        provider_id: ProviderId,
        session_id: ChatSessionId,
        turn_id: TurnId,
        event_id: ChatEventId,
        chunk: &str,
    ) -> Result<(), RegistryError> {
        let entry = self.entry_mut(provider_id)?;
        if !entry
            .sessions
            .iter()
            .any(|session| session.id == session_id)
        {
            return Err(RegistryError::UnknownSession {
                provider: provider_id,
                session: session_id,
            });
        }
        if let Some(last) = entry.events.last_mut() {
            if last.session_id == session_id && last.turn_id.as_ref() == Some(&turn_id) {
                if let ChatEventContent::AssistantMessage(body) = &mut last.content {
                    body.push_str(chunk);
                    return Ok(());
                }
            }
        }
        entry.events.push(ChatEvent {
            id: event_id,
            provider_id,
            session_id,
            turn_id: Some(turn_id),
            content: ChatEventContent::AssistantMessage(chunk.to_owned()),
        });
        Ok(())
    }

    pub fn append_status_chunk(
        &mut self,
        provider_id: ProviderId,
        session_id: ChatSessionId,
        turn_id: TurnId,
        event_id: ChatEventId,
        chunk: &str,
    ) -> Result<(), RegistryError> {
        const MAX_ACTIVITY_BYTES: usize = 16 * 1_024;
        let entry = self.entry_mut(provider_id)?;
        if !entry
            .sessions
            .iter()
            .any(|session| session.id == session_id)
        {
            return Err(RegistryError::UnknownSession {
                provider: provider_id,
                session: session_id,
            });
        }
        if let Some(last) = entry.events.last_mut() {
            if last.session_id == session_id && last.turn_id.as_ref() == Some(&turn_id) {
                if let ChatEventContent::StatusUpdated(body) = &mut last.content {
                    let remaining = MAX_ACTIVITY_BYTES.saturating_sub(body.len());
                    if remaining > 0 {
                        let mut boundary = chunk.len().min(remaining);
                        while !chunk.is_char_boundary(boundary) {
                            boundary -= 1;
                        }
                        body.push_str(&chunk[..boundary]);
                    }
                    return Ok(());
                }
            }
        }
        let mut boundary = chunk.len().min(MAX_ACTIVITY_BYTES);
        while !chunk.is_char_boundary(boundary) {
            boundary -= 1;
        }
        entry.events.push(ChatEvent {
            id: event_id,
            provider_id,
            session_id,
            turn_id: Some(turn_id),
            content: ChatEventContent::StatusUpdated(chunk[..boundary].to_owned()),
        });
        Ok(())
    }

    pub fn replace_sessions(
        &mut self,
        provider_id: ProviderId,
        sessions: Vec<SessionSummary>,
    ) -> Result<(), RegistryError> {
        let entry = self
            .providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))?;
        let valid_active = entry
            .active_session
            .is_some_and(|active| sessions.iter().any(|session| session.id == active));
        entry.sessions = sessions;
        if !valid_active {
            entry.active_session = entry.sessions.first().map(|session| session.id);
        }
        Ok(())
    }

    pub fn qualify_capabilities(
        &mut self,
        provider_id: ProviderId,
        capabilities: impl IntoIterator<Item = Capability>,
    ) -> Result<(), RegistryError> {
        let entry = self
            .providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))?;
        for capability in capabilities {
            if !entry
                .registration
                .manifest
                .target_capabilities
                .contains(&capability)
            {
                return Err(RegistryError::CapabilityNotDeclared {
                    provider: provider_id,
                    capability,
                });
            }
            entry.registration.qualified_capabilities.insert(capability);
        }
        Ok(())
    }

    /// Qualification belongs to a live profile/connection, not its archive.
    pub fn revoke_capabilities(
        &mut self,
        provider_id: ProviderId,
        capabilities: impl IntoIterator<Item = Capability>,
    ) -> Result<(), RegistryError> {
        let entry = self.entry_mut(provider_id)?;
        for capability in capabilities {
            entry
                .registration
                .qualified_capabilities
                .remove(&capability);
        }
        Ok(())
    }

    pub fn set_activation(
        &mut self,
        provider_id: ProviderId,
        activation: ActivationState,
    ) -> Result<(), RegistryError> {
        let entry = self
            .providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))?;
        entry.registration.activation = activation;
        Ok(())
    }

    /// What the machine scan saw for a provider (AH1a).
    pub fn set_on_machine(
        &mut self,
        provider_id: ProviderId,
        on_machine: OnMachine,
    ) -> Result<(), RegistryError> {
        let entry = self
            .providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))?;
        entry.registration.on_machine = Some(on_machine);
        Ok(())
    }

    /// The account the provider's own CLI reports it is signed in with
    /// (`None` = signed out or not reported).
    pub fn set_account(
        &mut self,
        provider_id: ProviderId,
        account: Option<AccountSummary>,
    ) -> Result<(), RegistryError> {
        let entry = self
            .providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))?;
        entry.registration.account = account;
        Ok(())
    }

    /// The version of the operator's installed copy when it is newer than
    /// the build DevPULSE runs (`None` = no update to offer).
    pub fn set_update(
        &mut self,
        provider_id: ProviderId,
        update: Option<String>,
    ) -> Result<(), RegistryError> {
        let entry = self
            .providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))?;
        entry.registration.update = update;
        Ok(())
    }

    pub fn set_draft(
        &mut self,
        provider_id: ProviderId,
        draft: String,
    ) -> Result<(), RegistryError> {
        let entry = self
            .providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))?;
        entry.drafts.insert(entry.active_session, draft);
        Ok(())
    }

    pub fn clear_draft(&mut self, provider_id: ProviderId) -> Result<(), RegistryError> {
        self.set_draft(provider_id, String::new())
    }

    fn entry_mut(&mut self, provider_id: ProviderId) -> Result<&mut ProviderEntry, RegistryError> {
        self.providers
            .iter_mut()
            .find(|entry| entry.registration.manifest.descriptor.id == provider_id)
            .ok_or(RegistryError::UnknownProvider(provider_id))
    }

    fn view(entry: &ProviderEntry) -> ProviderView {
        ProviderView {
            registration: entry.registration.clone(),
            sessions: entry.sessions.clone(),
            events: entry.events.clone(),
            active_session: entry.active_session,
            draft: entry
                .drafts
                .get(&entry.active_session)
                .cloned()
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpl_ai_core::provider::{
        ProviderAccent, ProviderDescriptor, ProviderManifest, ProviderProfileId,
    };
    use dpl_ai_core::session::ProviderSessionId;

    const ID: ProviderId = ProviderId("test");
    const OTHER: ProviderId = ProviderId("other");
    const CAPABILITIES: &[Capability] = &[Capability::ReadSessions];
    const MANIFEST: ProviderManifest = ProviderManifest {
        descriptor: ProviderDescriptor {
            id: ID,
            label: "Test",
            short_label: "T",
            glyph: "T",
            accent: ProviderAccent::Cyan,
            summary: "test provider",
            since: "2000-01-01",
        },
        profile: ProviderProfileId("default"),
        target_capabilities: CAPABILITIES,
        delivery_slice: "CH1",
        evidence: "fixture",
    };

    #[test]
    fn registration_order_is_selection_order() {
        let runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)])
                .expect("valid registry");
        assert_eq!(runtime.selected_provider_id(), Some(ID));
    }

    #[test]
    fn duplicate_provider_ids_fail_immediately() {
        let error = ChatRuntime::try_from_registrations([
            ProviderRegistration::planned(MANIFEST),
            ProviderRegistration::planned(MANIFEST),
        ])
        .expect_err("duplicate must fail");
        assert_eq!(error, RegistryError::DuplicateProvider(ID));
    }

    #[test]
    fn provider_local_drafts_survive_tab_switches() {
        let other = ProviderManifest {
            descriptor: ProviderDescriptor {
                id: OTHER,
                label: "Other",
                short_label: "O",
                glyph: "O",
                accent: ProviderAccent::Amber,
                summary: "other provider",
                since: "2000-01-01",
            },
            ..MANIFEST
        };
        let mut runtime = ChatRuntime::try_from_registrations([
            ProviderRegistration::planned(MANIFEST),
            ProviderRegistration::planned(other),
        ])
        .expect("valid registry");

        runtime.set_draft(ID, "test draft".into()).expect("known");
        runtime.select_provider(OTHER).expect("known");
        runtime
            .set_draft(OTHER, "other draft".into())
            .expect("known");
        runtime.select_provider(ID).expect("known");

        assert_eq!(
            runtime.selected_provider().expect("selected").draft,
            "test draft"
        );
    }

    #[test]
    fn unknown_provider_selection_is_explicit() {
        let mut runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)])
                .expect("valid registry");
        assert_eq!(
            runtime.select_provider(OTHER),
            Err(RegistryError::UnknownProvider(OTHER))
        );
    }

    #[test]
    fn declared_capabilities_do_not_become_qualified_implicitly() {
        let mut runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)])
                .expect("valid registry");
        assert!(!runtime
            .selected_provider()
            .expect("provider")
            .registration
            .has_capability(Capability::ReadSessions));
        runtime
            .qualify_capabilities(ID, [Capability::ReadSessions])
            .expect("declared capability");
        assert!(runtime
            .selected_provider()
            .expect("provider")
            .registration
            .has_capability(Capability::ReadSessions));
        assert_eq!(
            runtime.qualify_capabilities(ID, [Capability::StreamTurns]),
            Err(RegistryError::CapabilityNotDeclared {
                provider: ID,
                capability: Capability::StreamTurns,
            })
        );
        runtime
            .revoke_capabilities(ID, [Capability::ReadSessions])
            .unwrap();
        assert!(!runtime
            .selected_provider()
            .unwrap()
            .registration
            .has_capability(Capability::ReadSessions));
    }

    #[test]
    fn activation_updates_do_not_replace_provider_local_state() {
        let mut runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)])
                .expect("valid registry");
        runtime.set_draft(ID, "kept draft".into()).expect("draft");
        runtime
            .set_activation(ID, ActivationState::Ready)
            .expect("activation");

        let provider = runtime.selected_provider().expect("selected provider");
        assert!(matches!(
            provider.registration.activation,
            ActivationState::Ready
        ));
        assert_eq!(provider.draft, "kept draft");
        assert!(!provider.registration.can_send());
    }

    #[test]
    fn selecting_an_unknown_session_fails_instead_of_silently_ignoring_it() {
        let mut runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)])
                .expect("valid registry");
        assert_eq!(
            runtime.select_session(ID, ChatSessionId(99)),
            Err(RegistryError::UnknownSession {
                provider: ID,
                session: ChatSessionId(99),
            })
        );
    }

    #[test]
    fn selecting_a_shared_rail_session_also_selects_its_provider() {
        let other = ProviderManifest {
            descriptor: ProviderDescriptor {
                id: OTHER,
                label: "Other",
                short_label: "O",
                glyph: "O",
                accent: ProviderAccent::Amber,
                summary: "other provider",
                since: "2000-01-01",
            },
            ..MANIFEST
        };
        let mut runtime = ChatRuntime::try_from_registrations([
            ProviderRegistration::planned(MANIFEST),
            ProviderRegistration::planned(other),
        ])
        .expect("valid registry");
        runtime
            .replace_sessions(OTHER, vec![session(OTHER, 7, "Other session")])
            .expect("other provider sessions");

        runtime
            .select_session(OTHER, ChatSessionId(7))
            .expect("shared-rail session");

        assert_eq!(runtime.selected_provider_id(), Some(OTHER));
        assert_eq!(
            runtime
                .selected_provider()
                .expect("selected")
                .active_session,
            Some(ChatSessionId(7))
        );
        assert_eq!(
            runtime.selected_provider().expect("selected").sessions[0].group,
            SessionGroup::Active
        );
    }

    #[test]
    fn streamed_assistant_chunks_coalesce_into_one_message() {
        let mut runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)])
                .expect("valid registry");
        runtime
            .replace_sessions(ID, vec![session(ID, 1, "Live")])
            .expect("live session");

        runtime
            .append_assistant_chunk(
                ID,
                ChatSessionId(1),
                TurnId("turn-1".into()),
                ChatEventId(1),
                "hello",
            )
            .expect("first chunk");
        runtime
            .append_assistant_chunk(
                ID,
                ChatSessionId(1),
                TurnId("turn-1".into()),
                ChatEventId(2),
                " world",
            )
            .expect("second chunk");

        let events = runtime.selected_provider().expect("provider").events;
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0].content,
            ChatEventContent::AssistantMessage("hello world".into())
        );
    }

    #[test]
    fn streamed_reasoning_chunks_coalesce_into_one_bounded_activity_event() {
        let mut runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)])
                .expect("valid registry");
        runtime
            .replace_sessions(ID, vec![session(ID, 1, "Live")])
            .expect("live session");

        runtime
            .append_status_chunk(
                ID,
                ChatSessionId(1),
                TurnId("turn-1".into()),
                ChatEventId(1),
                "The ",
            )
            .expect("first chunk");
        runtime
            .append_status_chunk(
                ID,
                ChatSessionId(1),
                TurnId("turn-1".into()),
                ChatEventId(2),
                "user is asking",
            )
            .expect("second chunk");

        let events = runtime.selected_provider().expect("provider").events;
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0].content,
            ChatEventContent::StatusUpdated("The user is asking".into())
        );
    }

    #[test]
    fn native_history_commit_preserves_other_sessions_and_every_draft() {
        let mut runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)]).unwrap();
        runtime.upsert_session(ID, session(ID, 1, "saved")).unwrap();
        runtime
            .upsert_session(ID, session(ID, 2, "running"))
            .unwrap();
        runtime.set_draft(ID, "first draft".into()).unwrap();
        runtime.select_session(ID, ChatSessionId(2)).unwrap();
        runtime.set_draft(ID, "second draft".into()).unwrap();
        runtime
            .set_session_state(ID, ChatSessionId(2), SessionState::Running)
            .unwrap();
        let event = ChatEvent {
            id: ChatEventId(1),
            provider_id: ID,
            session_id: ChatSessionId(1),
            turn_id: None,
            content: ChatEventContent::StatusUpdated("persisted history".into()),
        };
        runtime
            .replace_session_history(ID, session(ID, 1, "native"), vec![event.clone()])
            .unwrap();
        let view = runtime.provider_view(ID).unwrap();
        assert_eq!(view.draft, "first draft");
        assert_eq!(view.events, vec![event.clone()]);
        assert_eq!(view.sessions[1].state, SessionState::Running);
        runtime.select_session(ID, ChatSessionId(2)).unwrap();
        assert_eq!(runtime.provider_view(ID).unwrap().draft, "second draft");
        let before = runtime.archive().unwrap();
        let mut invalid = event;
        invalid.session_id = ChatSessionId(2);
        assert!(runtime
            .replace_session_history(ID, session(ID, 1, "wrong"), vec![invalid])
            .is_err());
        assert_eq!(runtime.archive().unwrap(), before);
        let mut oversized = session(ID, 1, "large");
        oversized.title = "x".repeat(1024 * 1024 + 1);
        assert!(runtime
            .replace_session_history(ID, oversized, Vec::new())
            .is_err());
        assert_eq!(runtime.archive().unwrap(), before);
    }

    #[test]
    fn a_chat_is_renamed_and_its_name_is_archived() {
        let mut runtime =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)]).unwrap();
        runtime.upsert_session(ID, session(ID, 1, "first")).unwrap();
        runtime
            .rename_session(ID, ChatSessionId(1), "  Lesson three outline  ")
            .unwrap();
        assert_eq!(
            runtime.provider_view(ID).unwrap().sessions[0].title,
            "Lesson three outline"
        );
        let archived = runtime.archive().unwrap();
        let mut restored =
            ChatRuntime::try_from_registrations([ProviderRegistration::planned(MANIFEST)]).unwrap();
        restored.restore_archive(&archived).unwrap();
        assert_eq!(
            restored.provider_view(ID).unwrap().sessions[0].title,
            "Lesson three outline"
        );
        for refused in ["   ", &"x".repeat(MAX_TITLE_CHARS + 1)] {
            assert_eq!(
                runtime.rename_session(ID, ChatSessionId(1), refused),
                Err(RegistryError::InvalidTitle {
                    provider: ID,
                    session: ChatSessionId(1),
                })
            );
        }
        assert_eq!(
            runtime.rename_session(ID, ChatSessionId(9), "nobody"),
            Err(RegistryError::UnknownSession {
                provider: ID,
                session: ChatSessionId(9),
            })
        );
        assert_eq!(
            runtime.provider_view(ID).unwrap().sessions[0].title,
            "Lesson three outline"
        );
    }

    fn session(provider_id: ProviderId, id: u64, title: &str) -> SessionSummary {
        SessionSummary {
            id: ChatSessionId(id),
            provider_id,
            provider_session_id: Some(ProviderSessionId(format!("provider-{id}"))),
            title: title.into(),
            workspace: "C:\\workspace".into(),
            group: SessionGroup::Recent,
            state: SessionState::Idle,
        }
    }
}
