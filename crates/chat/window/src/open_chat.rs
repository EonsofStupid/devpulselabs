//! The open-chat bar (CS1, chat program §4.8.5). The top of the window
//! names the chat that is open: its title, which a person renames in place;
//! the AI it talks to; its project; and its state. General's header lives
//! here too, so each fact shows once.

use super::rail::{project_name, state_tone, state_word, ChatKey};
use super::{
    activation_color, brand_mark, cl, provider_status, provider_tone, status_dot, status_dots,
    status_dots_width, text_width, ChatWindow, ChatWindowIntent, NodeMetadata, PilotId, PilotKey,
    Role, Tone, UiPilotExt, GENERAL_BACKING_ID, GENERAL_ID, STATUS_DOT_WIDTH,
};
use dpl_ai_core::provider::{ProviderAccent, ProviderId};
use dpl_chat_core::{ChatSessionId, SessionState};
use dpl_chat_runtime::MAX_TITLE_CHARS;
use egui::{Align, Color32, Layout, RichText, Sense, TextEdit, UiBuilder};

/// The open chat's title. A click renames a live chat.
pub const OPEN_CHAT_ID: PilotId = PilotId::new("chat.open");
/// The name field while a chat is being renamed.
pub const RENAME_ID: PilotId = PilotId::new("chat.open.rename");

/// The narrowest the title is ever squeezed to before the bar sheds more.
const TITLE_FLOOR: f32 = 48.0;

/// The AI a chat talks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OpenAi {
    pub(crate) id: ProviderId,
    pub(crate) label: &'static str,
    pub(crate) accent: ProviderAccent,
}

/// What the bar says about the open chat.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OpenChat {
    pub(crate) title: String,
    /// The AI it talks to; for General, the AI that powers it, if any.
    pub(crate) ai: Option<OpenAi>,
    /// The project folder; empty for a chat tied to no project.
    pub(crate) workspace: String,
    /// Its state in plain words, and the colour that carries it.
    pub(crate) state: String,
    pub(crate) tone: Color32,
    pub(crate) kind: OpenKind,
}

/// Which kind of chat is open; only a live chat can be renamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenKind {
    /// Clyffy's house session.
    General,
    /// A chat with an AI; a rename writes this session's title.
    Live(ProviderId, ChatSessionId),
    /// A transcript on this computer, opened to read.
    Saved,
    /// No chat started yet, or no AI to start one with.
    New,
}

impl OpenChat {
    /// The live chat a rename writes.
    pub(crate) fn renames(&self) -> Option<(ProviderId, ChatSessionId)> {
        match self.kind {
            OpenKind::Live(provider, session) => Some((provider, session)),
            _ => None,
        }
    }
}

/// A rename in progress, kept in egui's memory while the field is open.
#[derive(Debug, Clone)]
struct Renaming {
    target: (ProviderId, ChatSessionId),
    text: String,
}

