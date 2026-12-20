//! The chat rail's model (CS1, chat program §4.8.5): which chats unfold
//! under an AI, in what order and how many, and which AIs are open. No
//! painting and no IO: the window builds [`RailChat`]s from its live
//! sessions and the transcripts on this machine, and paints what this says.

use super::{
    activation_color, active_session_count, cl, group_awaiting, icon_button, icon_word_button,
    micro_heading, provider_mark, provider_status, provider_tone, rail_subscriptions,
    sidebar_destination_button, sidebar_row, status_dot, ChatWindow, ChatWindowIntent,
    DomainOverlay, NodeMetadata, PilotId, PilotKey, ProviderView, Role, Tone, UiPilotExt,
    CLYFFY_ROW_ID, NEW_CHAT_ID, PROVIDERS_ID, SESSIONS_ID,
};
use dpl_ai_core::capability::Capability;
use dpl_ai_core::provider::ProviderId;
use dpl_chat_core::{ChatSessionId, SessionState};
use dpl_chat_store::HistoryLocator;
use egui::{Align, Layout, RichText, Sense, TextEdit};
use std::collections::{BTreeMap, BTreeSet};

pub const RAIL_FIND_ID: PilotId = PilotId::new("chat.rail.find");
pub const AI_ROW_ID: PilotId = PilotId::new("chat.rail.ai");
pub const SHOW_ALL_ID: PilotId = PilotId::new("chat.rail.show-all");
pub const PEOPLE_ID: PilotId = PilotId::new("chat.rail.people");
pub const CONTENT_ICON_ID: PilotId = PilotId::new("chat.rail.content");

/// How many chats an AI shows before "Show all".
pub(crate) const LATEST: usize = 5;

/// The heading of chats tied to no project.
pub(crate) const GENERAL: &str = "General";

/// Which chat a row opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChatKey {
    Live(ChatSessionId),
    Saved(HistoryLocator),
}

/// One chat as the rail lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RailChat {
    pub(crate) key: ChatKey,
    pub(crate) title: String,
    /// The project it belongs to; empty for a general chat.
    pub(crate) workspace: String,
    /// A live chat's state; `None` for a saved transcript.
    pub(crate) state: Option<SessionState>,
    /// Larger is newer. Live chats outrank every saved one.
    pub(crate) recency: u64,
}

/// One group of chats under an AI: General, or one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChatGroup {
    /// What the rail shows: "General", or the project folder's name.
    pub(crate) heading: String,
    /// The project's whole path, for the heading's tooltip; empty for General.
    pub(crate) workspace: String,
    pub(crate) chats: Vec<RailChat>,
}

/// One AI's chats, ready to paint: grouped General first, then by project,
/// each group newest first; and how many more "Show all" would reveal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Unfolded {
    pub(crate) groups: Vec<ChatGroup>,
    pub(crate) hidden: usize,
}

/// A project's name as the rail shows it: its folder's name, not the whole
/// path (`C:/work/devpulse` reads "devpulse").
pub(crate) fn project_name(workspace: &str) -> String {
    workspace
        .trim()
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// A chat's state in plain words, the same in the rail and the open-chat
/// bar. A chat not started yet is ready.
pub(crate) fn state_word(state: Option<SessionState>) -> &'static str {
    match state {
        Some(SessionState::Running) => "working",
        Some(SessionState::Attention) => "needs attention",
        Some(SessionState::Failed) => "failed",
        Some(SessionState::Expired) => "expired",
        Some(SessionState::ReadOnly) => "read only",
        Some(SessionState::Idle) | None => "ready",
    }
}

/// The colour that carries [`state_word`].
pub(crate) fn state_tone(state: Option<SessionState>) -> egui::Color32 {
    match state {
        Some(SessionState::Running) => Tone::Cyan.color(),
        Some(SessionState::Attention | SessionState::ReadOnly) => Tone::Amber.color(),
        Some(SessionState::Failed) => Tone::Coral.color(),
        Some(SessionState::Expired) => cl::ink::SUBTLE,
        Some(SessionState::Idle) | None => Tone::Lime.color(),
    }
}

