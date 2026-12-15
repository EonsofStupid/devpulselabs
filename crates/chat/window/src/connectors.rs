//! The connectors panel (retired merge 10b, from `735a9fc4`): the MCP
//! servers the chosen AI can reach, whether each is signed in and running,
//! and the tools it brings. The `+` menu's Connectors entry opens it.
//!
//! The host folds what the AI reports into a [`McpDirectory`] and hands it
//! over with [`ChatWindow::set_provider_connectors`]; the window only paints
//! it and asks. A sign-in page is held behind a button for the operator to
//! open, never opened for them.

use super::*;
use dpl_ai_core::connector::{McpAuth, McpConnection, McpDirectory, McpServer};

pub const CONNECTORS_ID: PilotId = PilotId::new("chat.connectors");
pub const CONNECTORS_REFRESH_ID: PilotId = PilotId::new("chat.connectors.refresh");
pub const CONNECTORS_RELOAD_ID: PilotId = PilotId::new("chat.connectors.reload");
pub const CONNECTORS_NOTE_ID: PilotId = PilotId::new("chat.connectors.note");
pub const CONNECTOR_ID: PilotId = PilotId::new("chat.connectors.server");

/// How many tool names a row spells out before "and N more"; the tooltip
/// always holds them all.
const TOOLS_SHOWN: usize = 4;

/// How many tool names the tooltip lists. A live Codex apps server brings
/// 974; a tooltip that tall is unreadable.
const TOOLS_IN_TIP: usize = 40;

/// How much of a provider's own error a row shows; the rest is on hover.
/// Codex's MCP errors carry whole Rust type names and run past 900
/// characters.
const REASON_SHOWN: usize = 160;

impl ChatWindow {
    /// What an AI reported about its connectors, folded by the host.
    pub fn set_provider_connectors(&mut self, provider: ProviderId, directory: McpDirectory) {
        self.connectors.insert(provider, directory);
        // A connector that went down can take a mode with it.
        self.retain_offered_modes();
    }

    pub fn provider_connectors(&self, provider: ProviderId) -> Option<&McpDirectory> {
        self.connectors.get(&provider)
    }

    /// The connectors of the AI behind the composer, as last reported.
    pub(super) fn connector_servers(&self) -> &[McpServer] {
        self.selected_provider_id()
            .and_then(|provider| self.connectors.get(&provider))
            .map(McpDirectory::servers)
            .unwrap_or_default()
    }

    /// Open the panel for the AI behind the composer, asking it for a fresh
    /// list unless one is already on its way.
    pub(super) fn open_connectors(&mut self, intents: &mut Vec<ChatWindowIntent>) {
        intents.push(ChatWindowIntent::SetOverlay(Some(
            DomainOverlay::Connectors,
        )));
        if let Some(provider) = self.selected_provider_id() {
            let listing = self
                .connectors
                .get(&provider)
                .is_some_and(McpDirectory::is_listing);
            if !listing {
                intents.push(ChatWindowIntent::ListConnectors(provider));
            }
        }
    }

