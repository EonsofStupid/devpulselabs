//! Connectors: the MCP servers a provider holds, how each authenticates,
//! whether it is running, and which tools it brings (retired merge 10b, from
//! `735a9fc4` on `retired/providers-carousel`).
//!
//! Pure data, like the rest of this crate. A provider adapter reads its own
//! wire into these types (Codex: `mcpServerStatus/list` and the
//! `mcpServer/*` notifications), and a surface paints them. Whether a server
//! can serve is the PROVIDER's answer, carried here; nothing downstream
//! guesses it.

/// How a server is authenticated, as the provider reports it
/// (`McpAuthStatus`: unknown | unsupported | notLoggedIn | bearerToken |
/// oAuth). Anything unrecognised reads as [`Self::Unknown`]: "we do not know"
/// is a real answer the operator can act on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum McpAuth {
    #[default]
    Unknown,
    /// The server needs no sign-in.
    Unsupported,
    NotLoggedIn,
    BearerToken,
    OAuth,
}

impl McpAuth {
    pub fn from_wire(value: &str) -> Self {
        match value {
            "unsupported" => Self::Unsupported,
            "notLoggedIn" => Self::NotLoggedIn,
            "bearerToken" => Self::BearerToken,
            "oAuth" => Self::OAuth,
            _ => Self::Unknown,
        }
    }

    /// Signed in, or needing no sign-in. Auth only: whether the server is
    /// running is [`McpConnection`]'s question, and [`McpServer::is_usable`]
    /// asks both.
    pub const fn is_authenticated(self) -> bool {
        matches!(self, Self::BearerToken | Self::OAuth | Self::Unsupported)
    }
}

/// Whether the server is running, from the list's `runtimeStatus`
/// (`McpServerConnectionStatus`) and from `mcpServer/startupStatus/updated`
/// (`starting | ready | failed | cancelled`, where `ready` is
/// [`Self::Connected`]). One state, fed by both, so a server that dies after
/// the list was taken is never still shown as running.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum McpConnection {
    /// Nothing has said. Not a failure: a server that listed its tools is
    /// evidence it runs, and treating silence as broken would hide every
    /// working connector.
    #[default]
    Unreported,
    NotStarted,
    Starting,
    Connected,
    AuthenticationRequired,
    Failed,
    Cancelled,
    Disabled,
}

impl McpConnection {
    /// The list's `runtimeStatus`, or the startup notification's `status`.
    pub fn from_wire(value: &str) -> Self {
        match value {
            "notStarted" => Self::NotStarted,
            "starting" => Self::Starting,
            "connected" | "ready" => Self::Connected,
            "authenticationRequired" => Self::AuthenticationRequired,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "disabled" => Self::Disabled,
            _ => Self::Unreported,
        }
    }

    /// Definitively unable to serve right now.
    pub const fn is_down(self) -> bool {
        matches!(
            self,
            Self::Failed | Self::Cancelled | Self::Disabled | Self::AuthenticationRequired
        )
    }
}

/// One MCP server a provider holds, and what it brings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct McpServer {
    pub name: String,
    pub auth: McpAuth,
    pub connection: McpConnection,
    /// Tool names, sorted so a surface paints them stably. The load-bearing
    /// field: a mode like web search is whether a usable server has a tool
    /// that does it, not a flag on a turn.
    pub tools: Vec<String>,
    /// Tool discovery failed and no catalogue came back, in the provider's
    /// words.
    pub tools_error: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    /// Why it failed, when it did, in the provider's words (the startup
    /// notification's `error`, else its `failureReason`).
    pub failure: Option<String>,
}

impl McpServer {
    /// Signed in AND not down. Either alone is a half-truth: signed in but
    /// crashed cannot serve, and running but signed out cannot either.
    pub fn is_usable(&self) -> bool {
        self.auth.is_authenticated() && !self.connection.is_down()
    }

    /// Whether signing in is the action that would help.
    pub fn needs_sign_in(&self) -> bool {
        matches!(self.auth, McpAuth::NotLoggedIn)
            || self.connection == McpConnection::AuthenticationRequired
    }

