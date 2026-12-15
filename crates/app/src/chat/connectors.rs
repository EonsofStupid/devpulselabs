//! Each AI's connectors (retired merge 10b, from `735a9fc4`): asking an AI
//! that reports them which MCP servers it has, folding what it says into one
//! [`McpDirectory`] per AI, and handing that to the chat window.
//!
//! The AI owns its connectors, their settings and their sign-in. DevPULSE
//! only lists them, asks the AI to re-read its settings or to start a
//! sign-in, and opens the sign-in page the AI handed over when the operator
//! presses Open. Nothing here reads, keeps or sends a credential.

use super::{send_seam_command, Shared};
use dpl_ai_core::adapter::{RuntimeCommand, RuntimeEvent};
use dpl_ai_core::connector::McpDirectory;
use dpl_ai_core::provider::ProviderId;

/// Ask `provider` for its connectors from the first page. Nothing is asked
/// of an AI with no live runtime, and a list already on its way is not
/// asked twice.
pub(super) fn request_list(state: &mut Shared, provider: ProviderId) {
    let held = directory(state, provider);
    if held.is_listing() {
        return;
    }
    held.listing_asked();
    if send_seam_command(
        state,
        provider,
        RuntimeCommand::ListMcpServers { cursor: None },
    ) {
        publish(state, provider);
    } else {
        fail(
            state,
            provider,
            "The AI is not connected, so it could not be asked.",
        );
    }
}

/// Have `provider` re-read its connector settings, then list them again.
pub(super) fn reload(state: &mut Shared, provider: ProviderId) {
    if send_seam_command(state, provider, RuntimeCommand::ReloadMcpServers) {
        request_list(state, provider);
    } else {
        fail(
            state,
            provider,
            "The AI is not connected, so it could not re-read its settings.",
        );
    }
}

/// Ask `provider` to start signing `server` in. Its page comes back as
/// [`RuntimeEvent::McpSignInUrl`].
pub(super) fn sign_in(state: &mut Shared, provider: ProviderId, server: String) {
    let held = directory(state, provider);
    if held.sign_in().is_some() {
        return;
    }
    held.sign_in_asked(&server);
    let sent = send_seam_command(
        state,
        provider,
        RuntimeCommand::McpSignIn {
            name: server.clone(),
        },
    );
    if !sent {
        directory(state, provider).sign_in_finished(
            &server,
            false,
            Some("the AI is not connected".to_owned()),
        );
    }
    publish(state, provider);
}

/// The sign-in page to open, if `url` is exactly the page `provider` handed
/// over and it is a web address. Anything else is refused: the window asks,
/// but only the AI's own answer decides where the browser goes.
pub(super) fn sign_in_page(state: &Shared, provider: ProviderId, url: &str) -> Option<String> {
    let held = state
        .provider_mcp
        .get(&provider)?
        .sign_in()?
        .url
        .as_deref()?;
    (held == url && is_web_page(url)).then(|| url.to_owned())
}

fn is_web_page(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://")
        || lower.starts_with("http://localhost")
        || lower.starts_with("http://127.0.0.1")
}

/// Fold one connector event in. The caller routes only the connector
/// events here; anything else changes nothing.
pub(super) fn observe(state: &mut Shared, provider: ProviderId, event: RuntimeEvent) {
    match event {
        RuntimeEvent::McpServersListed {
            servers,
            next_cursor,
            replace,
        } => {
            tracing::info!(
                %provider,
                servers = servers.len(),
                more = next_cursor.is_some(),
                "connectors listed"
            );
            let more = next_cursor.is_some();
            directory(state, provider).page(servers, replace, more);
            if let Some(cursor) = next_cursor {
                let asked = send_seam_command(
                    state,
                    provider,
                    RuntimeCommand::ListMcpServers {
                        cursor: Some(cursor),
                    },
                );
                if !asked {
                    fail(
                        state,
                        provider,
                        "The AI stopped before its whole list arrived.",
                    );
                    return;
                }
            }
        }
        RuntimeEvent::McpServerConnection {
            name,
            connection,
            failure,
        } => directory(state, provider).connection(&name, connection, failure),
        RuntimeEvent::McpSignInUrl { name, url } => {
            directory(state, provider).sign_in_url(&name, url);
        }
        RuntimeEvent::McpSignInFinished {
            name,
            success,
            error,
        } => {
            tracing::info!(%provider, server = %name, success, "connector sign-in finished");
            directory(state, provider).sign_in_finished(&name, success, error);
            if success {
                // Success says nothing of the server's new state: ask.
                request_list(state, provider);
                return;
            }
        }
        RuntimeEvent::McpListFailed { reason } => {
            tracing::warn!(%provider, %reason, "connector list refused");
            directory(state, provider).failed(reason);
        }
        _ => return,
    }
    publish(state, provider);
}

