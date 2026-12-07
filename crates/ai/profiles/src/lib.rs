//! Non-secret, operator-authored Chat provider profiles.
//!
//! A profile selects one reviewed configuration kind. It cannot carry an
//! executable, arguments, environment, shell, workspace, or credential.
//! Where profiles are kept is the port [`ProfileStore`]; `dpl-backend`
//! implements it (plan `backend-postgres` BE2). Nothing here does IO.

use dpl_ai_core::provider::{ProviderAccent, ProviderId};
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};
const MAX_DISPLAY_NAME_CHARS: usize = 64;
const MAX_ENDPOINT_CHARS: usize = 2_048;
const MAX_MODEL_CHARS: usize = 128;

pub const CLYFFY_PROVIDER: ProviderId = ProviderId("clyffy");
pub const LOCAL_PROVIDER: ProviderId = ProviderId("local");
pub const CUSTOM_PROVIDER: ProviderId = ProviderId("custom");

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProviderProfileKey(String);

impl ProviderProfileKey {
    pub fn new(value: impl Into<String>) -> Result<Self, ProfileError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 96
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(ProfileError::InvalidKey);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProviderProfileKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderConfigurationKind {
    Local,
    Custom,
}

impl ProviderConfigurationKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Local => "Local provider",
            Self::Custom => "Custom provider",
        }
    }

    pub const fn provider_id(self) -> ProviderId {
        match self {
            Self::Local => LOCAL_PROVIDER,
            Self::Custom => CUSTOM_PROVIDER,
        }
    }

    /// The stored name: `local` or `custom`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Custom => "custom",
        }
    }

    /// The stored name back: `local` or `custom`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "local" => Some(Self::Local),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderProfileDraft {
    pub kind: ProviderConfigurationKind,
    pub display_name: String,
    pub endpoint: String,
    pub model: String,
}

impl ProviderProfileDraft {
    pub fn for_kind(kind: ProviderConfigurationKind) -> Self {
        Self {
            kind,
            display_name: kind.label().to_owned(),
            endpoint: match kind {
                ProviderConfigurationKind::Local => "http://127.0.0.1:11434".to_owned(),
                ProviderConfigurationKind::Custom => "https://".to_owned(),
            },
            model: String::new(),
        }
    }