    /// Why this server cannot serve, in words for the operator; `None` when
    /// it can. Each blocker names itself: "not signed in" and "did not start"
    /// have different fixes.
    pub fn blocked_reason(&self) -> Option<String> {
        if self.needs_sign_in() {
            return Some(format!("{} is not signed in", self.name));
        }
        match self.connection {
            McpConnection::Disabled => return Some(format!("{} is turned off", self.name)),
            McpConnection::Failed | McpConnection::Cancelled => {
                return Some(
                    self.failure
                        .clone()
                        .unwrap_or_else(|| format!("{} did not start", self.name)),
                )
            }
            _ => {}
        }
        if !self.auth.is_authenticated() {
            return Some(format!("{}: its sign-in state is unknown", self.name));
        }
        self.tools_error
            .as_ref()
            .map(|error| format!("{} could not list its tools: {error}", self.name))
    }

    /// Whether any of this server's tools carries `marker` in its name,
    /// ignoring case and separators. MCP tool naming is a convention, not a
    /// registry (`web_search`, `brave_web_search`, `SearchTheWeb`), so
    /// `web_search` matches all three; the census entry that asks names its
    /// markers, and names them narrowly: a bare `search` would count every
    /// file, mail and issue search as web search (a live Codex lists 51 such
    /// tools and no web search at all).
    pub fn has_tool_marked(&self, marker: &str) -> bool {
        let marker = squashed(marker);
        self.tools
            .iter()
            .any(|tool| squashed(tool).contains(&marker))
    }
}

/// A name lowercased with every separator dropped: `brave_web_search`,
/// `brave-web-search` and `BraveWebSearch` all read `bravewebsearch`.
fn squashed(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Whether some USABLE server brings a tool carrying one of `markers`. A
/// signed-out, crashed or turned-off server brings nothing, whatever it
/// listed.
pub fn usable_tool_marked(servers: &[McpServer], markers: &[&str]) -> bool {
    servers
        .iter()
        .filter(|server| server.is_usable())
        .any(|server| markers.iter().any(|marker| server.has_tool_marked(marker)))
}

/// A sign-in the provider is running for one server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpSignIn {
    pub server: String,
    /// The provider's sign-in page, once it has answered. Held for the
    /// operator to open; nothing opens it for them.
    pub url: Option<String>,
}

/// One AI's connectors as the chat knows them: every page listed so far,
/// with each later change folded in. The provider's events go in and
/// nothing here asks the provider anything, so the host and the window fold
/// the same events the same way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct McpDirectory {
    /// By name, so a surface paints them in a stable order.
    servers: Vec<McpServer>,
    listing: bool,
    listed: bool,
    sign_in: Option<McpSignIn>,
    note: Option<String>,
}

impl McpDirectory {
    pub fn servers(&self) -> &[McpServer] {
        &self.servers
    }

    /// A list is on its way: a first page, a later page, or a re-read.
    pub const fn is_listing(&self) -> bool {
        self.listing
    }

    /// Some list has finished, so an empty directory means "none", not
    /// "not asked yet".
    pub const fn is_listed(&self) -> bool {
        self.listed
    }

    pub const fn sign_in(&self) -> Option<&McpSignIn> {
        self.sign_in.as_ref()
    }

