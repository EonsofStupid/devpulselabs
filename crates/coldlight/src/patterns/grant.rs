//! The approval card (plan `ai-drives-the-app` §4.1): the shared surface of
//! the approval and scoped-grant primitive (`dpl-grant`). The question and
//! its choices sit on the left, the example on the right, and the
//! operator's answer below; a permission offers its scopes as buttons.
//!
//! One painter for every place an AI asks the operator: the coding AIs'
//! card window (`dpl-dev-fold`), and the app's own surfaces as they move
//! onto the primitive. It paints a [`FoldRound`] and hands back what the
//! operator did; the caller turns that into a step and keeps the round.

use crate::{ink, surface, tip, Fluid, Tone, TraitState};
use dpl_grant::fold::{FoldKind, FoldRound, FoldStage};
use dpl_grant::Scope;
use egui::{Align, Layout, RichText, TextEdit};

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
}

/// The operator's unsent answer: the card's own state between frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldDraft {
    pub choice: Option<usize>,
    pub text: String,
    pub note: String,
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

    /// Whether there is anything to send beyond the text as shown.
    pub fn changed(&self, round: &FoldRound) -> bool {
        self.text != round.current_text() || self.choice.is_some() || !self.note.trim().is_empty()
    }
}

fn badge(kind: FoldKind) -> (&'static str, Tone) {
    match kind {
        FoldKind::Question => ("QUESTION", Tone::Cyan),
        FoldKind::Requirement => ("REQUIREMENT", Tone::Violet),
        FoldKind::Permission => ("PERMISSION", Tone::Amber),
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

    let footer = fluid.tap_min() + fluid.sp_4();
    let body = (ui.available_height() - footer).max(fluid.tap_min() * 3.0);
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
    ui.add_space(fluid.sp_3());
    buttons(ui, round, draft, who)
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
                let row = choice_row(ui, choice, picked, fluid);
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
/// fills when picked, and the choice's text wrapped beside it.
fn choice_row(ui: &mut egui::Ui, choice: &str, picked: bool, fluid: Fluid) -> egui::Response {
    let pad = fluid.sp_3();
    let ring = fluid.sp_2();
    let width = ui.available_width();
    let galley = ui.painter().layout(
        choice.to_owned(),
        egui::FontId::proportional(fluid.fs_body()),
        ink::STRONG,
        (width - pad * 3.0 - ring * 2.0).max(1.0),
    );
    let height = (galley.size().y + pad * 2.0).max(fluid.tap_min());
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
    painter.circle_stroke(center, ring, egui::Stroke::new(1.5, ring_ink));
    if picked {
        painter.circle_filled(center, ring * 0.5, tone);
    }
    painter.galley(
        egui::pos2(
            center.x + ring + pad,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        ink::STRONG,
    );
    response
}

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
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        match (round.kind, round.stage()) {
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
                let as_is = tap(
                    ui,
                    true,
                    RichText::new("Approve as is").color(Tone::Lime.color()),
                );
                if tip(as_is, "Say yes to the example exactly as shown").clicked() {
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
                id: "fold-1".to_owned(),
                kind: FoldKind::Question,
                host: "claude".to_owned(),
                session: "s".to_owned(),
                question: "Right?".to_owned(),
                choices: vec!["Yes".to_owned()],
                example: "v1".to_owned(),
                scopes: Vec::new(),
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
                    choice: Some(0),
                    text: draft.text.clone(),
                    note: String::new(),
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
                    choice: None,
                    text: "v1!".to_owned(),
                    note: String::new(),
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
}