    pub(super) fn connectors_overlay(
        &mut self,
        ui: &mut egui::Ui,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        if self.domain_states.ai.overlay != Some(DomainOverlay::Connectors) {
            return;
        }
        let (ai, _) = self.advertised();
        let ai = ai.unwrap_or("This AI");
        let provider = self.selected_provider_id();
        let directory = provider
            .and_then(|provider| self.connectors.get(&provider))
            .cloned()
            .unwrap_or_default();
        let fluid = cl::Fluid::of(ui.max_rect());
        let mut open = true;
        egui::Window::new("Connectors")
            .id(egui::Id::unique(CONNECTORS_ID.as_str()))
            .anchor(Align2::LEFT_TOP, [270.0, 92.0])
            .default_width(460.0)
            .max_height(ui.max_rect().height() * 0.8)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(chat::panel::RAISED)
                    .stroke(Stroke::new(1.0, Tone::Cyan.color()))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ui.ctx(), |ui| {
                ui.set_width(430.0);
                let panel = ui
                    .vertical(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "CONNECTORS · {}",
                                ai.to_ascii_uppercase()
                            ))
                            .monospace()
                            .small()
                            .color(Tone::Cyan.color()),
                        );
                        ui.label(
                            RichText::new(format!(
                                "The services {ai} can reach, from its own settings."
                            ))
                            .small()
                            .color(cl::ink::MUTED),
                        );
                        ui.add_space(fluid.sp_1());
                        let Some(provider) = provider else {
                            ui.label("Choose an AI to see its connectors.");
                            return;
                        };
                        // The controls first, so a long list scrolls under
                        // them and never pushes them out of the panel.
                        ui.horizontal_wrapped(|ui| {
                            let idle = !directory.is_listing();
                            if connectors_button(
                                ui,
                                CONNECTORS_REFRESH_ID.path(),
                                "Refresh",
                                &format!("Ask {ai} again which connectors it has"),
                                idle,
                                fluid.tap_min(),
                            )
                            .clicked()
                            {
                                intents.push(ChatWindowIntent::ListConnectors(provider));
                            }
                            if connectors_button(
                                ui,
                                CONNECTORS_RELOAD_ID.path(),
                                "Re-read settings",
                                &format!(
                                    "Have {ai} re-read its connector settings, after you add or change one"
                                ),
                                idle,
                                fluid.tap_min(),
                            )
                            .clicked()
                            {
                                intents.push(ChatWindowIntent::ReloadConnectors(provider));
                            }
                        });
                        if let Some(note) = directory.note() {
                            let line = ui.label(
                                RichText::new(note).small().color(Tone::Amber.color()),
                            );
                            ui.pilot_track(
                                &line,
                                NodeMetadata::new(CONNECTORS_NOTE_ID, Role::Alert, note),
                            );
                        }
                        ui.separator();
                        empty_state(ui, ai, &directory);
                        egui::ScrollArea::vertical()
                            .max_height(ui.available_height().max(160.0))
                            .show(ui, |ui| {
                                for server in attention_first(directory.servers()) {
                                    server_row(ui, ai, provider, server, &directory, intents);
                                    ui.separator();
                                }
                            });
                    })
                    .response;
                let mut metadata = NodeMetadata::new(CONNECTORS_ID, Role::Dialog, "Connectors");
                metadata.value = Some(directory.servers().len().to_string());
                ui.pilot_track(&panel, metadata);
            });
        if !open {
            intents.push(ChatWindowIntent::SetOverlay(None));
        }
    }
}

/// The servers in the order the operator acts on them: a sign-in first,
/// then anything down or unsure, then the ones that serve; by name within
/// each.
fn attention_first(servers: &[McpServer]) -> Vec<&McpServer> {
    let mut shown: Vec<&McpServer> = servers.iter().collect();
    shown.sort_by_key(|server| {
        if server.needs_sign_in() {
            0
        } else if server.blocked_reason().is_some() {
            1
        } else {
            2
        }
    });
    shown
}

/// Which empty this is. "None set up" and "has not answered" look the same
/// and only one is the operator's to fix.
fn empty_state(ui: &mut egui::Ui, ai: &str, directory: &McpDirectory) {
    if !directory.servers().is_empty() {
        return;
    }
    if directory.is_listing() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new(format!("Asking {ai}…")).small());
        });
    } else if directory.is_listed() {
        ui.label(format!("{ai} has no connectors set up."));
        ui.label(
            RichText::new(format!(
                "Add one in {ai}'s own settings, then press Re-read settings."
            ))
            .small()
            .color(cl::ink::MUTED),
        );
    } else {
        ui.label(
            RichText::new(format!("{ai} has not said which connectors it has yet."))
                .small()
                .color(cl::ink::MUTED),
        );
    }
}