    /// The last thing worth telling the operator: a refused sign-in, a list
    /// that failed. Cleared by the next list that succeeds.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn listing_asked(&mut self) {
        self.listing = true;
    }

    /// One page arrived. A first page (`replace`) starts the list over;
    /// a later page adds to it. `more` says another page follows.
    pub fn page(&mut self, servers: Vec<McpServer>, replace: bool, more: bool) {
        if replace {
            self.servers.clear();
        }
        for server in servers {
            match self
                .servers
                .iter_mut()
                .find(|known| known.name == server.name)
            {
                Some(known) => *known = server,
                None => self.servers.push(server),
            }
        }
        self.servers.sort_by(|a, b| a.name.cmp(&b.name));
        self.listing = more;
        if !more {
            self.listed = true;
            self.note = None;
        }
    }

    /// A server's connection changed after the list was taken. A server the
    /// list has not shown yet is kept by name, so its state is not lost
    /// before its page arrives.
    pub fn connection(&mut self, name: &str, connection: McpConnection, failure: Option<String>) {
        match self.servers.iter_mut().find(|known| known.name == name) {
            Some(known) => {
                known.connection = connection;
                known.failure = failure;
            }
            None => {
                self.servers.push(McpServer {
                    name: name.to_owned(),
                    connection,
                    failure,
                    ..McpServer::default()
                });
                self.servers.sort_by(|a, b| a.name.cmp(&b.name));
            }
        }
    }

    /// The operator asked to sign `server` in; its page comes later.
    pub fn sign_in_asked(&mut self, server: &str) {
        self.sign_in = Some(McpSignIn {
            server: server.to_owned(),
            url: None,
        });
        self.note = None;
    }

    pub fn sign_in_url(&mut self, server: &str, url: String) {
        self.sign_in = Some(McpSignIn {
            server: server.to_owned(),
            url: Some(url),
        });
    }

    /// A sign-in ended. Success says nothing about the server's new state
    /// on its own: the caller lists again to learn it.
    pub fn sign_in_finished(&mut self, server: &str, success: bool, error: Option<String>) {
        if self
            .sign_in
            .as_ref()
            .is_some_and(|sign_in| sign_in.server == server)
        {
            self.sign_in = None;
        }
        self.note = (!success).then(|| match error {
            Some(error) => format!("{server} was not signed in: {error}"),
            None => format!("{server} was not signed in."),
        });
    }

    /// A list or sign-in the provider refused, in its words.
    pub fn failed(&mut self, note: impl Into<String>) {
        self.listing = false;
        self.note = Some(note.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, auth: McpAuth, tools: &[&str]) -> McpServer {
        McpServer {
            name: name.to_owned(),
            auth,
            tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
            ..McpServer::default()
        }
    }

    #[test]
    fn the_wire_reads_into_one_connection_state() {
        assert_eq!(
            McpConnection::from_wire("connected"),
            McpConnection::Connected
        );
        assert_eq!(
            McpConnection::from_wire("ready"),
            McpConnection::Connected,
            "the startup notification's ready is the list's connected"
        );
        assert_eq!(
            McpConnection::from_wire("disabled"),
            McpConnection::Disabled
        );
        assert_eq!(
            McpConnection::from_wire("anything"),
            McpConnection::Unreported
        );
        assert_eq!(McpAuth::from_wire("oAuth"), McpAuth::OAuth);
        assert_eq!(McpAuth::from_wire("odd"), McpAuth::Unknown);
    }

    const WEB: &[&str] = &["web_search", "search_web", "search_the_web"];

    #[test]
    fn a_signed_in_running_search_tool_counts() {
        let brave = server("brave", McpAuth::OAuth, &["brave_web_search"]);
        assert!(brave.is_usable());
        assert_eq!(brave.blocked_reason(), None);
        assert!(usable_tool_marked(&[brave], WEB));
    }

    /// The trap: configured, tools listed, and nothing works because nobody
    /// signed in.
    #[test]
    fn a_signed_out_server_brings_nothing_and_says_so() {
        let waiting = server("brave", McpAuth::NotLoggedIn, &["brave_web_search"]);
        assert!(!waiting.is_usable() && waiting.needs_sign_in());
        assert_eq!(
            waiting.blocked_reason().as_deref(),
            Some("brave is not signed in")
        );
        assert!(!usable_tool_marked(&[waiting], WEB));
        let unknown = server("x", McpAuth::Unknown, &["web_search"]);
        assert!(!usable_tool_marked(&[unknown], WEB));
    }

    #[test]
    fn a_crashed_server_is_not_usable_however_well_signed_in() {
        let mut dead = server("brave", McpAuth::OAuth, &["web_search"]);
        dead.connection = McpConnection::Failed;
        dead.failure = Some("port already in use".to_owned());
        assert!(dead.auth.is_authenticated() && !dead.is_usable());
        assert_eq!(
            dead.blocked_reason().as_deref(),
            Some("port already in use")
        );
        assert!(!usable_tool_marked(&[dead.clone()], WEB));
        dead.failure = None;
        dead.connection = McpConnection::Cancelled;
        assert_eq!(
            dead.blocked_reason().as_deref(),
            Some("brave did not start")
        );
        dead.connection = McpConnection::Disabled;
        assert_eq!(
            dead.blocked_reason().as_deref(),
            Some("brave is turned off")
        );
    }

    #[test]
    fn unreported_is_not_a_failure() {
        let fresh = server("brave", McpAuth::BearerToken, &["web_search"]);
        assert_eq!(fresh.connection, McpConnection::Unreported);
        assert!(fresh.is_usable());
    }

    #[test]
    fn authentication_required_asks_for_a_sign_in() {
        let mut gated = server("github", McpAuth::OAuth, &["search_issues"]);
        gated.connection = McpConnection::AuthenticationRequired;
        assert!(!gated.is_usable() && gated.needs_sign_in());
        assert_eq!(
            gated.blocked_reason().as_deref(),
            Some("github is not signed in")
        );
    }

    #[test]
    fn tool_naming_is_a_convention_so_separators_and_case_are_ignored() {
        for name in [
            "web_search",
            "brave_web_search",
            "web-search-exa",
            "search_web",
            "SearchTheWeb",
        ] {
            let s = server("s", McpAuth::BearerToken, &[name]);
            assert!(usable_tool_marked(&[s], WEB), "{name}");
        }
    }

    /// From a live Codex (2026-12-15): its apps server lists 974 tools, 51
    /// of them some kind of search, and not one searches the web.
    #[test]
    fn a_file_mail_or_issue_search_is_not_web_search() {
        let apps = server(
            "codex_apps",
            McpAuth::BearerToken,
            &[
                "box.search",
                "box.search_files_keyword",
                "github.search_commits",
                "higgsfield.list_websites",
                "search_secrets",
            ],
        );
        assert!(!usable_tool_marked(&[apps], WEB));
    }

    #[test]
    fn a_directory_folds_pages_and_later_changes_in_name_order() {
        let mut directory = McpDirectory::default();
        assert!(!directory.is_listed() && !directory.is_listing());
        directory.listing_asked();
        directory.page(vec![server("zed", McpAuth::OAuth, &["z"])], true, true);
        assert!(directory.is_listing() && !directory.is_listed());
        directory.page(
            vec![server("alpha", McpAuth::NotLoggedIn, &["a"])],
            false,
            false,
        );
        let names: Vec<_> = directory
            .servers()
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["alpha", "zed"]);
        assert!(directory.is_listed() && !directory.is_listing());

        directory.connection("zed", McpConnection::Failed, Some("crashed".into()));
        let zed = &directory.servers()[1];
        assert_eq!(zed.connection, McpConnection::Failed);
        assert_eq!(zed.failure.as_deref(), Some("crashed"));
        assert_eq!(zed.tools, ["z"], "a change keeps what the list said");

        directory.connection("new", McpConnection::Starting, None);
        assert_eq!(directory.servers().len(), 3, "kept before its page");

        directory.listing_asked();
        directory.page(vec![server("only", McpAuth::OAuth, &[])], true, false);
        assert_eq!(directory.servers().len(), 1, "a first page starts over");
    }

    #[test]
    fn a_sign_in_is_held_then_cleared_and_a_refusal_is_named() {
        let mut directory = McpDirectory::default();
        directory.sign_in_asked("github");
        assert_eq!(
            directory.sign_in(),
            Some(&McpSignIn {
                server: "github".into(),
                url: None
            })
        );
        directory.sign_in_url("github", "https://example.test/authorize".into());
        assert_eq!(
            directory.sign_in().and_then(|s| s.url.as_deref()),
            Some("https://example.test/authorize")
        );
        directory.sign_in_finished("github", false, Some("denied".into()));
        assert_eq!(directory.sign_in(), None);
        assert_eq!(directory.note(), Some("github was not signed in: denied"));
        directory.listing_asked();
        directory.page(Vec::new(), true, false);
        assert_eq!(directory.note(), None, "a good list clears the note");
        assert!(directory.is_listed() && directory.servers().is_empty());

        directory.sign_in_asked("drive");
        directory.sign_in_finished("drive", true, None);
        assert_eq!((directory.sign_in(), directory.note()), (None, None));
    }

    #[test]
    fn a_failed_list_stops_listing_and_says_why() {
        let mut directory = McpDirectory::default();
        directory.listing_asked();
        directory.failed("the AI could not list its connectors");
        assert!(!directory.is_listing() && !directory.is_listed());
        assert_eq!(
            directory.note(),
            Some("the AI could not list its connectors")
        );
    }

    #[test]
    fn a_failed_tool_listing_is_named() {
        let mut s = server("drive", McpAuth::OAuth, &[]);
        s.tools_error = Some("timed out".to_owned());
        assert!(s.is_usable(), "it runs; its tools could not be listed");
        assert_eq!(
            s.blocked_reason().as_deref(),
            Some("drive could not list its tools: timed out")
        );
    }
}