/// Orders, filters and caps one AI's chats. `find` keeps the chats whose
/// title contains it (ignoring case). The newest [`LATEST`] are shown unless
/// `show_all`, and the cap is taken before grouping, so the newest chats are
/// the ones shown whatever project they belong to.
pub(crate) fn unfold_chats(mut chats: Vec<RailChat>, find: &str, show_all: bool) -> Unfolded {
    let find = find.trim().to_lowercase();
    if !find.is_empty() {
        chats.retain(|chat| chat.title.to_lowercase().contains(&find));
    }
    chats.sort_by_key(|chat| std::cmp::Reverse(chat.recency));
    let hidden = if show_all {
        0
    } else {
        chats.len().saturating_sub(LATEST)
    };
    if !show_all {
        chats.truncate(LATEST);
    }
    // General first (`false` sorts first), then projects by name, then by
    // path, so two folders of one name stay apart.
    let mut grouped: BTreeMap<(bool, String, String), Vec<RailChat>> = BTreeMap::new();
    for chat in chats {
        let workspace = chat.workspace.trim().to_owned();
        let key = if workspace.is_empty() {
            (false, GENERAL.to_owned(), String::new())
        } else {
            (true, project_name(&workspace), workspace)
        };
        grouped.entry(key).or_default().push(chat);
    }
    Unfolded {
        groups: grouped
            .into_iter()
            .map(|((_, heading, workspace), chats)| ChatGroup {
                heading,
                workspace,
                chats,
            })
            .collect(),
        hidden,
    }
}

/// How many of an AI's chats are working right now.
pub(crate) fn running(chats: &[RailChat]) -> usize {
    chats
        .iter()
        .filter(|chat| chat.state == Some(SessionState::Running))
        .count()
}

/// Which AIs are open in the rail, which show every chat, and the find
/// text. Several AIs may be open at once, and the open chat's AI always is.
/// Kept for the window's life.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RailState {
    open: BTreeSet<ProviderId>,
    show_all: BTreeSet<ProviderId>,
    pub(crate) find: String,
}

impl RailState {
    /// Whether `provider` is open: opened by the operator, or the AI of the
    /// chat that is open now.
    pub(crate) fn is_open(&self, provider: ProviderId, current: Option<ProviderId>) -> bool {
        current == Some(provider) || self.open.contains(&provider)
    }

    /// Opens or closes `provider`. The open chat's AI stays open: closing it
    /// would hide the chat the operator is in.
    pub(crate) fn toggle(&mut self, provider: ProviderId, current: Option<ProviderId>) {
        if current == Some(provider) {
            self.open.insert(provider);
            return;
        }
        if !self.open.remove(&provider) {
            self.open.insert(provider);
        }
    }

    pub(crate) fn shows_all(&self, provider: ProviderId) -> bool {
        self.show_all.contains(&provider)
    }

    pub(crate) fn show_all(&mut self, provider: ProviderId) {
        self.show_all.insert(provider);
    }
}

impl ChatWindow {
    /// One AI's chats as the rail lists them: its live sessions (a later
    /// one is newer, and every live chat outranks a saved one), then the
    /// transcripts on this machine.
    pub(super) fn rail_chats(&self, provider: &ProviderView) -> Vec<RailChat> {
        let id = provider.registration.manifest.descriptor.id;
        let count = provider.sessions.len() as u64;
        let mut chats: Vec<RailChat> = provider
            .sessions
            .iter()
            .enumerate()
            .map(|(index, session)| RailChat {
                key: ChatKey::Live(session.id),
                title: session.title.clone(),
                workspace: session.workspace.clone(),
                state: Some(session.state),
                recency: u64::MAX - (count - index as u64),
            })
            .collect();
        if let Some(index) = self
            .histories
            .get(&id)
            .and_then(|history| history.index.as_ref())
        {
            chats.extend(index.sessions.iter().map(|saved| RailChat {
                key: ChatKey::Saved(saved.locator),
                title: saved.summary.title.clone(),
                workspace: saved.summary.workspace.clone(),
                state: None,
                recency: saved.modified_millis,
            }));
        }
        chats
    }

    /// Above everything that scrolls: find a chat, and start one.
    pub(super) fn rail_top(&self, ui: &mut egui::Ui, intents: &mut Vec<ChatWindowIntent>) {
        let mut find = self.rail.find.clone();
        let response = ui.add(
            TextEdit::singleline(&mut find)
                .hint_text("Find a chat")
                .desired_width(f32::INFINITY),
        );
        let response = cl::tip(response, "Show only the chats whose title has these words");
        let mut metadata = NodeMetadata::new(RAIL_FIND_ID, Role::TextInput, "Find a chat");
        metadata.value = Some(find.clone());
        ui.pilot_track(&response, metadata);
        if response.changed() {
            intents.push(ChatWindowIntent::FindChats(find));
        }
        let selected = self.runtime.selected_provider();
        let target = selected.as_ref().map(|provider| {
            (
                provider.registration.manifest.descriptor.id,
                provider.registration.manifest.descriptor.label,
                provider.registration.activation.is_activated()
                    && provider
                        .registration
                        .has_capability(Capability::StartSession),
            )
        });
        let new_chat = cl::tip(
            sidebar_destination_button(ui, "+  New chat", true),
            "Start a new chat with the selected AI",
        );
        let mut metadata = NodeMetadata::new(
            NEW_CHAT_ID.child(&PilotKey::new("sidebar")),
            Role::Button,
            "New chat",
        );
        metadata.description = Some(match target {
            Some((_, label, true)) => format!("Start a new {label} session."),
            Some((_, label, false)) => {
                format!("Connect and qualify {label} before starting a session.")
            }
            None => "Choose an AI before starting a session.".into(),
        });
        ui.pilot_track(&new_chat, metadata);
        if new_chat.clicked() {
            intents.push(ChatWindowIntent::OpenNewChat(
                target.map(|(provider, _, _)| provider),
            ));
        }
    }

