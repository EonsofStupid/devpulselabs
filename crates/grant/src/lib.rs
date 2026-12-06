//! The shared approval and scoped-grant primitive (plan `ai-drives-the-app`
//! §4.1): every privileged or AI-initiated action is blocked by default,
//! interrupts the operator through a card, and runs only once allowed:
//! once, or within a reversible, scoped grant. Pure data: egui-free, with no
//! IO; callers keep each grant as `<account>/.userdata/.ai/grants/<id>.json`.

use serde::{Deserialize, Serialize};
use std::fmt;

pub mod fold;

/// A grant's document version. A newer major is refused.
pub const GRANT_SCHEMA: &str = "dpl.grant/1";
/// A card's labels, questions and notes are bounded like chat's cards.
pub const MAX_LABEL_BYTES: usize = 8 * 1024;

/// How far an allowance reaches. `Once` is never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    /// This one action.
    Once,
    /// Every action of this kind in this chat session.
    Session,
    /// Every action of this kind in this project.
    Project,
    /// Every action of this kind, until revoked.
    Always,
}

impl Scope {
    /// Every scope, in the order a card offers them.
    pub const ALL: [Self; 4] = [Self::Once, Self::Session, Self::Project, Self::Always];

    /// The words a card shows.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Once => "Allow once",
            Self::Session => "Allow for this chat",
            Self::Project => "Allow for this project",
            Self::Always => "Always allow",
        }
    }
}

/// Who asks: the AI's host, its session, and the project it works in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asker {
    /// `claude`, `cursor`, `codex`, `grok`, …
    pub host: String,
    pub session: String,
    pub project: Option<String>,
}

/// What an AI wants to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The kind of action, kebab-case with dots: `app.click`,
    /// `library.write`, `tool.run`.
    pub action: String,
    /// What it touches, as the operator reads it.
    pub target: String,
    pub asker: Asker,
}

/// One allowance the operator gave, kept until revoked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub schema: String,
    pub id: String,
    pub action: String,
    pub host: String,
    pub scope: Scope,
    /// Set for a session grant: the session it covers.
    pub session: Option<String>,
    /// Set for a project grant: the project it covers.
    pub project: Option<String>,
    pub granted_at_ms: u64,
    #[serde(default)]
    pub revoked_at_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrantError {
    /// `Once` is a decision, never a stored grant.
    OnceIsNotKept,
    /// A project grant for an asker outside any project.
    NoProject,
    Newer(u32),
    WrongSchema(String),
    Parse(String),
}

impl fmt::Display for GrantError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OnceIsNotKept => write!(f, "allowing once keeps no grant"),
            Self::NoProject => write!(f, "a project grant needs a project"),
            Self::Newer(major) => write!(
                f,
                "this grant is version {major}; this build reads {GRANT_SCHEMA}"
            ),
            Self::WrongSchema(schema) => write!(f, "`{schema}` is not {GRANT_SCHEMA}"),
            Self::Parse(error) => write!(f, "the grant does not parse: {error}"),
        }
    }
}

impl std::error::Error for GrantError {}

/// Reads `<prefix>/<major>` and refuses a newer major or another prefix.
pub(crate) fn check_schema(schema: &str, wanted: &str) -> Result<(), (Option<u32>, String)> {
    let (prefix, major) = wanted.rsplit_once('/').unwrap_or((wanted, "1"));
    let current: u32 = major.parse().unwrap_or(1);
    match schema.rsplit_once('/') {
        Some((p, m)) if p == prefix => match m.parse::<u32>() {
            Ok(found) if found <= current => Ok(()),
            Ok(found) => Err((Some(found), schema.to_owned())),
            Err(_) => Err((None, schema.to_owned())),
        },
        _ => Err((None, schema.to_owned())),
    }
}

impl Grant {
    /// The grant a decision keeps, if it keeps one.
    pub fn keep(request: &Request, scope: Scope, id: &str, at_ms: u64) -> Result<Self, GrantError> {
        let (session, project) = match scope {
            Scope::Once => return Err(GrantError::OnceIsNotKept),
            Scope::Session => (Some(request.asker.session.clone()), None),
            Scope::Project => (
                None,
                Some(request.asker.project.clone().ok_or(GrantError::NoProject)?),
            ),
            Scope::Always => (None, None),
        };
        Ok(Self {
            schema: GRANT_SCHEMA.to_owned(),
            id: id.to_owned(),
            action: request.action.clone(),
            host: request.asker.host.clone(),
            scope,
            session,
            project,
            granted_at_ms: at_ms,
            revoked_at_ms: None,
        })
    }

    pub const fn active(&self) -> bool {
        self.revoked_at_ms.is_none()
    }

    /// Whether this grant allows the request without asking.
    pub fn covers(&self, request: &Request) -> bool {
        self.active()
            && self.action == request.action
            && self.host == request.asker.host
            && match self.scope {
                Scope::Once => false,
                Scope::Session => self.session.as_deref() == Some(&request.asker.session),
                Scope::Project => self.project.is_some() && self.project == request.asker.project,
                Scope::Always => true,
            }
    }

