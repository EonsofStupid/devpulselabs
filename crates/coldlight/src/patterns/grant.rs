//! The approval card (plan `ai-drives-the-app` §4.1): the shared surface of
//! the approval and scoped-grant primitive (`dpl-grant`). The question and
//! its choices sit on the left, the example on the right, and the
//! operator's answer below; a permission offers its scopes as buttons. A
//! choices round lists its questions with their options (a ring for one
//! pick, a box for several, and "Other"), and shows the option in focus on
//! the right (plan `ai-folder` §4.5c). The buttons are laid out first, so
//! no amount of text pushes them out of the window.
//!
//! One painter for every place an AI asks the operator: the coding AIs'
//! card window (`dpl-dev-fold`), and the app's own surfaces as they move
//! onto the primitive. It paints a [`FoldRound`] and hands back what the
//! operator did; the caller turns that into a step and keeps the round.

use crate::{ink, surface, tip, Fluid, Tone, TraitState};
use dpl_grant::fold::{ChoicePick, ChoiceQuestion, FoldKind, FoldRound, FoldStage, PictureNote};
use dpl_grant::Scope;
use egui::{Align, Layout, RichText, TextEdit, UiBuilder};

/// What the operator did this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldAction {
    /// Send the choice, the edited text and the note back to the AI.
    Send,
    /// Approve the text shown: the example as it stands, or the folded
    /// version. For a permission, this allows it, within the scope chosen
    /// when the round offers scopes.
    Approve(Option<Scope>),
    /// Approve the operator's own edits as final: their choice, edited text
    /// and note become the approved answer, with no folding round.
    ApproveEdited,
    /// Say no. For a permission, this denies it.
    Reject,
    /// Send a choices round's picks as the final answer.
    Choose,
}

/// The operator's unsent answer: the card's own state between frames.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldDraft {
    pub choice: Option<usize>,
    pub text: String,
    pub note: String,
    /// A choices round's picks, one per question.
    pub picks: Vec<ChoicePick>,
    /// The notes pinned on the round's pictures (R326), painted by
    /// `patterns::pictures`.
    pub notes: Vec<PictureNote>,
    /// The option whose preview shows: (question, option).
    focus: Option<(usize, usize)>,
    /// The folded version is being edited again.
    editing: bool,
    /// How many steps of the round this draft has seen.
    seen: usize,
}

impl FoldDraft {
    pub fn new(round: &FoldRound) -> Self {
        Self {
            choice: None,
            text: round.current_text().to_owned(),
            note: String::new(),
            picks: vec![ChoicePick::default(); round.questions().len()],
            notes: Vec::new(),
            focus: None,
            editing: false,
            seen: round.steps().len(),
        }
    }

    /// Follows the round: when a step arrives (the AI's folded version),
    /// the draft starts again from the text now in front of the operator.
    pub fn follow(&mut self, round: &FoldRound) {
        if round.steps().len() != self.seen {
            *self = Self::new(round);
        }
    }

    /// Whether every question of a choices round has an answer.
    pub fn answered(&self) -> bool {
        !self.picks.is_empty() && self.picks.iter().all(ChoicePick::is_answered)
    }

    /// Whether there is anything to send beyond the text as shown: a
    /// pinned note counts.
    pub fn changed(&self, round: &FoldRound) -> bool {
        self.text != round.current_text()
            || self.choice.is_some()
            || !self.note.trim().is_empty()
            || !self.notes.is_empty()
    }
}

fn badge(kind: FoldKind) -> (&'static str, Tone) {
    match kind {
        FoldKind::Question => ("QUESTION", Tone::Cyan),
        FoldKind::Requirement => ("REQUIREMENT", Tone::Violet),
        FoldKind::Permission => ("PERMISSION", Tone::Amber),
        FoldKind::Choices => ("QUESTION", Tone::Cyan),
    }
}

/// The asking AI's name, as the operator reads it.
pub fn host_name(host: &str) -> &str {
    match host {
        "claude" => "Claude",
        "cursor" => "Cursor",
        other => other,
    }
}