    /// The AI navigation (CS1): Clyffy pinned, each activated AI unfolding
    /// its own chats, Add an AI, and the saved API endpoints.
    pub(super) fn ai_rail(
        &self,
        ui: &mut egui::Ui,
        providers: &[ProviderView],
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        self.clyffy_row(ui, intents);
        let current = self.runtime.selected_provider_id();
        let activated = rail_subscriptions(providers);
        if activated.is_empty() {
            micro_heading(ui, "AIS");
            group_awaiting(ui, "No AI turned on yet");
        }
        for provider in activated {
            self.ai_section(ui, provider, current, intents);
        }
        ui.add_space(cl::space::S2);
        let add = cl::tip(
            sidebar_destination_button(ui, "+  Add an AI", true),
            "Turn on another AI: a subscription you hold, or an API endpoint",
        );
        let mut metadata = NodeMetadata::new(PROVIDERS_ID, Role::Button, "Add an AI");
        metadata.description =
            Some("Every AI: the subscriptions you hold and the API endpoints you saved.".into());
        ui.pilot_track(&add, metadata);
        if add.clicked() {
            intents.push(ChatWindowIntent::SetOverlay(Some(
                DomainOverlay::ProviderCatalog,
            )));
        }
        self.api_endpoints(ui, intents);
    }

    /// Clyffy, pinned above every AI: the house conversation, its backing
    /// a swappable binding. Ready only while a signed-in backing exists.
    fn clyffy_row(&self, ui: &mut egui::Ui, intents: &mut Vec<ChatWindowIntent>) {
        if !self.clyffy.present {
            return;
        }
        micro_heading(ui, "PINNED");
        let backing = self
            .clyffy
            .backing
            .map_or("no backing yet".to_owned(), |p| format!("via {}", p.0));
        let state = if self.clyffy.active {
            "ready"
        } else {
            "waiting for a signed-in provider"
        };
        let label = format!("C  Clyffy\n   {backing} · {state}");
        let response = cl::tip(
            sidebar_row(ui, &label, false),
            "DevPULSE's own session — /model picks which signed-in provider powers it.",
        );
        let mut metadata = NodeMetadata::new(CLYFFY_ROW_ID, Role::Tab, "Clyffy house session");
        metadata.value = Some(
            self.clyffy
                .backing
                .map_or("none".to_owned(), |p| p.0.to_owned()),
        );
        metadata.description = Some(state.to_owned());
        ui.pilot_track(&response, metadata);
        if response.clicked() {
            intents.push(ChatWindowIntent::SelectClyffy);
        }
    }