    pub fn validate(&self) -> Result<(), ProfileError> {
        validate_text(
            &self.display_name,
            MAX_DISPLAY_NAME_CHARS,
            ProfileError::InvalidDisplayName,
        )?;
        validate_text(
            &self.endpoint,
            MAX_ENDPOINT_CHARS,
            ProfileError::InvalidEndpoint,
        )?;
        if !self.model.is_empty() {
            validate_text(&self.model, MAX_MODEL_CHARS, ProfileError::InvalidModel)?;
        }
        match self.kind {
            ProviderConfigurationKind::Local if !is_loopback_http_endpoint(&self.endpoint) => {
                Err(ProfileError::LocalEndpointMustBeLoopback)
            }
            ProviderConfigurationKind::Custom if !is_https_endpoint(&self.endpoint) => {
                Err(ProfileError::CustomEndpointMustUseHttps)
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderProfile {
    pub key: ProviderProfileKey,
    pub kind: ProviderConfigurationKind,
    pub display_name: String,
    pub endpoint: String,
    pub model: String,
}

impl ProviderProfile {
    pub fn from_draft(
        key: ProviderProfileKey,
        draft: ProviderProfileDraft,
    ) -> Result<Self, ProfileError> {
        draft.validate()?;
        Ok(Self {
            key,
            kind: draft.kind,
            display_name: draft.display_name.trim().to_owned(),
            endpoint: draft.endpoint.trim().trim_end_matches('/').to_owned(),
            model: draft.model.trim().to_owned(),
        })
    }

    /// A new profile from a draft, with a fresh key: `<kind>-<unix micros>`.
    pub fn create(draft: ProviderProfileDraft) -> Result<Self, ProfileError> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_micros());
        let key = ProviderProfileKey::new(format!("{}-{stamp}", draft.kind.as_str()))?;
        Self::from_draft(key, draft)
    }

    pub const fn activation_reason(&self) -> &'static str {
        "Profile saved. Its compatible transport adapter is not qualified yet."
    }
}

/// The port: where profiles are kept. Errors are in plain words.
pub trait ProfileStore {
    /// Every profile, oldest change first.
    fn profiles(&mut self) -> Result<Vec<ProviderProfile>, String>;
    /// Keeps one profile, replacing one with the same key.
    fn save(&mut self, profile: &ProviderProfile) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogSupplementAction {
    FutureAdapter,
    Configure(ProviderConfigurationKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogSupplement {
    pub provider_id: ProviderId,
    pub label: &'static str,
    pub short_label: &'static str,
    pub glyph: &'static str,
    pub accent: ProviderAccent,
    pub summary: &'static str,
    pub action: CatalogSupplementAction,
}

pub const SUPPLEMENTS: &[CatalogSupplement] = &[
    CatalogSupplement {
        provider_id: CLYFFY_PROVIDER,
        label: "Clyffy",
        short_label: "Clyffy",
        glyph: "C",
        accent: ProviderAccent::Lime,
        summary: "DevPULSE-native orchestrator adapter; declared but not qualified.",
        action: CatalogSupplementAction::FutureAdapter,
    },
    CatalogSupplement {
        provider_id: LOCAL_PROVIDER,
        label: "Add local provider",
        short_label: "Local",
        glyph: "+",
        accent: ProviderAccent::Cyan,
        summary: "Create a loopback-only provider profile from a typed configuration.",
        action: CatalogSupplementAction::Configure(ProviderConfigurationKind::Local),
    },
    CatalogSupplement {
        provider_id: CUSTOM_PROVIDER,
        label: "Add custom provider",
        short_label: "Custom",
        glyph: "+",
        accent: ProviderAccent::Amber,
        summary: "Create an HTTPS provider profile from a typed configuration.",
        action: CatalogSupplementAction::Configure(ProviderConfigurationKind::Custom),
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    InvalidKey,
    InvalidDisplayName,
    InvalidEndpoint,
    InvalidModel,
    LocalEndpointMustBeLoopback,
    CustomEndpointMustUseHttps,
    UnknownConfigurationKind(String),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey => f.write_str("profile identity is invalid"),
            Self::InvalidDisplayName => {
                write!(
                    f,
                    "display name must be 1-{MAX_DISPLAY_NAME_CHARS} safe characters"
                )
            }
            Self::InvalidEndpoint => {
                write!(f, "endpoint must be 1-{MAX_ENDPOINT_CHARS} safe characters")
            }
            Self::InvalidModel => {
                write!(f, "model must be at most {MAX_MODEL_CHARS} safe characters")
            }
            Self::LocalEndpointMustBeLoopback => {
                f.write_str("local providers require http(s)://localhost or a loopback IP")
            }
            Self::CustomEndpointMustUseHttps => {
                f.write_str("custom providers require an HTTPS endpoint")
            }
            Self::UnknownConfigurationKind(value) => {
                write!(f, "unknown provider configuration kind `{value}`")
            }
        }
    }
}

impl std::error::Error for ProfileError {}

fn validate_text(value: &str, limit: usize, error: ProfileError) -> Result<(), ProfileError> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > limit
        || trimmed.chars().any(char::is_control)
    {
        return Err(error);
    }
    Ok(())
}

fn is_loopback_http_endpoint(value: &str) -> bool {
    let value = value.trim();
    let Some(authority) = value
        .strip_prefix("http://")
        .or_else(|| value.strip_prefix("https://"))
        .and_then(|rest| rest.split('/').next())
    else {
        return false;
    };
    if authority.contains('@') {
        return false;
    }
    let host = authority
        .strip_prefix('[')
        .and_then(|rest| rest.split(']').next())
        .unwrap_or_else(|| authority.split(':').next().unwrap_or_default());
    matches!(host.to_ascii_lowercase().as_str(), "localhost" | "::1") || is_ipv4_loopback(host)
}

fn is_https_endpoint(value: &str) -> bool {
    let Some(authority) = value
        .trim()
        .strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
    else {
        return false;
    };
    if authority.is_empty()
        || authority.contains('@')
        || authority.chars().any(char::is_whitespace)
        || authority.contains(['?', '#'])
    {
        return false;
    }
    let host = authority.split(':').next().unwrap_or_default();
    let labels = host.split('.').collect::<Vec<_>>();
    labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

fn is_ipv4_loopback(host: &str) -> bool {
    let octets = host
        .split('.')
        .map(str::parse::<u8>)
        .collect::<Result<Vec<_>, _>>();
    octets.is_ok_and(|octets| octets.len() == 4 && octets[0] == 127)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_profiles_are_loopback_only() {
        let mut draft = ProviderProfileDraft::for_kind(ProviderConfigurationKind::Local);
        assert_eq!(draft.validate(), Ok(()));
        draft.endpoint = "http://192.168.1.10:11434".into();
        assert_eq!(
            draft.validate(),
            Err(ProfileError::LocalEndpointMustBeLoopback)
        );
        draft.endpoint = "http://127.0.0.1.evil.example".into();
        assert_eq!(
            draft.validate(),
            Err(ProfileError::LocalEndpointMustBeLoopback)
        );
        draft.endpoint = "http://operator@example.com".into();
        assert_eq!(
            draft.validate(),
            Err(ProfileError::LocalEndpointMustBeLoopback)
        );
    }

    #[test]
    fn custom_profiles_require_https_without_inline_credentials() {
        let mut draft = ProviderProfileDraft::for_kind(ProviderConfigurationKind::Custom);
        draft.endpoint = "https://ai.example.com/v1".into();
        assert_eq!(draft.validate(), Ok(()));
        draft.endpoint = "http://ai.example.com/v1".into();
        assert_eq!(
            draft.validate(),
            Err(ProfileError::CustomEndpointMustUseHttps)
        );
        draft.endpoint = "https://ai example.com/v1".into();
        assert_eq!(
            draft.validate(),
            Err(ProfileError::CustomEndpointMustUseHttps)
        );
        draft.endpoint = "https://operator:secret@ai.example.com/v1".into();
        assert_eq!(
            draft.validate(),
            Err(ProfileError::CustomEndpointMustUseHttps)
        );
    }

    #[test]
    fn a_new_profile_gets_its_kind_in_its_key_and_is_tidied() {
        let mut draft = ProviderProfileDraft::for_kind(ProviderConfigurationKind::Local);
        draft.display_name = "  Studio model ".into();
        draft.endpoint = "http://127.0.0.1:11434/".into();
        draft.model = "devpulse-8b".into();
        let profile = ProviderProfile::create(draft).expect("created");
        assert!(profile.key.as_str().starts_with("local-"));
        assert_eq!(profile.display_name, "Studio model");
        assert_eq!(profile.endpoint, "http://127.0.0.1:11434");
        let mut bad = ProviderProfileDraft::for_kind(ProviderConfigurationKind::Custom);
        bad.endpoint = "http://plain.example.com".into();
        assert!(ProviderProfile::create(bad).is_err());
    }
}
