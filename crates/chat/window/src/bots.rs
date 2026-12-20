//! Saved bots in the chat (plan `backend-postgres` §3.5): the list New chat
//! chooses from, and the bot card that makes and edits one. A bot starts
//! from an example (a built-in role) or from nothing, runs on the AI the
//! operator picks, and is tied to a kind of work and its tasks. The window
//! only asks; the host saves through the backend and answers through
//! [`ChatWindow::replace_bots`], [`ChatWindow::bot_saved`] and the rest.

use super::*;
use dpl_ai_core::bots::{Bot, BotDraft};
use dpl_workflows::taxonomy::{Boundary, Task};

pub const BOT_CARD_ID: PilotId = PilotId::new("chat.bot");
const BOT_SAVE_ID: PilotId = PilotId::new("chat.bot.save");
const BOT_CANCEL_ID: PilotId = PilotId::new("chat.bot.cancel");
const BOT_DELETE_ID: PilotId = PilotId::new("chat.bot.delete");
const BOT_DELETE_YES_ID: PilotId = PilotId::new("chat.bot.delete.yes");
const BOT_NAME_ID: PilotId = PilotId::new("chat.bot.name");
const BOT_INSTRUCTIONS_ID: PilotId = PilotId::new("chat.bot.instructions");
const BOT_EXAMPLE_ID: PilotId = PilotId::new("chat.bot.example");
const BOT_PROVIDER_ID: PilotId = PilotId::new("chat.bot.provider");
const BOT_BOUNDARY_ID: PilotId = PilotId::new("chat.bot.boundary");
const BOT_TASK_ID: PilotId = PilotId::new("chat.bot.task");
const BOT_NEW_TASK_ID: PilotId = PilotId::new("chat.bot.new-task");
const BOT_ADD_TASK_ID: PilotId = PilotId::new("chat.bot.add-task");

/// Where the operator's bots stand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum BotsState {
    /// Not asked for yet: New chat asks the first time it opens.
    #[default]
    NotLoaded,
    Loading,
    Ready,
    /// The backend could not be reached; the reason, in its words.
    Unavailable(String),
}

#[derive(Debug, Clone, Default)]
pub(super) struct BotsUi {
    pub(super) state: BotsState,
    pub(super) bots: Vec<Bot>,
    pub(super) taxonomy: Vec<Boundary>,
    pub(super) editor: Option<BotEditor>,
}

/// The bot card's state: a new bot (`id` is `None`) or an edit.
#[derive(Debug, Clone, Default)]
pub(super) struct BotEditor {
    pub(super) id: Option<String>,
    pub(super) draft: BotDraft,
    new_task: String,
    pub(super) message: String,
    pub(super) saving: bool,
    confirm_delete: bool,
}

/// A role's whole text as a bot's instructions: what it does, its method,
/// what it must not do and what it hands back. The operator edits from here.
pub(super) fn role_instructions(role: &dpl_chat_core::rooms::RoleCard) -> String {
    format!(
        "{}\n\nMethod:\n- {}\n\nDo not: {}\n\nExpected output: {}",
        role.instructions,
        role.method.steps.join("\n- "),
        role.must_not.join("; "),
        role.output_fields().join(", ")
    )
}

/// A chat's first message when a bot is chosen.
pub(super) fn bot_starter(bot: &Bot, task: &str) -> String {
    format!(
        "Bot: {}\n{}\n\nTask:\n{}",
        bot.draft.name,
        bot.draft.instructions,
        task.trim()
    )
}

impl ChatWindow {
    /// The host's answer to `LoadBots`: every bot and the taxonomy.
    pub fn replace_bots(&mut self, bots: Vec<Bot>, taxonomy: Vec<Boundary>) {
        self.bots.bots = bots;
        self.bots.taxonomy = taxonomy;
        self.bots.state = BotsState::Ready;
        if let Some(id) = self.new_chat.bot.clone() {
            if !self.bots.bots.iter().any(|bot| bot.id == id) {
                self.new_chat.bot = None;
            }
        }
    }

    /// The backend could not be reached; New chat says why and offers Try
    /// again.
    pub fn bots_unavailable(&mut self, reason: &str) {
        self.bots.state = BotsState::Unavailable(reason.to_owned());
        if let Some(editor) = self.bots.editor.as_mut() {
            editor.saving = false;
            editor.message = reason.to_owned();
        }
    }