    /// One activated AI: its row, then its chats unfolding beneath it.
    fn ai_section(
        &self,
        ui: &mut egui::Ui,
        provider: &ProviderView,
        current: Option<ProviderId>,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        let descriptor = provider.registration.manifest.descriptor;
        let id = descriptor.id;
        let open = self.rail.is_open(id, current);
        let chats = self.rail_chats(provider);
        let working = running(&chats);
        let header = ai_row(ui, provider, open, working, current == Some(id));
        let hint = if open {
            format!("Fold {}'s chats away", descriptor.label)
        } else {
            format!("Show {}'s chats", descriptor.label)
        };
        let header = cl::tip(header, &hint);
        let mut metadata = NodeMetadata::new(
            AI_ROW_ID.child(&PilotKey::new(id.0)),
            Role::Button,
            descriptor.label,
        );
        metadata.value = Some(provider_status(&provider.registration));
        metadata.expanded = Some(open);
        ui.pilot_track(&header, metadata);
        if header.clicked() {
            intents.push(ChatWindowIntent::ToggleAiRow(id));
            if !open {
                intents.push(ChatWindowIntent::SelectProvider(id));
            }
        }
        let unfolded = unfold_chats(chats, &self.rail.find, self.rail.shows_all(id));
        let factor =
            cl::patterns::unfold(ui.ctx(), egui::Id::unique(("chat.rail.unfold", id.0)), open);
        // The body's real height, measured as it paints; the first frame
        // uses an estimate.
        let measured = egui::Id::unique(("chat.rail.body", id.0));
        let estimate = 12.0
            + unfolded.groups.len() as f32 * 18.0
            + unfolded
                .groups
                .iter()
                .map(|group| group.chats.len())
                .sum::<usize>() as f32
                * 38.0
            + if unfolded.hidden > 0 { 28.0 } else { 0.0 };
        let full = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(measured))
            .unwrap_or(estimate);
        cl::patterns::accordion_body(ui, factor, full, |child| {
            let top = child.cursor().min.y;
            child.add_space(4.0);
            self.ai_chats(child, provider, &unfolded, intents);
            child.add_space(4.0);
            let height = child.cursor().min.y - top;
            child.ctx().data_mut(|d| d.insert_temp(measured, height));
        });
        ui.add_space(2.0);
    }

    /// One AI's chats as the rail lists them: a failed scan said plainly,
    /// the chats grouped General first then by project, and Show all. The
    /// wide rail's accordion and the narrow rail's flyout both paint this.
    fn ai_chats(
        &self,
        ui: &mut egui::Ui,
        provider: &ProviderView,
        unfolded: &Unfolded,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        let id = provider.registration.manifest.descriptor.id;
        // A failed scan of this computer's saved chats is said, not
        // hidden behind "No chats yet".
        if let Some(error) = self
            .histories
            .get(&id)
            .and_then(|history| history.error.as_deref())
        {
            ui.label(RichText::new(error).small().color(Tone::Coral.color()));
        }
        if unfolded.groups.is_empty() {
            let empty = if self.rail.find.trim().is_empty() {
                "No chats yet"
            } else {
                "No chat matches"
            };
            ui.label(RichText::new(empty).small().color(cl::ink::SUBTLE));
        }
        if !unfolded.groups.is_empty() {
            // The list exists only when there are chats, so "it is visible"
            // is the honest test that an AI's chats surfaced.
            let list = ui
                .scope(|ui| {
                    for group in &unfolded.groups {
                        let heading = ui
                            .scope(|ui| micro_heading(ui, &group.heading.to_uppercase()))
                            .response;
                        if !group.workspace.is_empty() {
                            let _ = cl::tip(heading, &group.workspace);
                        }
                        for chat in &group.chats {
                            self.chat_row(ui, provider, chat, intents);
                        }
                    }
                })
                .response;
            let shown: usize = unfolded.groups.iter().map(|group| group.chats.len()).sum();
            let mut metadata = NodeMetadata::new(
                AI_ROW_ID
                    .child(&PilotKey::new(id.0))
                    .child(&PilotKey::new("chats")),
                Role::List,
                format!(
                    "{}'s chats",
                    provider.registration.manifest.descriptor.label
                ),
            );
            metadata.value = Some(format!("{} chats", shown + unfolded.hidden));
            ui.pilot_track(&list, metadata);
        }
        if unfolded.hidden > 0 {
            let more = cl::tip(
                sidebar_destination_button(
                    ui,
                    &format!("Show all ({} more)", unfolded.hidden),
                    true,
                ),
                "Show every chat with this AI",
            );
            ui.pilot_track(
                &more,
                NodeMetadata::new(
                    SHOW_ALL_ID.child(&PilotKey::new(id.0)),
                    Role::Button,
                    "Show all",
                ),
            );
            if more.clicked() {
                intents.push(ChatWindowIntent::ShowAllChats(id));
            }
        }
    }

    /// One chat under its AI: a live session or a transcript on this
    /// machine. The pilot ids are the ones the flat list had.
    fn chat_row(
        &self,
        ui: &mut egui::Ui,
        provider: &ProviderView,
        chat: &RailChat,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        let id = provider.registration.manifest.descriptor.id;
        match chat.key {
            ChatKey::Live(session) => {
                let selected = self.runtime.selected_provider_id() == Some(id)
                    && provider.active_session == Some(session);
                let state = state_word(chat.state);
                let response = sidebar_row(ui, &format!("{}\n   {state}", chat.title), selected);
                let mut metadata = NodeMetadata::new(
                    SESSIONS_ID
                        .child(&PilotKey::new(id.0))
                        .child(&PilotKey::new(session.to_string())),
                    Role::Tab,
                    chat.title.clone(),
                );
                metadata.selected = Some(selected);
                metadata.value = Some(state.to_owned());
                ui.pilot_track(&response, metadata);
                if response.clicked() {
                    intents.push(ChatWindowIntent::SelectSession {
                        provider: id,
                        session,
                    });
                }
            }
            ChatKey::Saved(locator) => {
                let selected = self.history_focus == Some((id, locator));
                let response = cl::tip(
                    sidebar_row(
                        ui,
                        &format!("{}\n   saved on this computer", chat.title),
                        selected,
                    ),
                    "A chat saved on this computer; open it to read it",
                );
                let mut metadata = NodeMetadata::new(
                    SESSIONS_ID
                        .child(&PilotKey::new(id.0))
                        .child(&PilotKey::new("history"))
                        .child(&PilotKey::new(locator.value().to_string())),
                    Role::Tab,
                    chat.title.clone(),
                );
                metadata.selected = Some(selected);
                ui.pilot_track(&response, metadata);
                if response.clicked() {
                    intents.push(ChatWindowIntent::SelectHistorySession {
                        provider: id,
                        locator,
                    });
                }
            }
        }
    }

    /// People and Content, as icons: their counts on hover, an overlay on
    /// click.
    pub(super) fn domain_icons(&self, ui: &mut egui::Ui, intents: &mut Vec<ChatWindowIntent>) {
        ui.horizontal(|ui| self.people_and_content(ui, true, intents));
    }

    /// People and Content, with their words in the wide rail and as icons
    /// alone in the narrow one. The counts are in the tooltip either way.
    fn people_and_content(
        &self,
        ui: &mut egui::Ui,
        words: bool,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        let conversations = self.social.conversations().len();
        let unread = self.social.total_unread();
        let people = if words {
            icon_word_button(ui, "people", "People", true, false)
        } else {
            icon_button(ui, "people")
        };
        let people = cl::tip(
            people,
            &format!("People: {conversations} conversations, {unread} unread"),
        );
        let mut metadata = NodeMetadata::new(PEOPLE_ID, Role::Button, "People");
        metadata.value = Some(format!("{conversations} conversations, {unread} unread"));
        ui.pilot_track(&people, metadata);
        if people.clicked() {
            intents.push(ChatWindowIntent::SetOverlay(Some(DomainOverlay::People)));
        }
        let episodes = self.content.episodes.len();
        let content = if words {
            icon_word_button(ui, "content", "Content", true, false)
        } else {
            icon_button(ui, "content")
        };
        let content = cl::tip(
            content,
            &format!("Content: {episodes} episodes and templates"),
        );
        let mut metadata = NodeMetadata::new(CONTENT_ICON_ID, Role::Button, "Content");
        metadata.value = Some(format!("{episodes} episodes"));
        ui.pilot_track(&content, metadata);
        if content.clicked() {
            intents.push(ChatWindowIntent::SetOverlay(Some(DomainOverlay::Content)));
        }
    }

    /// The narrow rail (CS1), for a window too narrow for the full one:
    /// icons with tooltips. New chat, General, each signed-in AI (its chats
    /// open beside it), Add an AI, People and Content, and the whole rail
    /// in a list.
    pub(super) fn narrow_rail(&self, ui: &mut egui::Ui, intents: &mut Vec<ChatWindowIntent>) {
        let providers = self.runtime.provider_views();
        let current = self.runtime.selected_provider_id();
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = cl::space::S2;
            let target = self.runtime.selected_provider().map(|provider| {
                (
                    provider.registration.manifest.descriptor.id,
                    provider.registration.manifest.descriptor.label,
                )
            });
            let new_chat = cl::tip(
                icon_button(ui, "new-chat"),
                &match target {
                    Some((_, label)) => format!("New chat with {label}"),
                    None => "New chat — add an AI first".to_owned(),
                },
            );
            ui.pilot_track(
                &new_chat,
                NodeMetadata::new(
                    NEW_CHAT_ID.child(&PilotKey::new("narrow")),
                    Role::Button,
                    "New chat",
                ),
            );
            if new_chat.clicked() {
                intents.push(ChatWindowIntent::OpenNewChat(target.map(|(id, _)| id)));
            }

            if self.clyffy.present {
                let general = cl::tip(
                    icon_word_button(ui, "general", "", true, self.general_open),
                    "General — your chat with Clyffy, DevPULSE's own AI",
                );
                let mut metadata = NodeMetadata::new(
                    CLYFFY_ROW_ID.child(&PilotKey::new("narrow")),
                    Role::Tab,
                    "General",
                );
                metadata.selected = Some(self.general_open);
                ui.pilot_track(&general, metadata);
                if general.clicked() {
                    intents.push(ChatWindowIntent::SelectClyffy);
                }
            }

            for provider in rail_subscriptions(&providers) {
                self.narrow_ai(ui, provider, current, intents);
            }

            let add = cl::tip(
                cl::patterns::bleed_glyph(
                    ui,
                    egui::Id::unique("dpl_chat_providers_bleed_compact"),
                    self.bleed,
                ),
                "Add an AI — a subscription you hold, or an API endpoint",
            );
            let mut metadata = NodeMetadata::new(
                PROVIDERS_ID.child(&PilotKey::new("compact")),
                Role::Button,
                "Add an AI",
            );
            metadata.value = Some(format!(
                "{} active session{}",
                active_session_count(&providers),
                if active_session_count(&providers) == 1 {
                    ""
                } else {
                    "s"
                }
            ));
            ui.pilot_track(&add, metadata);
            if add.clicked() {
                intents.push(ChatWindowIntent::SetOverlay(Some(
                    DomainOverlay::ProviderCatalog,
                )));
            }

            self.people_and_content(ui, false, intents);

            let everything = cl::tip(
                ui.pilot_button(PilotId::new("chat.sidebar.picker"), "•••"),
                "Show the whole list: every AI and its chats",
            );
            if everything.clicked() {
                intents.push(ChatWindowIntent::SetOverlay(Some(DomainOverlay::Picker)));
            }
        });
    }

    /// One AI in the narrow rail: its mark, ringed while its chat is open,
    /// with how many of its chats are working. A click opens its chats
    /// beside it.
    fn narrow_ai(
        &self,
        ui: &mut egui::Ui,
        provider: &ProviderView,
        current: Option<ProviderId>,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        let descriptor = provider.registration.manifest.descriptor;
        let id = descriptor.id;
        let chats = self.rail_chats(provider);
        let working = running(&chats);
        let selected = current == Some(id) && !self.general_open;
        let mark = ui
            .scope(|ui| provider_mark(ui, descriptor.accent))
            .response
            .interact(Sense::click());
        if selected {
            ui.painter().circle_stroke(
                mark.rect.center(),
                mark.rect.width() * 0.5,
                egui::Stroke::new(1.5, Tone::Cyan.color()),
            );
        }
        if working > 0 {
            ui.painter().circle_filled(
                mark.rect.right_top() + egui::vec2(-4.0, 4.0),
                4.0,
                Tone::Cyan.color(),
            );
        }
        let status = provider_status(&provider.registration);
        let working_words = if working > 0 {
            format!(" · {working} working")
        } else {
            String::new()
        };
        let mark = cl::tip(
            mark,
            &format!("{} — {status}{working_words}", descriptor.label),
        );
        let mut metadata = NodeMetadata::new(
            AI_ROW_ID
                .child(&PilotKey::new(id.0))
                .child(&PilotKey::new("narrow")),
            Role::Button,
            descriptor.label,
        );
        metadata.value = Some(status);
        metadata.selected = Some(selected);
        ui.pilot_track(&mark, metadata);
        let unfolded = unfold_chats(chats, &self.rail.find, self.rail.shows_all(id));
        egui::Popup::menu(&mark)
            .id(egui::Id::unique(("chat.rail.flyout", id.0)))
            .align(egui::RectAlign::RIGHT_START)
            .width(260.0)
            .show(|ui| {
                ui.label(
                    RichText::new(descriptor.label)
                        .strong()
                        .color(cl::ink::STRONG),
                );
                egui::ScrollArea::vertical()
                    .id_salt(("chat.rail.flyout.scroll", id.0))
                    .max_height(360.0)
                    .show(ui, |ui| self.ai_chats(ui, provider, &unfolded, intents));
                let new_chat = cl::tip(
                    sidebar_destination_button(ui, "+  New chat", true),
                    &format!("Start a new chat with {}", descriptor.label),
                );
                ui.pilot_track(
                    &new_chat,
                    NodeMetadata::new(
                        NEW_CHAT_ID.child(&PilotKey::new(id.0)),
                        Role::Button,
                        format!("New chat with {}", descriptor.label),
                    ),
                );
                if new_chat.clicked() {
                    intents.push(ChatWindowIntent::OpenNewChat(Some(id)));
                }
            });
    }
}