/// Paints one round. Returns what the operator did, if anything.
pub fn fold_card(
    ui: &mut egui::Ui,
    round: &FoldRound,
    draft: &mut FoldDraft,
) -> Option<FoldAction> {
    draft.follow(round);
    let fluid = Fluid::of(ui.max_rect());
    let stage = round.stage();
    let (label, tone) = badge(round.kind);
    let who = host_name(&round.host);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .monospace()
                .size(fluid.fs_eyebrow())
                .color(tone.color()),
        );
        ui.label(
            RichText::new(format!("asked by {who}"))
                .size(fluid.fs_eyebrow())
                .color(ink::MUTED),
        );
    });
    ui.add_space(fluid.sp_2());

    if stage.is_done() {
        let (text, tone) = match stage {
            FoldStage::Approved if round.kind == FoldKind::Permission => ("Allowed.", Tone::Lime),
            FoldStage::Approved if round.kind == FoldKind::Choices => ("Answered.", Tone::Lime),
            FoldStage::Approved => ("Approved.", Tone::Lime),
            FoldStage::Rejected if round.kind == FoldKind::Permission => ("Denied.", Tone::Coral),
            FoldStage::Rejected => ("Declined.", Tone::Coral),
            _ => ("Closed without an answer.", Tone::Amber),
        };
        ui.label(RichText::new(text).size(fluid.fs_h2()).color(tone.color()));
        ui.label(
            RichText::new(format!(
                "{who} has your answer. This window closes by itself."
            ))
            .size(fluid.fs_body())
            .color(ink::BASE),
        );
        return None;
    }

    // The buttons first: their row is reserved at the bottom, and the body
    // gets what is left, clipped and scrolling, so a long question or a
    // tall example never pushes the buttons out of the window.
    let full = ui.available_rect_before_wrap();
    // A card beside pictures (R326) is narrower than four buttons: their
    // row wraps to two, and the footer keeps room for both.
    let rows = if full.width() < fluid.tap_min() * BUTTON_ROW_TAPS {
        2.0
    } else {
        1.0
    };
    let footer = (fluid.tap_min() + fluid.sp_3()) * rows;
    let split = (full.max.y - footer).max(full.min.y + fluid.tap_min());
    let body = egui::Rect::from_min_max(full.min, egui::pos2(full.max.x, split - fluid.sp_3()));
    // The first row's band: a wrapped second row lands under it, in the
    // footer room kept for it.
    let row = fluid.tap_min() + fluid.sp_3();
    let foot = egui::Rect::from_min_max(
        egui::pos2(full.min.x, split),
        egui::pos2(full.max.x, (split + row).min(full.max.y)),
    );
    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
        ui.set_clip_rect(body.intersect(ui.clip_rect()));
        if round.kind == FoldKind::Choices {
            choices_body(ui, round, draft, fluid);
        } else {
            two_columns(ui, round, draft, fluid, who);
        }
    });
    let action = ui
        .scope_builder(UiBuilder::new().max_rect(foot), |ui| {
            buttons(ui, round, draft, who)
        })
        .inner;
    ui.allocate_rect(full, egui::Sense::hover());
    action
}

/// A question or a permission: the ask on the left, the example on the
/// right.
fn two_columns(
    ui: &mut egui::Ui,
    round: &FoldRound,
    draft: &mut FoldDraft,
    fluid: Fluid,
    who: &str,
) {
    let body = ui.available_height();
    let left = (ui.available_width() * 0.4).clamp(fluid.panel_width() * 0.6, fluid.panel_width());
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(left, body), Layout::top_down(Align::Min), |ui| {
            ask_column(ui, round, draft, fluid)
        });
        ui.add_space(fluid.sp_4());
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), body),
            Layout::top_down(Align::Min),
            |ui| text_column(ui, round, draft, fluid, who),
        );
    });
}