impl ChatWindow {
    /// The chat the window has open, as the bar names it.
    pub(crate) fn open_chat(&self) -> OpenChat {
        let Some(provider) = self.runtime.selected_provider() else {
            return OpenChat {
                title: if self.general_open {
                    "General"
                } else {
                    "No chat yet"
                }
                .to_owned(),
                ai: None,
                workspace: String::new(),
                state: "add an AI to start".to_owned(),
                tone: Tone::Amber.color(),
                kind: if self.general_open {
                    OpenKind::General
                } else {
                    OpenKind::New
                },
            };
        };
        let descriptor = provider.registration.manifest.descriptor;
        let id = descriptor.id;
        let activation = &provider.registration.activation;
        let ai = OpenAi {
            id,
            label: descriptor.label,
            accent: descriptor.accent,
        };
        let session = provider
            .active_session
            .and_then(|active| provider.sessions.iter().find(|item| item.id == active));
        // A saved project chat stays readable while its AI is signed out;
        // otherwise a signed-out AI's state is what the operator must know.
        let reading_saved = session.is_some_and(|item| item.state == SessionState::ReadOnly);
        let (state, tone) = if !activation.is_activated() && !reading_saved {
            (
                provider_status(&provider.registration),
                activation_color(activation, provider_tone(descriptor.accent)),
            )
        } else {
            let state = session.map(|item| item.state);
            (state_word(state).to_owned(), state_tone(state))
        };

        if self.general_open {
            let backing = self.general_backing();
            let (state, tone) = match backing {
                Some(_) => (state, tone),
                None => ("no AI powers it yet".to_owned(), Tone::Amber.color()),
            };
            return OpenChat {
                title: "General".to_owned(),
                ai: backing.filter(|backing| *backing == id).map(|_| ai),
                workspace: String::new(),
                state,
                tone,
                kind: OpenKind::General,
            };
        }

        // A transcript on this machine the operator opened to read.
        if let Some((_, locator)) = self.history_focus.filter(|(focus, _)| *focus == id) {
            let saved = self
                .rail_chats(&provider)
                .into_iter()
                .find(|chat| chat.key == ChatKey::Saved(locator));
            return OpenChat {
                title: saved
                    .as_ref()
                    .map_or_else(|| "Saved chat".to_owned(), |chat| chat.title.clone()),
                ai: Some(ai),
                workspace: saved.map(|chat| chat.workspace).unwrap_or_default(),
                state: "saved on this computer".to_owned(),
                tone: cl::ink::MUTED,
                kind: OpenKind::Saved,
            };
        }

        match session {
            Some(session) => OpenChat {
                title: session.title.clone(),
                ai: Some(ai),
                workspace: session.workspace.clone(),
                state,
                tone,
                kind: OpenKind::Live(id, session.id),
            },
            None => OpenChat {
                title: "New chat".to_owned(),
                ai: Some(ai),
                workspace: String::new(),
                state,
                tone,
                kind: OpenKind::New,
            },
        }
    }

