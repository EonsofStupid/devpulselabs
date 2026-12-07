//! Non-secret chat provider activation evidence, and the operator's
//! permission mode per provider (plan `backend-postgres` BE2).
//!
//! The ledger is held in memory, so the chat's frame never waits on a
//! store. Reads come from memory; each change is queued as a
//! [`LedgerWrite`], which the host hands to the backend. The stored rows
//! arrive later through [`ActivationLedger::load`], and a change made in
//! this session always wins over them. [`AccountStore`] is the port;
//! `dpl-backend` implements it.
//!
//! The ledger records whether a provider connection was last *verified* by
//! its official runtime. It never holds credentials, device codes,
//! authorization URLs, cookies, auth-file contents or provider output.

use dpl_ai_core::approval::PermissionMode;
use dpl_ai_core::provider::ProviderId;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

/// The longest failure class kept, in characters.
pub const MAX_FAILURE_CLASS_CHARS: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceState {
    Ready,
    SignedOut,
    Failed,
}

impl EvidenceState {
    /// The stored name: `ready`, `signed_out` or `failed`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::SignedOut => "signed_out",
            Self::Failed => "failed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ready" => Some(Self::Ready),
            "signed_out" => Some(Self::SignedOut),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// The last activation evidence for one provider: one record, replaced
/// each time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivationEvidence {
    pub provider_id: String,
    pub attempt_id: Option<u64>,
    pub state: EvidenceState,
    pub client_version: String,
    pub auth_method: String,
    pub validated_at_ms: Option<u64>,
    pub failure_class: Option<String>,
    pub updated_at_ms: u64,
}

/// One change for the store to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerWrite {
    Evidence(ActivationEvidence),
    PermissionMode {
        provider_id: String,
        mode: PermissionMode,
    },
}

/// The port: what the ledger needs from a store. Errors are in plain words.
pub trait AccountStore {
    /// Every provider's last evidence.
    fn evidence(&mut self) -> Result<Vec<ActivationEvidence>, String>;
    /// Every saved permission mode, by provider id.
    fn permission_modes(&mut self) -> Result<Vec<(String, PermissionMode)>, String>;
    /// Keeps one change, replacing what the provider had.
    fn write(&mut self, write: &LedgerWrite) -> Result<(), String>;
}

/// The ledger, in memory, with the changes the store has not taken yet.
#[derive(Debug, Default)]
pub struct ActivationLedger {
    evidence: BTreeMap<String, ActivationEvidence>,
    modes: BTreeMap<String, PermissionMode>,
    /// Providers whose evidence or mode changed this session.
    changed_evidence: BTreeSet<String>,
    changed_modes: BTreeSet<String>,
    writes: Vec<LedgerWrite>,
}

impl ActivationLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// What the store held, once it answers. A change made this session
    /// wins over the stored record.
    pub fn load(
        &mut self,
        evidence: Vec<ActivationEvidence>,
        modes: Vec<(String, PermissionMode)>,
    ) {
        for record in evidence {
            if !self.changed_evidence.contains(&record.provider_id) {
                self.evidence.insert(record.provider_id.clone(), record);
            }
        }
        for (provider, mode) in modes {
            if !self.changed_modes.contains(&provider) {
                self.modes.insert(provider, mode);
            }
        }
    }

    pub fn get(&self, provider: ProviderId) -> Option<ActivationEvidence> {
        self.evidence.get(provider.0).cloned()
    }

    pub fn permission_mode(&self, provider: ProviderId) -> Option<PermissionMode> {
        self.modes.get(provider.0).copied()
    }

    pub fn set_permission_mode(&mut self, provider: ProviderId, mode: PermissionMode) {
        let provider_id = provider.0.to_owned();
        self.modes.insert(provider_id.clone(), mode);
        self.changed_modes.insert(provider_id.clone());
        self.writes
            .push(LedgerWrite::PermissionMode { provider_id, mode });
    }

    pub fn record_ready(&mut self, provider: ProviderId, client_version: &str, auth_method: &str) {
        self.record_ready_for_attempt(provider, None, client_version, auth_method);
    }

    pub fn record_ready_for_attempt(
        &mut self,
        provider: ProviderId,
        attempt_id: Option<u64>,
        client_version: &str,
        auth_method: &str,
    ) {
        let now = unix_time_ms();
        self.record(ActivationEvidence {
            provider_id: provider.0.to_owned(),
            attempt_id,
            state: EvidenceState::Ready,
            client_version: client_version.to_owned(),
            auth_method: auth_method.to_owned(),
            validated_at_ms: Some(now),
            failure_class: None,
            updated_at_ms: now,
        });
    }

    pub fn record_signed_out(
        &mut self,
        provider: ProviderId,
        client_version: &str,
        auth_method: &str,
    ) {
        self.record_signed_out_for_attempt(provider, None, client_version, auth_method);
    }

    pub fn record_signed_out_for_attempt(
        &mut self,
        provider: ProviderId,
        attempt_id: Option<u64>,
        client_version: &str,
        auth_method: &str,
    ) {
        self.record(ActivationEvidence {
            provider_id: provider.0.to_owned(),
            attempt_id,
            state: EvidenceState::SignedOut,
            client_version: client_version.to_owned(),
            auth_method: auth_method.to_owned(),
            validated_at_ms: None,
            failure_class: None,
            updated_at_ms: unix_time_ms(),
        });
    }

    pub fn record_failed(
        &mut self,
        provider: ProviderId,
        client_version: &str,
        auth_method: &str,
        failure_class: &str,
    ) {
        self.record_failed_for_attempt(provider, None, client_version, auth_method, failure_class);
    }

    pub fn record_failed_for_attempt(
        &mut self,
        provider: ProviderId,
        attempt_id: Option<u64>,
        client_version: &str,
        auth_method: &str,
        failure_class: &str,
    ) {
        self.record(ActivationEvidence {
            provider_id: provider.0.to_owned(),
            attempt_id,
            state: EvidenceState::Failed,
            client_version: client_version.to_owned(),
            auth_method: auth_method.to_owned(),
            validated_at_ms: None,
            failure_class: Some(
                failure_class
                    .chars()
                    .take(MAX_FAILURE_CLASS_CHARS)
                    .collect(),
            ),
            updated_at_ms: unix_time_ms(),
        });
    }

    /// The changes the store has not taken yet, oldest first.
    pub fn take_writes(&mut self) -> Vec<LedgerWrite> {
        std::mem::take(&mut self.writes)
    }

    fn record(&mut self, evidence: ActivationEvidence) {
        self.changed_evidence.insert(evidence.provider_id.clone());
        self.evidence
            .insert(evidence.provider_id.clone(), evidence.clone());
        self.writes.push(LedgerWrite::Evidence(evidence));
    }
}