    /// A bot was saved: the card closes and New chat chooses it.
    pub fn bot_saved(&mut self, bot: Bot) {
        if let Some(existing) = self.bots.bots.iter_mut().find(|known| known.id == bot.id) {
            *existing = bot.clone();
        } else {
            self.bots.bots.push(bot.clone());
        }
        self.bots.editor = None;
        self.choose_bot(Some(&bot.id));
    }

    /// A bot was deleted.
    pub fn bot_deleted(&mut self, id: &str) {
        self.bots.bots.retain(|bot| bot.id != id);
        self.bots.editor = None;
        if self.new_chat.bot.as_deref() == Some(id) {
            self.new_chat.bot = None;
        }
    }

    /// Saving, deleting or adding a task failed; the card says why.
    pub fn bot_failed(&mut self, reason: &str) {
        if let Some(editor) = self.bots.editor.as_mut() {
            editor.saving = false;
            editor.message = reason.to_owned();
        }
    }

    /// A task the operator added: it joins its boundary and the bot being
    /// edited.
    pub fn task_added(&mut self, boundary_id: &str, task: Task) {
        if let Some(boundary) = self.bots.taxonomy.iter_mut().find(|b| b.id == boundary_id) {
            if !boundary.tasks.iter().any(|known| known.id == task.id) {
                boundary.tasks.push(task.clone());
            }
        }
        if let Some(editor) = self.bots.editor.as_mut() {
            if editor.draft.boundary == boundary_id && !editor.draft.tasks.contains(&task.id) {
                editor.draft.tasks.push(task.id);
            }
            editor.new_task.clear();
            editor.message.clear();
        }
    }

    pub fn saved_bots(&self) -> &[Bot] {
        &self.bots.bots
    }

    /// New chat's choice: a bot, or the everyday assistant (`None`). A bot
    /// also chooses its AI.
    pub(super) fn choose_bot(&mut self, id: Option<&str>) {
        self.new_chat.bot = id.map(str::to_owned);
        let provider = id
            .and_then(|id| self.bots.bots.iter().find(|bot| bot.id == id))
            .map(|bot| bot.draft.provider.clone());
        if let Some(provider) = provider {
            if let Some(view) = self
                .runtime
                .provider_views()
                .into_iter()
                .find(|view| view.registration.manifest.descriptor.id.0 == provider)
            {
                self.new_chat.provider = Some(view.registration.manifest.descriptor.id);
            }
        }
    }

    pub(super) fn chosen_bot(&self) -> Option<&Bot> {
        let id = self.new_chat.bot.as_deref()?;
        self.bots.bots.iter().find(|bot| bot.id == id)
    }

    /// Opens the bot card: a new bot, or one to edit.
    pub(super) fn open_bot_editor(&mut self, bot: Option<&Bot>) {
        let draft = match bot {
            Some(bot) => bot.draft.clone(),
            None => BotDraft {
                provider: self
                    .new_chat
                    .provider
                    .map(|id| id.0.to_owned())
                    .unwrap_or_default(),
                boundary: self
                    .bots
                    .taxonomy
                    .first()
                    .map(|b| b.id.clone())
                    .unwrap_or_default(),
                ..BotDraft::default()
            },
        };
        self.bots.editor = Some(BotEditor {
            id: bot.map(|bot| bot.id.clone()),
            draft,
            ..BotEditor::default()
        });
    }

    /// The provider's label, for a bot's line in New chat.
    pub(super) fn provider_label(&self, provider: &str) -> String {
        self.runtime
            .provider_views()
            .iter()
            .find(|view| view.registration.manifest.descriptor.id.0 == provider)
            .map_or_else(
                || provider.to_owned(),
                |view| view.registration.manifest.descriptor.label.to_owned(),
            )
    }

    /// The bot's kind of work, for its line in New chat.
    pub(super) fn boundary_name(&self, boundary: &str) -> Option<&str> {
        self.bots
            .taxonomy
            .iter()
            .find(|b| b.id == boundary)
            .map(|b| b.name.as_str())
    }