/// One server: its state as a dot and in words, its tools, what blocks it,
/// and a sign-in where signing in is what would help.
fn server_row(
    ui: &mut egui::Ui,
    ai: &str,
    provider: ProviderId,
    server: &McpServer,
    directory: &McpDirectory,
    intents: &mut Vec<ChatWindowIntent>,
) {
    let fluid = cl::Fluid::of(ui.max_rect());
    let row_id = CONNECTOR_ID.child(&PilotKey::new(server.name.as_str()));
    let (state, color) = server_state(server);
    let row = ui
        .vertical(|ui| {
            ui.horizontal(|ui| {
                status_dot(ui, color);
                ui.label(RichText::new(&server.name).strong().color(cl::ink::STRONG));
                if let Some(version) = &server.version {
                    ui.label(
                        RichText::new(version)
                            .small()
                            .monospace()
                            .color(cl::ink::SUBTLE),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(state).small().color(color));
                });
            });
            if let Some(description) = &server.description {
                ui.label(RichText::new(description).small().color(cl::ink::MUTED));
            }
            if !server.tools.is_empty() {
                let tools = ui.label(
                    RichText::new(tools_line(&server.tools))
                        .small()
                        .color(cl::ink::MUTED),
                );
                let _ = cl::tip(tools, &tools_tip(&server.tools));
            }
            if let Some(reason) = server.blocked_reason() {
                let line = ui.label(
                    RichText::new(clipped(&reason, REASON_SHOWN))
                        .small()
                        .color(Tone::Amber.color()),
                );
                if reason.chars().count() > REASON_SHOWN {
                    let _ = cl::tip(line, &reason);
                }
            }
            if server.needs_sign_in() {
                sign_in_controls(
                    ui,
                    ai,
                    provider,
                    server,
                    directory,
                    fluid.tap_min(),
                    intents,
                );
            }
        })
        .response;
    let mut metadata = NodeMetadata::new(row_id, Role::ListItem, &server.name);
    metadata.value = Some(state.to_owned());
    metadata.description = server.blocked_reason();
    ui.pilot_track(&row, metadata);
}

fn sign_in_controls(
    ui: &mut egui::Ui,
    ai: &str,
    provider: ProviderId,
    server: &McpServer,
    directory: &McpDirectory,
    tap: f32,
    intents: &mut Vec<ChatWindowIntent>,
) {
    let id = CONNECTOR_ID
        .child(&PilotKey::new(server.name.as_str()))
        .child(&PilotKey::new("sign-in"));
    match directory.sign_in() {
        Some(sign_in) if sign_in.server == server.name => match &sign_in.url {
            Some(url) => {
                let tip = format!(
                    "Opens {} in your browser. {ai} finishes the sign-in when you are done there.",
                    url_host(url)
                );
                if connectors_button(ui, id, "Open sign-in page", &tip, true, tap).clicked() {
                    intents.push(ChatWindowIntent::OpenConnectorSignIn {
                        provider,
                        url: url.clone(),
                    });
                }
            }
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(format!("Waiting for {ai} to start the sign-in…")).small(),
                    );
                });
            }
        },
        other => {
            // One sign-in at a time: a second would race the first's page.
            let free = other.is_none();
            let tip = if free {
                format!("Ask {ai} to start signing {} in", server.name)
            } else {
                "Finish the sign-in already started first".to_owned()
            };
            if connectors_button(ui, id, "Sign in", &tip, free, tap).clicked() {
                intents.push(ChatWindowIntent::SignInConnector {
                    provider,
                    server: server.name.clone(),
                });
            }
        }
    }
}

/// A server's state in words and its colour: lime can serve, amber needs
/// something, coral is down, subtle is off.
fn server_state(server: &McpServer) -> (&'static str, Color32) {
    if server.needs_sign_in() {
        return ("Needs sign-in", Tone::Amber.color());
    }
    match server.connection {
        McpConnection::Failed => ("Failed to start", Tone::Coral.color()),
        McpConnection::Cancelled => ("Stopped", Tone::Coral.color()),
        McpConnection::Disabled => ("Turned off", cl::ink::SUBTLE),
        McpConnection::Starting => ("Starting", Tone::Amber.color()),
        McpConnection::NotStarted => ("Not started", cl::ink::SUBTLE),
        McpConnection::AuthenticationRequired => ("Needs sign-in", Tone::Amber.color()),
        McpConnection::Connected | McpConnection::Unreported => match server.auth {
            McpAuth::Unknown => ("Sign-in unknown", Tone::Amber.color()),
            _ if server.tools_error.is_some() => ("Tools unknown", Tone::Amber.color()),
            _ => ("Ready", Tone::Lime.color()),
        },
    }
}

/// "3 tools: a, b, c" or "9 tools: a, b, c, d and 5 more".
fn tools_line(tools: &[String]) -> String {
    let count = tools.len();
    let noun = if count == 1 { "tool" } else { "tools" };
    let shown = tools
        .iter()
        .take(TOOLS_SHOWN)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if count > TOOLS_SHOWN {
        format!("{count} {noun}: {shown} and {} more", count - TOOLS_SHOWN)
    } else {
        format!("{count} {noun}: {shown}")
    }
}