fn unix_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROK: ProviderId = ProviderId("grok");
    const CODEX: ProviderId = ProviderId("codex");

    #[test]
    fn the_permission_mode_replaces_in_place_and_is_queued_for_the_store() {
        let mut ledger = ActivationLedger::new();
        assert_eq!(ledger.permission_mode(GROK), None);
        ledger.set_permission_mode(GROK, PermissionMode::Workspace);
        ledger.set_permission_mode(GROK, PermissionMode::ReadOnly);
        assert_eq!(ledger.permission_mode(GROK), Some(PermissionMode::ReadOnly));
        let writes = ledger.take_writes();
        assert_eq!(writes.len(), 2, "every change, in order");
        assert!(ledger.take_writes().is_empty(), "taken once");
    }

    #[test]
    fn evidence_replaces_state_with_its_attempt_and_time() {
        let mut ledger = ActivationLedger::new();
        assert_eq!(ledger.get(GROK), None);
        ledger.record_signed_out(GROK, "0.2.112", "cached_token");
        assert_eq!(
            ledger.get(GROK).expect("record").state,
            EvidenceState::SignedOut
        );
        ledger.record_ready_for_attempt(GROK, Some(38), "0.2.112", "cached_token");
        let evidence = ledger.get(GROK).expect("record");
        assert_eq!(evidence.state, EvidenceState::Ready);
        assert_eq!(evidence.attempt_id, Some(38));
        assert!(evidence.validated_at_ms.is_some());
        assert_eq!(evidence.failure_class, None);
        let Some(LedgerWrite::Evidence(last)) = ledger.take_writes().pop() else {
            panic!("the change is queued");
        };
        assert_eq!(last, evidence);
    }

    #[test]
    fn a_failure_class_is_bounded() {
        let mut ledger = ActivationLedger::new();
        ledger.record_failed(GROK, "0.2.112", "device_code", &"x".repeat(200));
        let evidence = ledger.get(GROK).expect("record");
        assert_eq!(evidence.state, EvidenceState::Failed);
        assert_eq!(evidence.auth_method, "device_code");
        assert_eq!(
            evidence.failure_class.expect("failure").len(),
            MAX_FAILURE_CLASS_CHARS
        );
    }

    #[test]
    fn a_late_load_fills_in_but_never_overwrites_this_sessions_changes() {
        let mut ledger = ActivationLedger::new();
        ledger.set_permission_mode(CODEX, PermissionMode::ReadOnly);
        ledger.record_ready(CODEX, "1.0", "chatgpt");
        let stored = |provider: &str, state| ActivationEvidence {
            provider_id: provider.into(),
            attempt_id: None,
            state,
            client_version: "0.9".into(),
            auth_method: "chatgpt".into(),
            validated_at_ms: None,
            failure_class: None,
            updated_at_ms: 1,
        };
        ledger.load(
            vec![
                stored("codex", EvidenceState::SignedOut),
                stored("grok", EvidenceState::Ready),
            ],
            vec![
                ("codex".into(), PermissionMode::Workspace),
                ("grok".into(), PermissionMode::Workspace),
            ],
        );
        assert_eq!(
            ledger.permission_mode(CODEX),
            Some(PermissionMode::ReadOnly)
        );
        assert_eq!(
            ledger.get(CODEX).expect("record").state,
            EvidenceState::Ready
        );
        assert_eq!(
            ledger.permission_mode(GROK),
            Some(PermissionMode::Workspace)
        );
        assert_eq!(ledger.get(GROK).expect("record").client_version, "0.9");
    }

    #[test]
    fn state_names_round_trip() {
        for state in [
            EvidenceState::Ready,
            EvidenceState::SignedOut,
            EvidenceState::Failed,
        ] {
            assert_eq!(EvidenceState::parse(state.as_str()), Some(state));
        }
        assert_eq!(EvidenceState::parse("unknown"), None);
    }
}