impl ChatWindow {
    /// People or Content over the chat (CS1): today's views, unchanged, in
    /// a window. People keeps the selected conversation's draft, which the
    /// Social tab's composer used to hold.
    pub(super) fn domain_overlay(&self, ui: &mut egui::Ui, intents: &mut Vec<ChatWindowIntent>) {
        let overlay = self.overlay.clone();
        let (title, id) = match overlay {
            Some(DomainOverlay::People) => ("People", PEOPLE_ID),
            Some(DomainOverlay::Content) => ("Content", CONTENT_ICON_ID),
            _ => return,
        };
        let fluid = cl::Fluid::of(ui.max_rect());
        let size = egui::vec2(
            (ui.max_rect().width() * 0.86).max(fluid.panel_width() * 2.0),
            ui.max_rect().height() * 0.82,
        );
        egui::Window::new(title)
            .id(egui::Id::unique(id.as_str()))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_size(size)
            .title_bar(false)
            .collapsible(false)
            .frame(
                egui::Frame::new()
                    .fill(super::chat::panel::RAISED)
                    .stroke(egui::Stroke::new(1.0, Tone::Cyan.color()))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ui.ctx(), |ui| {
                // Its own header, so the one way to close it has a name an
                // agent and a screen reader can find.
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).strong().color(cl::ink::STRONG));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close = cl::tip(
                            icon_word_button(ui, "close", "Close", true, false),
                            &format!("Close {title} and go back to your chat"),
                        );
                        ui.pilot_track(
                            &close,
                            NodeMetadata::new(
                                id.child(&PilotKey::new("close")),
                                Role::Button,
                                format!("Close {title}"),
                            ),
                        );
                        if close.clicked() {
                            intents.push(ChatWindowIntent::SetOverlay(None));
                        }
                    });
                });
                ui.separator();
                let height = ui.available_height();
                let left = (ui.available_width() * 0.32).clamp(220.0, 320.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(left, height),
                        Layout::top_down(Align::Min),
                        |ui| match overlay {
                            Some(DomainOverlay::People) => self.social_sidebar(ui, intents),
                            _ => self.content_sidebar(ui, intents),
                        },
                    );
                    ui.separator();
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), height),
                        Layout::top_down(Align::Min),
                        |ui| match overlay {
                            Some(DomainOverlay::People) => {
                                self.social_conversation(ui);
                                self.social_draft(ui, intents);
                            }
                            _ => self.content_board(ui),
                        },
                    );
                });
            });
    }

    /// The selected conversation's draft, kept as it is typed.
    fn social_draft(&self, ui: &mut egui::Ui, intents: &mut Vec<ChatWindowIntent>) {
        let Some(thread) = self.social.selected() else {
            return;
        };
        let mut draft = self
            .social
            .draft(&thread.id)
            .map(str::to_owned)
            .unwrap_or_default();
        let response = ui.add(
            TextEdit::multiline(&mut draft)
                .hint_text("Write a message")
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        let response = cl::tip(
            response,
            "Your draft for this conversation, kept as you type",
        );
        ui.pilot_track(
            &response,
            NodeMetadata::new(
                PEOPLE_ID.child(&PilotKey::new("draft")),
                Role::TextInput,
                "Message draft",
            ),
        );
        if response.changed() {
            intents.push(ChatWindowIntent::UpdateSocialDraft {
                conversation: thread.id.clone(),
                value: draft,
            });
        }
        // Sending waits on a connected transport; the button says why.
        let reason = self.social.transport().reason();
        let send = cl::tip(ui.add_enabled(false, egui::Button::new("Send")), reason);
        let mut metadata = NodeMetadata::new(
            PEOPLE_ID.child(&PilotKey::new("send")),
            Role::Button,
            "Send message",
        );
        metadata.description = Some(reason.to_owned());
        ui.pilot_track(&send, metadata);
    }
}