    /// The bot card. It asks the host to save, delete or add a task; it
    /// never saves anything itself.
    pub(super) fn bot_card(&mut self, ui: &mut egui::Ui, intents: &mut Vec<ChatWindowIntent>) {
        let Some(mut editor) = self.bots.editor.take() else {
            return;
        };
        let fluid = cl::Fluid::of(ui.max_rect());
        let views = self.runtime.provider_views();
        let roles = self.room_library.roles.clone();
        let taxonomy = self.bots.taxonomy.clone();
        let title = if editor.id.is_some() {
            "Edit bot"
        } else {
            "New bot"
        };
        // Sized from the chat window, as New chat is, so every field fits.
        let scroll_height =
            (ui.max_rect().height() * 0.85 - fluid.tap_min() * 2.0 - 100.0).max(160.0);
        let mut open = true;
        let mut close = false;
        egui::Window::new(title)
            .id(egui::Id::unique(BOT_CARD_ID.as_str()))
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width((fluid.panel_width() * 1.6).min(ui.max_rect().width() * 0.85))
            .default_height(ui.max_rect().height() * 0.82)
            .max_height(ui.max_rect().height() * 0.9)
            .show(ui.ctx(), |ui| {
                egui::ScrollArea::vertical()
                    .max_height(scroll_height)
                    .show(ui, |ui| {
                        ui.add_enabled_ui(!editor.saving, |ui| {
                            editor_fields(ui, &mut editor, &views, &roles, &taxonomy, intents);
                        });
                    });
                ui.separator();
                if !editor.message.is_empty() {
                    let line = ui.label(
                        RichText::new(&editor.message)
                            .small()
                            .color(Tone::Amber.color()),
                    );
                    ui.pilot_track(
                        &line,
                        NodeMetadata::new(
                            BOT_CARD_ID.child(&PilotKey::new("message")),
                            Role::Alert,
                            &editor.message,
                        ),
                    );
                }
                ui.horizontal(|ui| {
                    let save = ui.add_enabled(
                        !editor.saving,
                        egui::Button::new(if editor.saving {
                            "Saving…"
                        } else {
                            "Save bot"
                        })
                        .min_size(egui::vec2(0.0, fluid.tap_min())),
                    );
                    ui.pilot_track(
                        &save,
                        NodeMetadata::new(BOT_SAVE_ID, Role::Button, "Save bot"),
                    );
                    if cl::tip(save, "Keep this bot until you delete it").clicked() {
                        match editor.draft.validate() {
                            Ok(()) => {
                                editor.saving = true;
                                editor.message.clear();
                                intents.push(ChatWindowIntent::SaveBot {
                                    id: editor.id.clone(),
                                    draft: editor.draft.tidy(),
                                });
                            }
                            Err(reason) => editor.message = reason,
                        }
                    }
                    let cancel = ui.add(
                        egui::Button::new("Cancel").min_size(egui::vec2(0.0, fluid.tap_min())),
                    );
                    ui.pilot_track(
                        &cancel,
                        NodeMetadata::new(BOT_CANCEL_ID, Role::Button, "Cancel"),
                    );
                    if cancel.clicked() {
                        close = true;
                    }
                    if let Some(id) = editor.id.clone() {
                        if editor.confirm_delete {
                            ui.label(
                                RichText::new("Delete this bot? Its chats stay.")
                                    .small()
                                    .color(Tone::Amber.color()),
                            );
                            let yes = ui.add(
                                egui::Button::new("Delete bot")
                                    .min_size(egui::vec2(0.0, fluid.tap_min())),
                            );
                            ui.pilot_track(
                                &yes,
                                NodeMetadata::new(BOT_DELETE_YES_ID, Role::Button, "Delete bot"),
                            );
                            if yes.clicked() {
                                editor.saving = true;
                                intents.push(ChatWindowIntent::DeleteBot(id));
                            }
                        } else {
                            let delete = ui.add(
                                egui::Button::new("Delete…")
                                    .min_size(egui::vec2(0.0, fluid.tap_min())),
                            );
                            ui.pilot_track(
                                &delete,
                                NodeMetadata::new(BOT_DELETE_ID, Role::Button, "Delete…"),
                            );
                            if cl::tip(delete, "Delete this bot; you are asked first").clicked() {
                                editor.confirm_delete = true;
                            }
                        }
                    }
                });
            });
        if open && !close {
            self.bots.editor = Some(editor);
        }
    }
}