/// A choices round: every question with its options on the left, the
/// option in focus on the right.
fn choices_body(ui: &mut egui::Ui, round: &FoldRound, draft: &mut FoldDraft, fluid: Fluid) {
    if draft.picks.len() != round.questions().len() {
        draft.picks = vec![ChoicePick::default(); round.questions().len()];
    }
    let body = ui.available_height();
    let left = (ui.available_width() * 0.55).max(fluid.panel_width() * 0.6);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(left, body), Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("fold-choices")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, question) in round.questions().iter().enumerate() {
                        question_section(ui, index, question, draft, fluid);
                        ui.add_space(fluid.sp_4());
                    }
                });
        });
        ui.add_space(fluid.sp_4());
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), body),
            Layout::top_down(Align::Min),
            |ui| focus_column(ui, round.questions(), draft, fluid),
        );
    });
}

/// One question: its header and text, its options as rows, and "Other".
fn question_section(
    ui: &mut egui::Ui,
    index: usize,
    question: &ChoiceQuestion,
    draft: &mut FoldDraft,
    fluid: Fluid,
) {
    if !question.header.is_empty() {
        ui.label(
            RichText::new(question.header.to_uppercase())
                .monospace()
                .size(fluid.fs_eyebrow())
                .color(Tone::Cyan.color()),
        );
    }
    ui.label(
        RichText::new(&question.question)
            .strong()
            .size(fluid.fs_h3())
            .color(ink::STRONG),
    );
    ui.label(
        RichText::new(if question.multiple {
            "Pick any that apply."
        } else {
            "Pick one."
        })
        .size(fluid.fs_body_sm())
        .color(ink::MUTED),
    );
    ui.add_space(fluid.sp_2());
    for (option_index, option) in question.options.iter().enumerate() {
        let picked = draft.picks[index].picked.contains(&option_index);
        let row = choice_row(
            ui,
            &option.label,
            &option.description,
            picked,
            question.multiple,
            fluid,
        );
        if row.hovered() {
            draft.focus = Some((index, option_index));
        }
        let hint = if question.multiple {
            "Tick or untick this answer"
        } else {
            "Pick this answer; tap it again to clear it"
        };
        if tip(row, hint).clicked() {
            let pick = &mut draft.picks[index];
            if picked {
                pick.picked.retain(|chosen| *chosen != option_index);
            } else if question.multiple {
                pick.picked.push(option_index);
                pick.picked.sort_unstable();
            } else {
                pick.picked = vec![option_index];
            }
            draft.focus = Some((index, option_index));
        }
        ui.add_space(fluid.sp_1());
    }
    let other = ui.add(
        TextEdit::singleline(&mut draft.picks[index].other)
            .hint_text("Other: say it in your own words")
            .desired_width(f32::INFINITY),
    );
    tip(other, "Your own answer, sent as you write it");
}

/// The option in focus: its preview when it has one, else its description.
fn focus_column(ui: &mut egui::Ui, questions: &[ChoiceQuestion], draft: &FoldDraft, fluid: Fluid) {
    // What shows: the option under the pointer, else the first one picked,
    // else the first that has a preview, so the pane is never empty while
    // there is something to see.
    let focus =
        draft
            .focus
            .or_else(|| {
                draft.picks.iter().enumerate().find_map(|(question, pick)| {
                    pick.picked.first().map(|option| (question, *option))
                })
            })
            .or_else(|| {
                questions.iter().enumerate().find_map(|(question, asked)| {
                    asked
                        .options
                        .iter()
                        .position(|option| option.preview.is_some())
                        .map(|option| (question, option))
                })
            });
    let option = focus.and_then(|(question, option)| {
        questions
            .get(question)
            .and_then(|question| question.options.get(option))
    });
    let heading = option.map_or_else(
        || "Point at an option to see it here".to_owned(),
        |option| option.label.clone(),
    );
    ui.label(
        RichText::new(heading)
            .size(fluid.fs_body_sm())
            .color(ink::MUTED),
    );
    ui.add_space(fluid.sp_1());
    let shown = option.map(|option| {
        option
            .preview
            .clone()
            .unwrap_or_else(|| option.description.clone())
    });
    crate::vibron(Tone::Cyan, TraitState::Idle).show(ui, |ui| {
        let size = ui.available_size();
        egui::ScrollArea::vertical()
            .id_salt("fold-choice-preview")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut text = shown.as_deref().unwrap_or_default();
                let view = ui.add_sized(
                    size,
                    TextEdit::multiline(&mut text)
                        .code_editor()
                        .desired_width(f32::INFINITY),
                );
                tip(view, "Read only: you can select and copy it");
            });
    });
}