/// An AI's row: its mark, name and state, how many of its chats are
/// working, and whether it is unfolded.
fn ai_row(
    ui: &mut egui::Ui,
    provider: &ProviderView,
    open: bool,
    working: usize,
    selected: bool,
) -> egui::Response {
    let descriptor = provider.registration.manifest.descriptor;
    let frame = egui::Frame::new()
        .fill(if selected {
            super::chat::rail::SELECTED
        } else {
            egui::Color32::TRANSPARENT
        })
        .stroke(egui::Stroke::new(
            1.0,
            if selected {
                super::chat::rail::SELECTED_EDGE
            } else {
                egui::Color32::TRANSPARENT
            },
        ))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(7, 5));
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                provider_mark(ui, descriptor.accent);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(
                        RichText::new(descriptor.label)
                            .small()
                            .strong()
                            .color(cl::ink::STRONG),
                    );
                    ui.horizontal(|ui| {
                        status_dot(
                            ui,
                            activation_color(
                                &provider.registration.activation,
                                provider_tone(descriptor.accent),
                            ),
                        );
                        ui.label(
                            RichText::new(provider_status(&provider.registration))
                                .small()
                                .color(cl::ink::MUTED),
                        );
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // The registry's chevrons: a font glyph would draw as a box.
                    let size = egui::Vec2::splat(ui.text_style_height(&egui::TextStyle::Small));
                    let (slot, _) = ui.allocate_exact_size(size, Sense::hover());
                    cl::draw_icon(
                        ui.painter(),
                        if open { "group-open" } else { "group-closed" },
                        slot,
                        cl::ink::MUTED,
                    );
                    if working > 0 {
                        ui.label(
                            RichText::new(format!("{working} working"))
                                .monospace()
                                .small()
                                .color(Tone::Cyan.color()),
                        );
                    }
                });
            });
        })
        .response
        .interact(Sense::click())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: u64, title: &str, workspace: &str, recency: u64) -> RailChat {
        RailChat {
            key: ChatKey::Live(ChatSessionId(id)),
            title: title.to_owned(),
            workspace: workspace.to_owned(),
            state: Some(SessionState::Idle),
            recency,
        }
    }

    fn titles(unfolded: &Unfolded) -> Vec<(String, Vec<String>)> {
        unfolded
            .groups
            .iter()
            .map(|group| {
                (
                    group.heading.clone(),
                    group.chats.iter().map(|chat| chat.title.clone()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn a_project_reads_as_its_folder_name() {
        assert_eq!(project_name("C:/fixture/devpulse"), "devpulse");
        assert_eq!(project_name("D:\\projects\\site\\"), "site");
        assert_eq!(project_name("DevPULSE"), "DevPULSE");
        let unfolded = unfold_chats(
            vec![
                chat(1, "a", "C:/work/devpulse", 2),
                chat(2, "b", "D:/old/devpulse", 1),
            ],
            "",
            false,
        );
        assert_eq!(unfolded.groups.len(), 2, "same name, different folders");
        assert!(unfolded
            .groups
            .iter()
            .all(|group| group.heading == "devpulse"));
    }

    #[test]
    fn general_comes_first_then_projects_each_newest_first() {
        let unfolded = unfold_chats(
            vec![
                chat(1, "old dpl", "DevPULSE", 1),
                chat(2, "loose idea", "", 5),
                chat(3, "new dpl", "DevPULSE", 9),
                chat(4, "site", "Acme", 7),
            ],
            "",
            false,
        );
        assert_eq!(
            titles(&unfolded),
            [
                ("General".to_owned(), vec!["loose idea".to_owned()]),
                ("Acme".to_owned(), vec!["site".to_owned()]),
                (
                    "DevPULSE".to_owned(),
                    vec!["new dpl".to_owned(), "old dpl".to_owned()]
                ),
            ]
        );
        assert_eq!(unfolded.hidden, 0);
    }

    #[test]
    fn the_newest_five_show_until_show_all() {
        let chats: Vec<RailChat> = (0..8)
            .map(|n| chat(n, &format!("chat {n}"), "DevPULSE", n))
            .collect();
        let capped = unfold_chats(chats.clone(), "", false);
        let shown: Vec<_> = capped.groups[0].chats.iter().map(|c| c.recency).collect();
        assert_eq!(shown, [7, 6, 5, 4, 3], "the newest, whatever the project");
        assert_eq!(capped.hidden, 3);
        let all = unfold_chats(chats, "", true);
        assert_eq!(all.groups[0].chats.len(), 8);
        assert_eq!(all.hidden, 0);
    }

    #[test]
    fn find_keeps_the_chats_whose_title_matches() {
        let unfolded = unfold_chats(
            vec![
                chat(1, "Choice poll redesign", "DevPULSE", 1),
                chat(2, "Rail fix", "DevPULSE", 2),
            ],
            "  POLL ",
            false,
        );
        assert_eq!(
            titles(&unfolded),
            [(
                "DevPULSE".to_owned(),
                vec!["Choice poll redesign".to_owned()]
            )]
        );
    }

    #[test]
    fn running_counts_only_working_chats() {
        let mut busy = chat(1, "a", "", 1);
        busy.state = Some(SessionState::Running);
        let mut saved = chat(2, "b", "", 0);
        saved.state = None;
        assert_eq!(running(&[busy, chat(3, "c", "", 2), saved]), 1);
    }

    #[test]
    fn several_ais_stay_open_and_the_open_chats_ai_always_is() {
        let codex = ProviderId("codex");
        let claude = ProviderId("claude");
        let mut state = RailState::default();
        assert!(!state.is_open(codex, None));
        state.toggle(codex, None);
        state.toggle(claude, None);
        assert!(state.is_open(codex, None) && state.is_open(claude, None));
        state.toggle(claude, None);
        assert!(!state.is_open(claude, None), "a second tap closes it");
        assert!(
            state.is_open(claude, Some(claude)),
            "the open chat's AI is open"
        );
        state.toggle(codex, Some(codex));
        assert!(
            state.is_open(codex, None),
            "closing the open chat's AI is refused, and it stays open after"
        );
        assert!(!state.shows_all(codex));
        state.show_all(codex);
        assert!(state.shows_all(codex));
    }
}