    /// The bar's left part, fitted into the room the window controls left:
    /// the mark, the chat's title, then its AI, project and state.
    ///
    /// When the room runs out the bar sheds in a fixed order: the project,
    /// then the AI's name (its dot stays), and only then does the title
    /// narrow, ending in "…". The mark and every empty stretch of the bar
    /// drag the window; a double-click maximizes it.
    pub(super) fn open_chat_bar(
        &self,
        ui: &mut egui::Ui,
        fluid: &cl::Fluid,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        let open = self.open_chat();
        let gap = fluid.sp_2();
        let spacing = ui.spacing().item_spacing.x;
        let title_font = egui::FontId::proportional(fluid.fs_body_lg());
        let small = egui::TextStyle::Small.resolve(ui.style());
        let brand = fluid.ctl_icon();
        let dots = status_dots_width(ui, fluid);
        let separator = text_width(ui, "·", small.clone()) + spacing * 2.0;

        let project = project_name(&open.workspace);
        let general = open.kind == OpenKind::General;
        let ai_label = if general {
            self.powered_by_text(&open)
        } else {
            open.ai.map(|ai| ai.label.to_owned()).unwrap_or_default()
        };
        let ai_dot = if open.ai.is_some() {
            STATUS_DOT_WIDTH + spacing
        } else {
            0.0
        };
        let ai_name = if ai_label.is_empty() {
            0.0
        } else {
            text_width(ui, &ai_label, small.clone()) + spacing
        };
        let project_width = if project.is_empty() {
            0.0
        } else {
            separator + text_width(ui, &project, small.clone())
        };
        let state_width = separator + text_width(ui, &open.state, small.clone());
        let title_width =
            text_width(ui, &open.title, title_font.clone()) + ui.spacing().button_padding.x * 2.0;

        let room = ui.available_width() - brand - spacing - gap * 2.0 - dots;
        let mut need = title_width + separator + ai_dot + ai_name + project_width + state_width;
        let show_project = project_width > 0.0 && need <= room;
        if !show_project {
            need -= project_width;
        }
        // General's picker is a control, so it never sheds; an AI's name
        // does, and its dot carries it as a tooltip.
        let show_ai_name = general || need <= room;
        if !show_ai_name {
            need -= ai_name;
        }
        let title_room = (room - (need - title_width)).clamp(TITLE_FLOOR, title_width);

        let mark = ui
            .scope(|ui| brand_mark(ui, brand))
            .response
            .interact(Sense::click_and_drag());
        drag_window(
            ui,
            cl::tip(mark, "Drag to move Chat. Double-click to maximize it."),
        );
        ui.add_space(gap);
        self.chat_title(ui, &open, title_font, title_room, intents);
        meta_separator(ui);
        if general {
            self.powered_by(ui, &open, &ai_label, intents);
        } else if let Some(ai) = open.ai {
            let dot = ui
                .scope(|ui| status_dot(ui, provider_tone(ai.accent).color()))
                .response
                .interact(Sense::hover());
            let _ = cl::tip(dot, &format!("This chat talks to {}", ai.label));
            if show_ai_name {
                ui.label(RichText::new(ai.label).small().color(cl::ink::BASE));
            }
        }
        if show_project {
            meta_separator(ui);
            let _ = cl::tip(
                ui.label(RichText::new(&project).small().color(Tone::Cyan.color())),
                &format!("This chat's project: {}", open.workspace),
            );
        }
        meta_separator(ui);
        let state = ui.label(RichText::new(&open.state).small().color(open.tone));
        let mut metadata = NodeMetadata::new(
            OPEN_CHAT_ID.child(&PilotKey::new("state")),
            Role::Status,
            "Chat state",
        );
        metadata.value = Some(open.state.clone());
        ui.pilot_track(&state, metadata);

        // The rest of the bar drags the window, short of the status dots.
        let rest = ui.available_rect_before_wrap();
        let handle = egui::Rect::from_min_max(
            rest.min,
            egui::pos2((rest.max.x - dots - gap).max(rest.min.x), rest.max.y),
        );
        let handle = ui.interact(
            handle,
            ui.scope_id().with("chat.open.drag"),
            Sense::click_and_drag(),
        );
        drag_window(ui, handle);
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(rest)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                let status = ui
                    .scope(|ui| status_dots(ui, fluid))
                    .response
                    .interact(Sense::hover());
                let _ = cl::tip(status, "Chat is available");
            },
        );
    }

    /// The title, or the field that renames it.
    fn chat_title(
        &self,
        ui: &mut egui::Ui,
        open: &OpenChat,
        font: egui::FontId,
        width: f32,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        let memory = egui::Id::unique(RENAME_ID.as_str());
        let field = memory.with("field");
        let renaming = ui
            .data(|data| data.get_temp::<Renaming>(memory))
            .filter(|renaming| Some(renaming.target) == open.renames());
        if let Some(mut renaming) = renaming {
            let response = ui.add(
                TextEdit::singleline(&mut renaming.text)
                    .id(field)
                    .font(font)
                    .char_limit(MAX_TITLE_CHARS)
                    .desired_width(width.max(TITLE_FLOOR * 3.0)),
            );
            let response = cl::tip(
                response,
                "Type a new name. Enter keeps it; Esc leaves the name as it was.",
            );
            let mut metadata = NodeMetadata::new(RENAME_ID, Role::TextInput, "Chat name");
            metadata.value = Some(renaming.text.clone());
            ui.pilot_track(&response, metadata);
            if response.lost_focus() {
                ui.data_mut(|data| data.remove::<Renaming>(memory));
                let escaped = ui.input(|input| input.key_pressed(egui::Key::Escape));
                let title = renaming.text.trim();
                if !escaped && !title.is_empty() && title != open.title {
                    let (provider, session) = renaming.target;
                    intents.push(ChatWindowIntent::RenameChat {
                        provider,
                        session,
                        title: title.to_owned(),
                    });
                }
            } else {
                if !response.has_focus() {
                    // The field opens with the whole name selected, so
                    // typing replaces it.
                    response.request_focus();
                    if let Some(mut state) = TextEdit::load_state(ui.ctx(), field) {
                        let end = egui::text::CCursor::new(renaming.text.chars().count());
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                end,
                            )));
                        state.store(ui.ctx(), field);
                    }
                }
                ui.data_mut(|data| data.insert_temp(memory, renaming));
            }
            return;
        }

        let renamable = open.renames().is_some();
        let label = egui::Label::new(
            RichText::new(&open.title)
                .font(font)
                .strong()
                .color(cl::ink::STRONG),
        )
        .truncate()
        .sense(if renamable {
            Sense::click()
        } else {
            Sense::hover()
        });
        let response = ui
            .allocate_ui_with_layout(
                egui::vec2(width, ui.available_height()),
                Layout::left_to_right(Align::Center),
                |ui| ui.add(label),
            )
            .inner;
        let tip = match open.kind {
            OpenKind::General => "Your chat with Clyffy, DevPULSE's own AI",
            OpenKind::Live(..) => "Click to rename this chat",
            OpenKind::Saved => {
                "A chat saved on this computer. Its name comes from the AI's own files."
            }
            OpenKind::New => "A new chat. It takes a name once it starts.",
        };
        let response = cl::tip(response, tip);
        let mut metadata = NodeMetadata::new(
            OPEN_CHAT_ID,
            if renamable {
                Role::Button
            } else {
                Role::Heading
            },
            if renamable {
                format!("Rename {}", open.title)
            } else {
                open.title.clone()
            },
        );
        metadata.value = Some(open.title.clone());
        metadata.description = Some(open.state.clone());
        ui.pilot_track(&response, metadata);
        if let (true, Some(target)) = (response.clicked(), open.renames()) {
            ui.data_mut(|data| {
                data.insert_temp(
                    memory,
                    Renaming {
                        target,
                        text: open.title.clone(),
                    },
                );
            });
            ui.ctx().request_repaint();
        }
    }

    fn powered_by_text(&self, open: &OpenChat) -> String {
        match open.ai {
            Some(ai) => format!("powered by {}", ai.label),
            None => "choose the AI that powers it".to_owned(),
        }
    }

    /// General's one control: which signed-in AI it speaks through. The
    /// host saves the choice in chat settings.
    fn powered_by(
        &self,
        ui: &mut egui::Ui,
        open: &OpenChat,
        text: &str,
        intents: &mut Vec<ChatWindowIntent>,
    ) {
        if let Some(ai) = open.ai {
            status_dot(ui, provider_tone(ai.accent).color());
        }
        let signed_in = self.signed_in_ais();
        let backing = open.ai.map(|ai| ai.id);
        let menu = ui.menu_button(
            RichText::new(text).small().color(if backing.is_some() {
                cl::ink::BASE
            } else {
                Tone::Amber.color()
            }),
            |ui| {
                if signed_in.is_empty() {
                    ui.label(
                        RichText::new("No AI is signed in yet. Add one from the rail first.")
                            .small()
                            .color(Tone::Amber.color()),
                    );
                }
                for (id, label, _) in signed_in {
                    let chosen = backing == Some(id);
                    let choice = cl::tip(
                        ui.radio(chosen, label),
                        &format!("Power General with {label}. DevPULSE remembers your choice."),
                    );
                    let mut metadata = NodeMetadata::new(
                        GENERAL_BACKING_ID.child(&PilotKey::new(id.0)),
                        Role::Radio,
                        format!("Power General with {label}"),
                    );
                    metadata.checked = Some(chosen);
                    metadata.selected = Some(chosen);
                    metadata.value =
                        Some(if chosen { "selected" } else { "not selected" }.to_owned());
                    ui.pilot_track(&choice, metadata);
                    if choice.clicked() {
                        if !chosen {
                            intents.push(ChatWindowIntent::AssignGeneralBacking(id));
                        }
                        ui.close();
                    }
                }
            },
        );
        let response = cl::tip(
            menu.response,
            "Choose which signed-in AI General speaks through",
        );
        let mut metadata =
            NodeMetadata::new(GENERAL_ID, Role::Button, "Choose what powers General");
        metadata.value = Some(
            backing
                .map(|id| id.0.to_owned())
                .unwrap_or_else(|| "no backing yet".to_owned()),
        );
        metadata.description =
            Some("Clyffy's house session, powered by the signed-in AI you choose.".to_owned());
        ui.pilot_track(&response, metadata);
    }
}

/// A quiet dot between two facts.
fn meta_separator(ui: &mut egui::Ui) {
    ui.label(RichText::new("·").small().color(cl::ink::SUBTLE));
}

/// A drag moves the window; a double-click maximizes or restores it.
fn drag_window(ui: &egui::Ui, response: egui::Response) {
    if response.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if response.double_clicked() {
        let maximized = ui
            .ctx()
            .input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
}