    /// Revokes the grant; a second revoke changes nothing.
    pub fn revoke(&mut self, at_ms: u64) {
        if self.revoked_at_ms.is_none() {
            self.revoked_at_ms = Some(at_ms);
        }
    }

    /// Reads a grant, refusing a newer version or another document.
    pub fn from_json(text: &str) -> Result<Self, GrantError> {
        let grant: Self =
            serde_json::from_str(text).map_err(|error| GrantError::Parse(error.to_string()))?;
        check_schema(&grant.schema, GRANT_SCHEMA).map_err(|(newer, schema)| match newer {
            Some(major) => GrantError::Newer(major),
            None => GrantError::WrongSchema(schema),
        })?;
        Ok(grant)
    }
}

/// What the gate says about a request: run it under a grant, or ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// An active grant covers it: run, and say which grant.
    Granted(String),
    /// Nothing covers it: block, and ask the operator.
    Ask,
}

/// The default is block: a request runs without asking only when an active
/// grant covers it.
pub fn gate(grants: &[Grant], request: &Request) -> Gate {
    grants
        .iter()
        .find(|grant| grant.covers(request))
        .map_or(Gate::Ask, |grant| Gate::Granted(grant.id.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(action: &str, session: &str, project: Option<&str>) -> Request {
        Request {
            action: action.to_owned(),
            target: "the Library's Save button".to_owned(),
            asker: Asker {
                host: "codex".to_owned(),
                session: session.to_owned(),
                project: project.map(str::to_owned),
            },
        }
    }

    #[test]
    fn the_default_is_block() {
        assert_eq!(gate(&[], &request("app.click", "s1", None)), Gate::Ask);
    }

    #[test]
    fn each_scope_covers_exactly_its_reach() {
        let asked = request("app.click", "s1", Some("p1"));
        let session = Grant::keep(&asked, Scope::Session, "g1", 1).expect("kept");
        let project = Grant::keep(&asked, Scope::Project, "g2", 1).expect("kept");
        let always = Grant::keep(&asked, Scope::Always, "g3", 1).expect("kept");

        assert!(session.covers(&asked));
        assert!(!session.covers(&request("app.click", "s2", Some("p1"))));
        assert!(project.covers(&request("app.click", "s2", Some("p1"))));
        assert!(!project.covers(&request("app.click", "s2", Some("p2"))));
        assert!(!project.covers(&request("app.click", "s2", None)));
        assert!(always.covers(&request("app.click", "s9", None)));
        assert!(
            !always.covers(&request("library.write", "s1", Some("p1"))),
            "a grant covers its own kind of action only"
        );
        let mut other_host = request("app.click", "s1", Some("p1"));
        other_host.asker.host = "grok".to_owned();
        assert!(!always.covers(&other_host), "nor another AI");
    }

    #[test]
    fn once_keeps_nothing_and_a_project_grant_needs_a_project() {
        let asked = request("app.click", "s1", None);
        assert_eq!(
            Grant::keep(&asked, Scope::Once, "g", 1),
            Err(GrantError::OnceIsNotKept)
        );
        assert_eq!(
            Grant::keep(&asked, Scope::Project, "g", 1),
            Err(GrantError::NoProject)
        );
    }

    #[test]
    fn a_revoked_grant_blocks_again() {
        let asked = request("app.click", "s1", None);
        let mut always = Grant::keep(&asked, Scope::Always, "g1", 1).expect("kept");
        let grants = vec![always.clone()];
        assert_eq!(gate(&grants, &asked), Gate::Granted("g1".to_owned()));
        always.revoke(5);
        always.revoke(9);
        assert_eq!(always.revoked_at_ms, Some(5), "the first revoke is kept");
        assert_eq!(gate(&[always], &asked), Gate::Ask);
    }

    #[test]
    fn a_grant_round_trips_and_refuses_newer_and_foreign_documents() {
        let asked = request("app.click", "s1", None);
        let grant = Grant::keep(&asked, Scope::Always, "g1", 1).expect("kept");
        let text = serde_json::to_string_pretty(&grant).expect("serializes");
        assert!(text.contains("\"schema\": \"dpl.grant/1\""), "{text}");
        assert!(text.contains("\"scope\": \"always\""), "{text}");
        assert_eq!(Grant::from_json(&text), Ok(grant));
        assert_eq!(
            Grant::from_json(&text.replace("dpl.grant/1", "dpl.grant/2")),
            Err(GrantError::Newer(2))
        );
        assert!(matches!(
            Grant::from_json(&text.replace("dpl.grant/1", "dpl.other/1")),
            Err(GrantError::WrongSchema(_))
        ));
    }

    #[test]
    fn the_scopes_are_offered_in_one_order_with_plain_words() {
        let labels: Vec<&str> = Scope::ALL.iter().map(|scope| scope.label()).collect();
        assert_eq!(
            labels,
            [
                "Allow once",
                "Allow for this chat",
                "Allow for this project",
                "Always allow"
            ]
        );
    }
}