fn directory(state: &mut Shared, provider: ProviderId) -> &mut McpDirectory {
    state.provider_mcp.entry(provider).or_default()
}

/// The AI's runtime ended: what it said about its connectors no longer
/// holds.
pub(super) fn stopped(state: &mut Shared, provider: ProviderId) {
    if state.provider_mcp.remove(&provider).is_some() {
        publish(state, provider);
    }
}

/// The connectors `provider` last reported, for the send's mode standing.
pub(super) fn servers(
    state: &Shared,
    provider: ProviderId,
) -> &[dpl_ai_core::connector::McpServer] {
    state
        .provider_mcp
        .get(&provider)
        .map(McpDirectory::servers)
        .unwrap_or_default()
}

fn fail(state: &mut Shared, provider: ProviderId, note: &str) {
    directory(state, provider).failed(note);
    publish(state, provider);
}

fn publish(state: &mut Shared, provider: ProviderId) {
    let directory = state
        .provider_mcp
        .get(&provider)
        .cloned()
        .unwrap_or_default();
    state.window.set_provider_connectors(provider, directory);
}

/// The proof scene's connectors: one in each state a live Codex reports
/// (2026-12-15: a big apps server, signed-out and failed servers, servers
/// needing no sign-in), under generic names so no operator's own setup is
/// ever pictured.
#[cfg(feature = "eguipilotai-devtools")]
pub(super) fn proof_directory() -> McpDirectory {
    use dpl_ai_core::connector::{McpAuth, McpConnection, McpServer};
    let named = |name: &str, auth: McpAuth, tools: &[&str]| McpServer {
        name: name.to_owned(),
        auth,
        tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
        ..McpServer::default()
    };
    let mut apps = named("apps", McpAuth::BearerToken, &[]);
    apps.tools = (1..=974).map(|n| format!("apps.tool_{n:03}")).collect();
    let mut search = named(
        "brave",
        McpAuth::OAuth,
        &["brave_web_search", "brave_local_search"],
    );
    search.version = Some("1.2.0".to_owned());
    search.description = Some("Web and local search".to_owned());
    let mut tracker = named("tracker", McpAuth::NotLoggedIn, &[]);
    tracker.tools_error = Some("MCP startup failed: Auth required".to_owned());
    let mut broken = named("notes", McpAuth::Unsupported, &[]);
    broken.connection = McpConnection::Failed;
    broken.failure = Some(format!(
        "MCP startup failed: handshaking with MCP server failed: {}",
        "Send message error Transport [StreamableHttpClientWorker] ".repeat(8)
    ));
    let files = named(
        "files",
        McpAuth::Unsupported,
        &[
            "read_file",
            "write_file",
            "list_directory",
            "search_files",
            "move_file",
        ],
    );
    let mut directory = McpDirectory::default();
    directory.page(vec![apps, search, tracker, broken, files], true, false);
    directory
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::project::tests::{host, scratch};
    use dpl_ai_core::adapter::{ProviderRuntime, RuntimeCapabilities, RuntimeSendError};
    use dpl_ai_core::connector::{McpAuth, McpServer};
    use std::sync::{Arc, Mutex};

    const CODEX: ProviderId = dpl_ai_codex::PROVIDER;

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

    fn live(tag: &str) -> (Shared, Arc<Mutex<Vec<RuntimeCommand>>>) {
        let mut state = host(&scratch(tag).join("machine"));
        let sent = Arc::new(Mutex::new(Vec::new()));
        state
            .runtimes
            .insert(CODEX, Box::new(Recording(Arc::clone(&sent))));
        (state, sent)
    }

    fn server(name: &str, auth: McpAuth) -> McpServer {
        McpServer {
            name: name.into(),
            auth,
            tools: vec![format!("{name}_search")],
            ..McpServer::default()
        }
    }

    fn shown(state: &Shared) -> McpDirectory {
        state
            .window
            .provider_connectors(CODEX)
            .cloned()
            .unwrap_or_default()
    }

    #[test]
    fn every_page_is_followed_and_the_window_sees_the_whole_list() {
        let (mut state, sent) = live("connector-pages");
        request_list(&mut state, CODEX);
        request_list(&mut state, CODEX);
        assert_eq!(
            *sent.lock().unwrap(),
            [RuntimeCommand::ListMcpServers { cursor: None }],
            "a list on its way is not asked twice"
        );
        assert!(shown(&state).is_listing());

        observe(
            &mut state,
            CODEX,
            RuntimeEvent::McpServersListed {
                servers: vec![server("brave", McpAuth::OAuth)],
                next_cursor: Some("p2".into()),
                replace: true,
            },
        );
        assert_eq!(
            sent.lock().unwrap().last(),
            Some(&RuntimeCommand::ListMcpServers {
                cursor: Some("p2".into())
            })
        );
        observe(
            &mut state,
            CODEX,
            RuntimeEvent::McpServersListed {
                servers: vec![server("github", McpAuth::NotLoggedIn)],
                next_cursor: None,
                replace: false,
            },
        );
        let directory = shown(&state);
        assert!(directory.is_listed() && !directory.is_listing());
        let names: Vec<_> = directory
            .servers()
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["brave", "github"]);
        assert_eq!(servers(&state, CODEX).len(), 2);
    }

    #[test]
    fn a_sign_in_opens_only_the_page_the_ai_handed_over_then_lists_again() {
        let (mut state, sent) = live("connector-sign-in");
        sign_in(&mut state, CODEX, "github".into());
        sign_in(&mut state, CODEX, "drive".into());
        assert_eq!(
            *sent.lock().unwrap(),
            [RuntimeCommand::McpSignIn {
                name: "github".into()
            }],
            "one sign-in at a time"
        );
        let page = "https://github.example/login/oauth/authorize?state=x";
        assert_eq!(
            sign_in_page(&state, CODEX, page),
            None,
            "not handed over yet"
        );
        observe(
            &mut state,
            CODEX,
            RuntimeEvent::McpSignInUrl {
                name: "github".into(),
                url: page.into(),
            },
        );
        assert_eq!(sign_in_page(&state, CODEX, page).as_deref(), Some(page));
        assert_eq!(
            sign_in_page(&state, CODEX, "https://elsewhere.example/"),
            None,
            "the window cannot choose where the browser goes"
        );

        sent.lock().unwrap().clear();
        observe(
            &mut state,
            CODEX,
            RuntimeEvent::McpSignInFinished {
                name: "github".into(),
                success: true,
                error: None,
            },
        );
        assert_eq!(shown(&state).sign_in(), None);
        assert_eq!(
            *sent.lock().unwrap(),
            [RuntimeCommand::ListMcpServers { cursor: None }],
            "a finished sign-in is followed by a fresh list"
        );
    }

    #[test]
    fn a_refused_list_is_a_note_and_a_stopped_ai_forgets_its_connectors() {
        let (mut state, _) = live("connector-refused");
        request_list(&mut state, CODEX);
        observe(
            &mut state,
            CODEX,
            RuntimeEvent::McpListFailed {
                reason: "Codex could not list its connectors (busy)".into(),
            },
        );
        let directory = shown(&state);
        assert!(!directory.is_listing());
        assert_eq!(
            directory.note(),
            Some("Codex could not list its connectors (busy)")
        );
        stopped(&mut state, CODEX);
        assert_eq!(shown(&state), McpDirectory::default());
        assert!(servers(&state, CODEX).is_empty());
    }

    #[test]
    fn an_ai_with_no_runtime_is_not_asked() {
        let mut state = host(&scratch("connector-offline").join("machine"));
        request_list(&mut state, CODEX);
        let directory = shown(&state);
        assert!(!directory.is_listing());
        assert!(directory
            .note()
            .is_some_and(|note| note.contains("not connected")));
    }

    #[test]
    fn only_a_web_page_is_opened() {
        assert!(is_web_page("https://auth.example.com/authorize?x=1"));
        assert!(is_web_page("http://localhost:1455/callback"));
        assert!(!is_web_page("http://auth.example.com/plain"));
        assert!(!is_web_page("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_web_page("javascript:alert(1)"));
    }
}