fn ask_column(ui: &mut egui::Ui, round: &FoldRound, draft: &mut FoldDraft, fluid: Fluid) {
    crate::clay().show(ui, |ui| {
        ui.set_min_height(ui.available_height());
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(round.question())
                .strong()
                .size(fluid.fs_h3())
                .color(ink::STRONG),
        );
        let answering = round.stage() == FoldStage::Asked
            || (round.stage() == FoldStage::Folded && draft.editing);
        if answering && round.kind.editable() && !round.choices().is_empty() {
            ui.add_space(fluid.sp_3());
            for (index, choice) in round.choices().iter().enumerate() {
                let picked = draft.choice == Some(index);
                let row = choice_row(ui, choice, "", picked, false, fluid);
                if tip(row, "Pick this answer; tap it again to clear it").clicked() {
                    draft.choice = (!picked).then_some(index);
                }
                ui.add_space(fluid.sp_1());
            }
        }
        if round.stage() == FoldStage::Folded && !draft.editing {
            if let Some((choice, _, note)) = round.last_answer() {
                ui.add_space(fluid.sp_3());
                if let Some(picked) = choice.and_then(|index| round.choices().get(index)) {
                    ui.label(
                        RichText::new(format!("You picked: {picked}"))
                            .size(fluid.fs_body_sm())
                            .color(ink::MUTED),
                    );
                }
                if !note.trim().is_empty() {
                    ui.label(
                        RichText::new(format!("Your note: {note}"))
                            .size(fluid.fs_body_sm())
                            .color(ink::MUTED),
                    );
                }
            }
        }
        if answering || (round.kind == FoldKind::Permission && round.stage() == FoldStage::Asked) {
            ui.add_space(fluid.sp_4());
            let hint = if round.kind == FoldKind::Permission {
                "Why not? (optional, sent with a denial)"
            } else {
                "Anything to add? (optional)"
            };
            let note = ui.add(
                TextEdit::multiline(&mut draft.note)
                    .hint_text(hint)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            tip(note, "A short note that goes back with your answer");
        }
    });
}

/// One choice: a full-width row as tall as a finger needs, a ring that
/// fills when picked (a box that ticks, where several may be picked), and
/// the choice's text wrapped beside it.
fn choice_row(
    ui: &mut egui::Ui,
    label: &str,
    description: &str,
    picked: bool,
    multiple: bool,
    fluid: Fluid,
) -> egui::Response {
    let pad = fluid.sp_3();
    let ring = fluid.sp_2();
    let width = ui.available_width();
    let wrap = (width - pad * 3.0 - ring * 2.0).max(1.0);
    let galley = ui.painter().layout(
        label.to_owned(),
        egui::FontId::proportional(fluid.fs_body()),
        ink::STRONG,
        wrap,
    );
    // The description reads under the label, smaller and quieter, so the
    // choice itself is what the eye lands on.
    let detail = (!description.is_empty()).then(|| {
        ui.painter().layout(
            description.to_owned(),
            egui::FontId::proportional(fluid.fs_body_sm()),
            ink::MUTED,
            wrap,
        )
    });
    let gap = fluid.sp_1();
    let text_height = galley.size().y + detail.as_ref().map_or(0.0, |detail| gap + detail.size().y);
    let height = (text_height + pad * 2.0).max(fluid.tap_min());
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let tone = Tone::Cyan.color();
    let fill = if response.hovered() {
        surface::OVERLAY
    } else {
        surface::RAISED
    };
    let edge = if picked { tone } else { surface::HAIRLINE };
    let painter = ui.painter();
    painter.rect(
        rect,
        egui::CornerRadius::same(crate::RADIUS_SM),
        fill,
        egui::Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    let center = egui::pos2(rect.left() + pad + ring, rect.center().y);
    let ring_ink = if picked { tone } else { ink::MUTED };
    if multiple {
        let square = egui::Rect::from_center_size(center, egui::vec2(ring * 2.0, ring * 2.0));
        painter.rect_stroke(
            square,
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.5, ring_ink),
            egui::StrokeKind::Inside,
        );
        if picked {
            let tick = [
                egui::pos2(square.left() + ring * 0.45, center.y),
                egui::pos2(center.x - ring * 0.15, square.bottom() - ring * 0.5),
                egui::pos2(square.right() - ring * 0.4, square.top() + ring * 0.45),
            ];
            painter.line(tick.to_vec(), egui::Stroke::new(2.0, tone));
        }
    } else {
        painter.circle_stroke(center, ring, egui::Stroke::new(1.5, ring_ink));
        if picked {
            painter.circle_filled(center, ring * 0.5, tone);
        }
    }
    let left = center.x + ring + pad;
    let top = rect.center().y - text_height / 2.0;
    let label_height = galley.size().y;
    painter.galley(egui::pos2(left, top), galley, ink::STRONG);
    if let Some(detail) = detail {
        painter.galley(
            egui::pos2(left, top + label_height + gap),
            detail,
            ink::MUTED,
        );
    }
    response
}