/// Every tool name, one a line, up to [`TOOLS_IN_TIP`], then how many more.
fn tools_tip(tools: &[String]) -> String {
    let mut tip = tools
        .iter()
        .take(TOOLS_IN_TIP)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    if tools.len() > TOOLS_IN_TIP {
        tip.push_str(&format!("\n… and {} more", tools.len() - TOOLS_IN_TIP));
    }
    tip
}

/// `text`'s first line, cut to `max` characters with an ellipsis.
fn clipped(text: &str, max: usize) -> String {
    let line = text.lines().next().unwrap_or_default();
    if line.chars().count() <= max && line.len() == text.len() {
        return line.to_owned();
    }
    let cut: String = line.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

/// The host a sign-in page lives on, so the tooltip says where the browser
/// goes before the operator presses.
fn url_host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

fn connectors_button(
    ui: &mut egui::Ui,
    id: impl Into<PilotPath>,
    label: &str,
    tooltip: &str,
    enabled: bool,
    height: f32,
) -> egui::Response {
    let response = cl::tip(
        ui.add_enabled(
            enabled,
            egui::Button::new(label).min_size(egui::vec2(0.0, height)),
        ),
        tooltip,
    );
    ui.pilot_track(&response, NodeMetadata::new(id, Role::Button, label));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(name: &str, auth: McpAuth, connection: McpConnection) -> McpServer {
        McpServer {
            name: name.into(),
            auth,
            connection,
            ..McpServer::default()
        }
    }

    #[test]
    fn each_state_reads_in_words_and_colour() {
        let ready = server("a", McpAuth::OAuth, McpConnection::Connected);
        assert_eq!(server_state(&ready), ("Ready", Tone::Lime.color()));
        let signed_out = server("b", McpAuth::NotLoggedIn, McpConnection::Connected);
        assert_eq!(server_state(&signed_out).0, "Needs sign-in");
        let failed = server("c", McpAuth::OAuth, McpConnection::Failed);
        assert_eq!(
            server_state(&failed),
            ("Failed to start", Tone::Coral.color())
        );
        let off = server("d", McpAuth::Unsupported, McpConnection::Disabled);
        assert_eq!(server_state(&off), ("Turned off", cl::ink::SUBTLE));
        let unknown = server("e", McpAuth::Unknown, McpConnection::Unreported);
        assert_eq!(server_state(&unknown).0, "Sign-in unknown");
    }

    #[test]
    fn what_needs_the_operator_comes_first() {
        let servers = [
            server("apps", McpAuth::BearerToken, McpConnection::Unreported),
            server("notes", McpAuth::Unsupported, McpConnection::Failed),
            server("tracker", McpAuth::NotLoggedIn, McpConnection::Unreported),
            server("brave", McpAuth::OAuth, McpConnection::Connected),
        ];
        let order: Vec<_> = attention_first(&servers)
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(order, ["tracker", "notes", "apps", "brave"]);
    }

    #[test]
    fn a_long_tool_list_is_cut_and_counted() {
        let tools: Vec<String> = (1..=6).map(|n| format!("t{n}")).collect();
        assert_eq!(tools_line(&tools), "6 tools: t1, t2, t3, t4 and 2 more");
        assert_eq!(tools_line(&tools[..1]), "1 tool: t1");
    }

    #[test]
    fn a_huge_tool_list_and_a_long_error_stay_readable() {
        let tools: Vec<String> = (0..974).map(|n| format!("app.tool_{n}")).collect();
        let tip = tools_tip(&tools);
        assert_eq!(tip.lines().count(), TOOLS_IN_TIP + 1);
        assert!(tip.ends_with("… and 934 more"));
        let long = "MCP startup failed: ".to_owned() + &"x".repeat(900);
        let short = clipped(&long, REASON_SHOWN);
        assert_eq!(short.chars().count(), REASON_SHOWN + 1);
        assert!(short.ends_with('…'));
        assert_eq!(
            clipped("brave is not signed in", REASON_SHOWN),
            "brave is not signed in"
        );
        assert_eq!(clipped("first\nsecond", REASON_SHOWN), "first…");
    }

    #[test]
    fn the_sign_in_tooltip_names_where_the_browser_goes() {
        assert_eq!(
            url_host("https://auth.example.com/authorize?state=x"),
            "auth.example.com"
        );
        assert_eq!(url_host("https://auth.example.com"), "auth.example.com");
        assert_eq!(url_host("odd"), "odd");
    }
}