/// The card's fields: Start from, name, AI, instructions, kind of work.
fn editor_fields(
    ui: &mut egui::Ui,
    editor: &mut BotEditor,
    views: &[ProviderView],
    roles: &[dpl_chat_core::rooms::RoleCard],
    taxonomy: &[Boundary],
    intents: &mut Vec<ChatWindowIntent>,
) {
    ui.label(RichText::new("Start from").strong());
    ui.horizontal_wrapped(|ui| {
        let custom = ui.selectable_label(editor.draft.example_role.is_none(), "Custom");
        ui.pilot_track(
            &custom,
            NodeMetadata::new(
                BOT_EXAMPLE_ID.child(&PilotKey::new("custom")),
                Role::Button,
                "Start from nothing",
            ),
        );
        if cl::tip(custom, "Write the instructions yourself").clicked() {
            editor.draft.example_role = None;
        }
        for role in roles {
            let chosen = editor.draft.example_role.as_deref() == Some(role.id.as_str());
            let example = cl::tip(ui.selectable_label(chosen, &role.name), &role.summary);
            ui.pilot_track(
                &example,
                NodeMetadata::new(
                    BOT_EXAMPLE_ID.child(&PilotKey::new(&role.id)),
                    Role::Button,
                    format!("Start from {}", role.name),
                ),
            );
            if example.clicked() && !chosen {
                let previous = editor
                    .draft
                    .example_role
                    .as_deref()
                    .and_then(|id| roles.iter().find(|r| r.id == id))
                    .map(|r| r.name.clone());
                if editor.draft.name.trim().is_empty()
                    || previous.as_deref() == Some(editor.draft.name.trim())
                {
                    editor.draft.name = role.name.clone();
                }
                editor.draft.instructions = role_instructions(role);
                editor.draft.example_role = Some(role.id.clone());
            }
        }
    });
    ui.add_space(cl::space::S2);
    ui.label(RichText::new("Name").strong());
    let name = ui.add(
        egui::TextEdit::singleline(&mut editor.draft.name).hint_text("What you will call this bot"),
    );
    ui.pilot_track(
        &name,
        NodeMetadata::new(BOT_NAME_ID, Role::TextInput, "Bot name"),
    );
    ui.add_space(cl::space::S2);
    ui.label(RichText::new("Runs on").strong());
    ui.horizontal_wrapped(|ui| {
        for view in views
            .iter()
            .filter(|view| view.registration.has_capability(Capability::StartSession))
        {
            let descriptor = view.registration.manifest.descriptor;
            let chosen = editor.draft.provider == descriptor.id.0;
            let status = if view.registration.activation.is_activated() {
                "ready"
            } else {
                "needs setup"
            };
            let choice = ui.selectable_label(chosen, format!("{}  ·  {status}", descriptor.label));
            ui.pilot_track(
                &choice,
                NodeMetadata::new(
                    BOT_PROVIDER_ID.child(&PilotKey::new(descriptor.id.0)),
                    Role::Button,
                    format!("Run on {}", descriptor.label),
                ),
            );
            if choice.clicked() {
                editor.draft.provider = descriptor.id.0.to_owned();
                editor.draft.profile = None;
            }
        }
    });
    ui.add_space(cl::space::S2);
    ui.label(RichText::new("Instructions").strong());
    let instructions = ui.add(
        egui::TextEdit::multiline(&mut editor.draft.instructions)
            .desired_rows(5)
            .desired_width(f32::INFINITY)
            .hint_text("How this bot works: what it does, how, and what it must not do."),
    );
    ui.pilot_track(
        &instructions,
        NodeMetadata::new(BOT_INSTRUCTIONS_ID, Role::TextInput, "Bot instructions"),
    );
    ui.add_space(cl::space::S2);
    ui.label(RichText::new("Kind of work").strong());
    if taxonomy.is_empty() {
        ui.label(
            RichText::new("Loading the kinds of work…")
                .small()
                .color(cl::ink::MUTED),
        );
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for boundary in taxonomy {
            let chosen = editor.draft.boundary == boundary.id;
            let choice = ui.selectable_label(chosen, &boundary.name);
            ui.pilot_track(
                &choice,
                NodeMetadata::new(
                    BOT_BOUNDARY_ID.child(&PilotKey::new(&boundary.slug)),
                    Role::Button,
                    format!("For {}", boundary.name),
                ),
            );
            if choice.clicked() && !chosen {
                editor.draft.boundary = boundary.id.clone();
                editor.draft.tasks.clear();
            }
        }
    });
    let Some(boundary) = taxonomy.iter().find(|b| b.id == editor.draft.boundary) else {
        return;
    };
    ui.label(
        RichText::new("Tasks it is for (any)")
            .small()
            .color(cl::ink::MUTED),
    );
    ui.horizontal_wrapped(|ui| {
        for task in &boundary.tasks {
            let chosen = editor.draft.tasks.contains(&task.id);
            let choice = ui.selectable_label(chosen, &task.name);
            ui.pilot_track(
                &choice,
                NodeMetadata::new(
                    BOT_TASK_ID.child(&PilotKey::new(&task.slug)),
                    Role::Button,
                    format!("Task {}", task.name),
                ),
            );
            if choice.clicked() {
                if chosen {
                    editor.draft.tasks.retain(|id| id != &task.id);
                } else {
                    editor.draft.tasks.push(task.id.clone());
                }
            }
        }
    });
    ui.horizontal(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(&mut editor.new_task)
                .hint_text("Add a task…")
                .desired_width(220.0),
        );
        ui.pilot_track(
            &field,
            NodeMetadata::new(BOT_NEW_TASK_ID, Role::TextInput, "New task name"),
        );
        let add = ui.add_enabled(
            !editor.new_task.trim().is_empty(),
            egui::Button::new("Add task"),
        );
        ui.pilot_track(
            &add,
            NodeMetadata::new(BOT_ADD_TASK_ID, Role::Button, "Add task"),
        );
        if cl::tip(add, "Add this task to the kind of work, kept for every bot").clicked() {
            intents.push(ChatWindowIntent::AddBotTask {
                boundary: boundary.id.clone(),
                name: editor.new_task.trim().to_owned(),
            });
        }
    });
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    /// A small taxonomy: Development, with Review and Testing.
    pub(crate) fn taxonomy() -> Vec<Boundary> {
        let task = |id: &str, name: &str| Task {
            id: id.into(),
            slug: id.trim_start_matches("t-").into(),
            name: name.into(),
            seeded: true,
        };
        vec![Boundary {
            id: "dev".into(),
            slug: "development".into(),
            name: "Development".into(),
            seeded: true,
            tasks: vec![task("t-review", "Review"), task("t-testing", "Testing")],
        }]
    }

    type State = (ChatWindow, Vec<HostIntent>);

    fn harness(window: ChatWindow) -> Harness<'static, State> {
        Harness::builder()
            .with_context_setup(dpl_coldlight::install_fonts)
            .with_size([1280.0, 860.0])
            .build_ui_state(
                |ui, state: &mut State| {
                    for intent in state.0.ui(ui) {
                        if let Ok(Some(host)) = state.0.apply(intent) {
                            state.1.push(host);
                        }
                    }
                },
                (window, Vec::new()),
            )
    }

    fn ready_window() -> ChatWindow {
        let mut window = super::super::tests::multi_provider_window();
        window.open_new_chat(None);
        window.replace_bots(Vec::new(), taxonomy());
        window
    }

    #[test]
    fn a_bot_is_made_from_an_example_saved_and_then_starts_the_chat() {
        let mut harness = harness(ready_window());
        harness.run_steps(3);
        let provider = harness.state().0.new_chat.provider.expect("a ready AI");
        harness.get_by_label("New bot").click();
        harness.run_steps(2);
        harness.get_by_label("Start from Skeptic").click();
        harness.run_steps(2);
        harness.get_by_label("Task Review").click();
        harness.run_steps(2);
        harness.get_by_label("Save bot").click();
        harness.run_steps(2);
        let Some(HostIntent::SaveBot { id: None, draft }) = harness.state().1.last().cloned()
        else {
            panic!("Save asks the host: {:?}", harness.state().1);
        };
        assert_eq!(draft.name, "Skeptic");
        assert_eq!(draft.example_role.as_deref(), Some("skeptic"));
        assert_eq!(draft.provider, provider.0);
        assert_eq!(draft.boundary, "dev");
        assert_eq!(draft.tasks, ["t-review"]);
        assert!(draft.instructions.contains("Method:"));
        assert!(harness
            .state()
            .0
            .bots
            .editor
            .as_ref()
            .is_some_and(|e| e.saving));

        harness.state_mut().0.bot_saved(Bot {
            id: "b1".into(),
            draft,
        });
        harness.run_steps(3);
        assert!(
            harness.state().0.bots.editor.is_none(),
            "saved, the card closes"
        );
        assert_eq!(
            harness.state().0.new_chat.bot.as_deref(),
            Some("b1"),
            "and New chat uses it"
        );
        harness.get_by_label("Create chat").click();
        harness.run_steps(2);
        let Some(HostIntent::CreateChat { starter, .. }) = harness.state().1.last().cloned() else {
            panic!("Create chat asks the host");
        };
        assert!(starter.starts_with("Bot: Skeptic\n"), "{starter}");
    }

    #[test]
    fn a_bot_without_instructions_is_not_sent_and_delete_asks_first() {
        let mut window = ready_window();
        window.open_bot_editor(None);
        let mut harness = harness(window);
        harness.run_steps(3);
        harness.get_by_label("Bot name").click();
        harness.run_steps(1);
        harness
            .state_mut()
            .0
            .bots
            .editor
            .as_mut()
            .expect("card")
            .draft
            .name = "Helper".into();
        harness.get_by_label("Save bot").click();
        harness.run_steps(2);
        assert!(
            harness.state().1.is_empty()
                || !matches!(harness.state().1.last(), Some(HostIntent::SaveBot { .. }))
        );
        assert_eq!(
            harness
                .state()
                .0
                .bots
                .editor
                .as_ref()
                .expect("card")
                .message,
            "Write the bot's instructions."
        );

        let saved = Bot {
            id: "b1".into(),
            draft: BotDraft {
                name: "Helper".into(),
                provider: "codex".into(),
                instructions: "Help.".into(),
                boundary: "dev".into(),
                ..BotDraft::default()
            },
        };
        harness.state_mut().0.bot_saved(saved.clone());
        harness.state_mut().0.open_bot_editor(Some(&saved));
        harness.run_steps(2);
        harness.get_by_label("Delete…").click();
        harness.run_steps(2);
        assert!(
            !harness
                .state()
                .1
                .iter()
                .any(|i| matches!(i, HostIntent::DeleteBot(_))),
            "asked first"
        );
        harness.get_by_label("Delete bot").click();
        harness.run_steps(2);
        assert_eq!(
            harness.state().1.last(),
            Some(&HostIntent::DeleteBot("b1".into()))
        );
        harness.state_mut().0.bot_deleted("b1");
        assert!(harness.state().0.saved_bots().is_empty());
        assert_eq!(harness.state().0.new_chat.bot, None);
    }

    #[test]
    fn unreachable_bots_say_why_and_try_again_asks_once_more() {
        let mut window = ready_window();
        window
            .bots_unavailable("Postgres on 127.0.0.1:57341, database devpulselabs did not answer");
        let mut harness = harness(window);
        harness.run_steps(3);
        assert!(harness
            .query_by_label("Postgres on 127.0.0.1:57341, database devpulselabs did not answer")
            .is_some());
        harness.get_by_label("Read your bots again").click();
        harness.run_steps(2);
        assert_eq!(harness.state().1.last(), Some(&HostIntent::LoadBots));
    }

    #[test]
    fn an_added_task_joins_its_kind_of_work_and_the_bot() {
        let mut window = ready_window();
        window.open_bot_editor(None);
        window.task_added(
            "dev",
            Task {
                id: "t-pairing".into(),
                slug: "pairing".into(),
                name: "Pairing".into(),
                seeded: false,
            },
        );
        assert_eq!(window.bots.taxonomy[0].tasks.len(), 3);
        assert_eq!(window.bots.editor.expect("card").draft.tasks, ["t-pairing"]);
    }
}