/// How wide, in finger widths, the widest row of buttons is: four buttons
/// of two and a half each, and the gaps.
const BUTTON_ROW_TAPS: f32 = 11.5;

/// A button as tall as a finger needs.
fn tap(ui: &mut egui::Ui, enabled: bool, text: impl Into<RichText>) -> egui::Response {
    let fluid = Fluid::of(ui.ctx().content_rect());
    let size = egui::vec2(fluid.tap_min() * 2.5, fluid.tap_min());
    ui.add_enabled(
        enabled,
        egui::Button::new(text.into().size(fluid.fs_body())).min_size(size),
    )
}

fn text_column(
    ui: &mut egui::Ui,
    round: &FoldRound,
    draft: &mut FoldDraft,
    fluid: Fluid,
    who: &str,
) {
    let stage = round.stage();
    let heading = match (round.kind, stage) {
        (FoldKind::Permission, _) => format!("What {who} wants to do"),
        (_, FoldStage::Answered) => format!("{who} is folding your edits into one version"),
        (_, FoldStage::Folded) if draft.editing => "Edit the folded version".to_owned(),
        (_, FoldStage::Folded) => "The folded version".to_owned(),
        _ => "The example: edit it to say what you mean".to_owned(),
    };
    ui.label(
        RichText::new(heading)
            .size(fluid.fs_body_sm())
            .color(ink::MUTED),
    );
    ui.add_space(fluid.sp_1());
    crate::vibron(Tone::Cyan, TraitState::Idle).show(ui, |ui| {
        let size = ui.available_size();
        if stage == FoldStage::Answered {
            ui.allocate_ui_with_layout(size, Layout::top_down(Align::Center), |ui| {
                ui.add_space(size.y * 0.35);
                ui.spinner();
                ui.label(
                    RichText::new(
                        "Your answer is sent. The window updates when the new version arrives.",
                    )
                    .size(fluid.fs_body_sm())
                    .color(ink::BASE),
                );
            });
            return;
        }
        let editable = round.kind.editable()
            && (stage == FoldStage::Asked || (stage == FoldStage::Folded && draft.editing));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let edit = if editable {
                    ui.add_sized(
                        size,
                        TextEdit::multiline(&mut draft.text)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    )
                } else {
                    let mut shown = round.current_text();
                    ui.add_sized(
                        size,
                        TextEdit::multiline(&mut shown)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    )
                };
                tip(
                    edit,
                    if editable {
                        "Change anything here; your edits go back as your answer"
                    } else {
                        "Read only: you can select and copy it"
                    },
                );
            });
    });
}

fn buttons(
    ui: &mut egui::Ui,
    round: &FoldRound,
    draft: &mut FoldDraft,
    who: &str,
) -> Option<FoldAction> {
    let mut action = None;
    ui.with_layout(Layout::right_to_left(Align::Center).with_main_wrap(true), |ui| {
        match (round.kind, round.stage()) {
            (FoldKind::Choices, FoldStage::Asked) => {
                let send = tap(
                    ui,
                    draft.answered(),
                    RichText::new("Send answers")
                        .strong()
                        .color(Tone::Lime.color()),
                );
                let hint = if draft.answered() {
                    format!("Send your answers to {who}")
                } else {
                    "Answer every question first: pick an option or write your own".to_owned()
                };
                if tip(send, &hint).clicked() {
                    action = Some(FoldAction::Choose);
                }
                let later = tap(ui, true, RichText::new("Not now").color(Tone::Coral.color()));
                if tip(later, &format!("Answer nothing; {who} is told you declined")).clicked() {
                    action = Some(FoldAction::Reject);
                }
            }
            (FoldKind::Permission, FoldStage::Asked) => {
                if round.scopes().is_empty() {
                    let allow = tap(
                        ui,
                        true,
                        RichText::new("Allow").strong().color(Tone::Lime.color()),
                    );
                    if tip(allow, &format!("Let {who} do this, once")).clicked() {
                        action = Some(FoldAction::Approve(None));
                    }
                }
                // Right to left: the widest reach sits furthest from the
                // operator's eye, "once" nearest the denial.
                for scope in round.scopes().iter().rev() {
                    let label = RichText::new(scope.label()).color(Tone::Lime.color());
                    let reach = match scope {
                        Scope::Once => format!("Let {who} do this one action"),
                        Scope::Session => {
                            format!("Let {who} do this kind of action for the rest of this chat")
                        }
                        Scope::Project => {
                            format!("Let {who} do this kind of action in this project")
                        }
                        Scope::Always => {
                            format!("Let {who} always do this kind of action; you can revoke it")
                        }
                    };
                    if tip(tap(ui, true, label), &reach).clicked() {
                        action = Some(FoldAction::Approve(Some(*scope)));
                    }
                }
                let deny = tap(ui, true, RichText::new("Deny").color(Tone::Coral.color()));
                if tip(deny, &format!("Stop {who}; your note tells it why")).clicked() {
                    action = Some(FoldAction::Reject);
                }
            }
            (_, FoldStage::Asked) => {
                let send = tap(ui, draft.changed(round), RichText::new("Send to fold"));
                if tip(
                    send,
                    &format!("Send your choice, edits and note to {who}, to fold into one version you approve"),
                )
                .clicked()
                {
                    action = Some(FoldAction::Send);
                }
                let mine = tap(
                    ui,
                    draft.changed(round),
                    RichText::new("Approve with my changes")
                        .strong()
                        .color(Tone::Lime.color()),
                );
                if tip(
                    mine,
                    &format!("Your edited text, choice and note are final: {who} goes ahead with exactly this"),
                )
                .clicked()
                {
                    action = Some(FoldAction::ApproveEdited);
                }
                // A pinned note is a change: it goes with Send or with your
                // changes, never lost to an approval of the example as is.
                let as_is = tap(
                    ui,
                    draft.notes.is_empty(),
                    RichText::new("Approve as is").color(Tone::Lime.color()),
                );
                let hint = if draft.notes.is_empty() {
                    "Say yes to the example exactly as shown"
                } else {
                    "Your notes on the pictures are changes: send them, or approve with your changes"
                };
                if tip(as_is, hint).clicked() {
                    action = Some(FoldAction::Approve(None));
                }
                let no = tap(
                    ui,
                    true,
                    RichText::new("Not this").color(Tone::Coral.color()),
                );
                if tip(no, &format!("Say no; your note tells {who} why")).clicked() {
                    action = Some(FoldAction::Reject);
                }
            }
            (_, FoldStage::Folded) if draft.editing => {
                let send = tap(ui, draft.changed(round), RichText::new("Send to fold"));
                if tip(
                    send,
                    &format!("Send your edits back to {who} to fold again"),
                )
                .clicked()
                {
                    action = Some(FoldAction::Send);
                }
                let mine = tap(
                    ui,
                    draft.changed(round),
                    RichText::new("Approve with my changes")
                        .strong()
                        .color(Tone::Lime.color()),
                );
                if tip(
                    mine,
                    &format!("Your edits are final: {who} goes ahead with exactly this"),
                )
                .clicked()
                {
                    action = Some(FoldAction::ApproveEdited);
                }
                let back = tap(ui, true, "Keep this version");
                if tip(back, "Stop editing and go back to the folded version").clicked() {
                    *draft = FoldDraft::new(round);
                }
            }
            (_, FoldStage::Folded) => {
                let approve = tap(
                    ui,
                    true,
                    RichText::new("Approve").strong().color(Tone::Lime.color()),
                );
                if tip(
                    approve,
                    &format!("Say yes: {who} goes ahead with this version"),
                )
                .clicked()
                {
                    action = Some(FoldAction::Approve(None));
                }
                let again = tap(ui, true, "Edit again");
                if tip(again, "Change the folded version and send it back").clicked() {
                    draft.editing = true;
                }
            }
            _ => {}
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpl_grant::fold::{FoldAsk, FoldStep};

    fn round() -> FoldRound {
        FoldRound::ask(
            FoldAsk {
                pictures: Vec::new(),
                id: "fold-1".to_owned(),
                kind: FoldKind::Question,
                host: "claude".to_owned(),
                session: "s".to_owned(),
                question: "Right?".to_owned(),
                choices: vec!["Yes".to_owned()],
                example: "v1".to_owned(),
                scopes: Vec::new(),
                questions: Vec::new(),
            },
            1,
        )
        .expect("asks")
    }

    #[test]
    fn a_draft_follows_the_round_to_the_folded_version() {
        let mut round = round();
        let mut draft = FoldDraft::new(&round);
        assert!(!draft.changed(&round), "nothing to send yet");
        draft.text.push_str(" edited");
        assert!(draft.changed(&round));
        draft.follow(&round);
        assert_eq!(draft.text, "v1 edited", "no new step: the edits stay");

        round
            .apply(
                2,
                FoldStep::Answer {
                    notes: Vec::new(),
                    choice: Some(0),
                    text: draft.text.clone(),
                    note: String::new(),
                    picks: Vec::new(),
                },
            )
            .expect("answer");
        round
            .apply(
                3,
                FoldStep::Final {
                    text: "v2".to_owned(),
                },
            )
            .expect("final");
        draft.follow(&round);
        assert_eq!(draft.text, "v2");
        assert_eq!(draft.choice, None);
        assert!(!draft.editing);
    }

    #[test]
    fn the_card_paints_every_stage_headlessly() {
        let mut round = round();
        let mut draft = FoldDraft::new(&round);
        let ctx = egui::Context::default();
        let paint = |round: &FoldRound, draft: &mut FoldDraft| {
            let mut action = None;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960.0, 600.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                action = fold_card(ui, round, draft);
            });
            output.textures_delta.clear();
            action
        };
        assert_eq!(paint(&round, &mut draft), None);
        round
            .apply(
                2,
                FoldStep::Answer {
                    notes: Vec::new(),
                    choice: None,
                    text: "v1!".to_owned(),
                    note: String::new(),
                    picks: Vec::new(),
                },
            )
            .expect("answer");
        assert_eq!(paint(&round, &mut draft), None);
        round
            .apply(
                3,
                FoldStep::Final {
                    text: "v2".to_owned(),
                },
            )
            .expect("final");
        assert_eq!(paint(&round, &mut draft), None);
        round
            .apply(
                4,
                FoldStep::Approve {
                    text: "v2".to_owned(),
                    scope: None,
                },
            )
            .expect("approve");
        assert_eq!(paint(&round, &mut draft), None);
    }

    fn choices_round() -> FoldRound {
        use dpl_grant::fold::{ChoiceOption, ChoiceQuestion};
        let options = |labels: &[&str]| {
            labels
                .iter()
                .map(|label| ChoiceOption {
                    label: (*label).to_owned(),
                    description: format!("{label}: a line that explains it"),
                    preview: Some(format!("+------+\n| {label} |\n+------+")),
                })
                .collect()
        };
        let question = |text: &str, multiple: bool| ChoiceQuestion {
            header: "Header".to_owned(),
            question: text.to_owned(),
            options: options(&["First", "Second", "Third", "Fourth"]),
            multiple,
        };
        FoldRound::ask(
            FoldAsk {
                pictures: Vec::new(),
                id: "choices-1".to_owned(),
                kind: FoldKind::Choices,
                host: "claude".to_owned(),
                session: "s".to_owned(),
                question: "Claude asks".to_owned(),
                choices: Vec::new(),
                example: String::new(),
                scopes: Vec::new(),
                questions: vec![
                    question("Which one?", false),
                    question("Which of these?", true),
                    question("And which here?", false),
                    question("Any of those?", true),
                ],
            },
            1,
        )
        .expect("asks")
    }

    /// Where `text` was painted, if it was.
    fn painted(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<egui::Rect> {
        fn find(shape: &egui::Shape, text: &str) -> Option<egui::Rect> {
            match shape {
                egui::Shape::Text(painted) if painted.galley.text() == text => {
                    Some(painted.visual_bounding_rect())
                }
                egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, text)),
                _ => None,
            }
        }
        shapes.iter().find_map(|clipped| find(&clipped.shape, text))
    }

    /// The defect the operator saw (2026-12-15): Claude's multiple choice
    /// shown as raw JSON, the buttons pushed out of a short window. A
    /// choices round paints its questions, and the buttons stay inside even
    /// the smallest window with four questions of four options each.
    #[test]
    fn a_choices_round_keeps_its_buttons_inside_the_smallest_window() {
        let round = choices_round();
        let mut draft = FoldDraft::new(&round);
        assert!(!draft.answered(), "nothing picked yet");
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 420.0));
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let _ = fold_card(ui, &round, &mut draft);
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        assert!(
            painted(&shapes, "Which one?").is_some(),
            "the question is painted"
        );
        assert!(
            painted(&shapes, "{").is_none() && painted(&shapes, "\"questions\": [").is_none(),
            "no raw JSON"
        );
        for button in ["Send answers", "Not now"] {
            let at = painted(&shapes, button).unwrap_or_else(|| panic!("{button} is painted"));
            assert!(
                screen.contains_rect(at),
                "{button} at {at:?} is inside {screen:?}"
            );
        }
    }

    #[test]
    fn every_question_needs_an_answer_before_sending() {
        let round = choices_round();
        let mut draft = FoldDraft::new(&round);
        assert_eq!(draft.picks.len(), 4);
        for (index, pick) in draft.picks.iter_mut().enumerate() {
            assert!(!pick.is_answered());
            if index < 3 {
                pick.picked = vec![0];
            }
        }
        assert!(!draft.answered(), "one question still open");
        draft.picks[3].other = "my own words".to_owned();
        assert!(draft.answered());
    }

    /// The operator's screenshot (2026-12-15): a permission card whose
    /// Allow and Deny fell off the bottom under a long request.
    #[test]
    fn a_permission_with_a_long_request_keeps_allow_and_deny_inside() {
        let round = FoldRound::ask(
            FoldAsk {
                pictures: Vec::new(),
                id: "permission-1".to_owned(),
                kind: FoldKind::Permission,
                host: "claude".to_owned(),
                session: "s".to_owned(),
                question: "Claude wants to run a command".to_owned(),
                choices: vec!["Allow".to_owned(), "Deny".to_owned()],
                example: "a very long line\n".repeat(200),
                scopes: Vec::new(),
                questions: Vec::new(),
            },
            1,
        )
        .expect("asks");
        let mut draft = FoldDraft::new(&round);
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 420.0));
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let _ = fold_card(ui, &round, &mut draft);
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        for button in ["Allow", "Deny"] {
            let at = painted(&shapes, button).unwrap_or_else(|| panic!("{button} is painted"));
            assert!(
                screen.contains_rect(at),
                "{button} at {at:?} is inside {screen:?}"
            );
        }
    }
}
