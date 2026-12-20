//! One window for one round: the fold card, painted by the chat renderers
//! in ColdLight. The window writes the operator's steps into the round file
//! and follows the file for the AI's.

use crate::store;
use dpl_coldlight::patterns::grant::{fold_card, host_name, FoldAction, FoldDraft};
use dpl_coldlight::{self as cl, Fluid, Tone};
use dpl_grant::fold::{choices_text, FoldRound, FoldStep};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

/// How the window opens. `--window` and `--screenshot` serve the proofs, as
/// in the app: a screenshot run never writes to the round.
#[derive(Debug, Clone, Default)]
pub(crate) struct Options {
    pub(crate) window: Option<(f32, f32)>,
    pub(crate) screenshot: Option<PathBuf>,
    pub(crate) shot_frame: u32,
}

/// How long a finished card stays up, so the operator sees it land.
const LINGER: Duration = Duration::from_millis(1500);
/// How often the window looks for the AI's next step.
const FOLLOW: Duration = Duration::from_millis(250);

pub(crate) fn run(path: PathBuf, options: Options) -> Result<(), String> {
    let round = store::load(&path)?;
    let (width, height) = options.window.unwrap_or((960.0, 600.0));
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("DevPULSE: {} asks", host_name(&round.host)))
        .with_inner_size([width, height])
        .with_min_inner_size([640.0, 420.0])
        // An approval nobody sees is an approval that never comes.
        .with_window_level(egui::WindowLevel::AlwaysOnTop);
    let native = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "dpl-dev-fold",
        native,
        Box::new(move |cc| {
            dpl_coldlight::apply_theme(&cc.egui_ctx);
            Ok(Box::new(Card::new(path, round, options)))
        }),
    )
    .map_err(|error| format!("the card window failed: {error}"))
}

struct Card {
    path: PathBuf,
    round: FoldRound,
    draft: FoldDraft,
    stamp: Option<SystemTime>,
    options: Options,
    frames: u32,
    done_at: Option<Instant>,
    error: Option<String>,
}

impl Card {
    fn new(path: PathBuf, round: FoldRound, options: Options) -> Self {
        let stamp = modified(&path);
        Self {
            draft: FoldDraft::new(&round),
            path,
            round,
            stamp,
            options,
            frames: 0,
            done_at: None,
            error: None,
        }
    }

    /// Reads the round again when its file changed: the AI's folded
    /// version arrives this way.
    fn follow(&mut self, force: bool) {
        let stamp = modified(&self.path);
        if !force && stamp == self.stamp {
            return;
        }
        match store::load(&self.path) {
            Ok(round) => {
                self.round = round;
                self.stamp = stamp;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn record(&mut self, step: FoldStep) {
        self.record_all(vec![step]);
    }

    /// Records the steps together, in one save.
    fn record_all(&mut self, steps: Vec<FoldStep>) {
        // The newest round first, so a step the AI just wrote is never lost.
        self.follow(true);
        let mut next = self.round.clone();
        let result = steps
            .into_iter()
            .try_for_each(|step| next.apply(store::now_ms(), step))
            .map_err(|error| error.to_string())
            .and_then(|()| store::save(&self.path, &next));
        if result.is_ok() {
            self.round = next;
        }
        match result {
            Ok(()) => {
                self.stamp = modified(&self.path);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn act(&mut self, action: FoldAction) {
        if action == FoldAction::Choose {
            // The picks are the answer, final as sent: recorded and approved
            // together, so the asking AI gets them at once.
            let text = choices_text(self.round.questions(), &self.draft.picks);
            self.record_all(vec![
                FoldStep::Answer {
                    choice: None,
                    text: text.clone(),
                    note: String::new(),
                    picks: self.draft.picks.clone(),
                },
                FoldStep::Approve { text, scope: None },
            ]);
            return;
        }
        if action == FoldAction::ApproveEdited {
            let text = self.draft.text.clone();
            self.record_all(vec![
                FoldStep::Answer {
                    choice: self.draft.choice,
                    text: text.clone(),
                    note: self.draft.note.trim().to_owned(),
                    picks: Vec::new(),
                },
                FoldStep::Approve { text, scope: None },
            ]);
            return;
        }
        let step = match action {
            FoldAction::Send => FoldStep::Answer {
                choice: self.draft.choice,
                text: self.draft.text.clone(),
                note: self.draft.note.trim().to_owned(),
                picks: Vec::new(),
            },
            FoldAction::Approve(scope) => FoldStep::Approve {
                text: self.round.current_text().to_owned(),
                scope,
            },
            FoldAction::Reject => FoldStep::Reject {
                note: self.draft.note.trim().to_owned(),
            },
            FoldAction::ApproveEdited | FoldAction::Choose => return,
        };
        self.record(step);
    }
}

fn modified(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
}

impl eframe::App for Card {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let proof = self.options.screenshot.is_some();
        if !proof {
            self.follow(false);
        }
        ui.painter()
            .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, cl::surface::BASE);
        let fluid = Fluid::of(ui.max_rect());
        let inset = fluid.sp_5().round().clamp(0.0, 127.0) as i8;
        egui::Frame::new()
            .inner_margin(egui::Margin::same(inset))
            .show(ui, |ui| {
                if let Some(error) = &self.error {
                    ui.label(
                        egui::RichText::new(error)
                            .size(fluid.fs_body_sm())
                            .color(Tone::Coral.color()),
                    );
                }
                let action = fold_card(ui, &self.round, &mut self.draft);
                if let (Some(action), false) = (action, proof) {
                    self.act(action);
                }
            });

        if self.round.stage().is_done() && !proof {
            let at = *self.done_at.get_or_insert_with(Instant::now);
            if at.elapsed() >= LINGER {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        ui.ctx().request_repaint_after(FOLLOW);

        if let Some(ok) = dpl_shell::screenshot::frame(
            ui.ctx(),
            self.options.screenshot.as_deref(),
            &mut self.frames,
            self.options.shot_frame,
        ) {
            std::process::exit(i32::from(!ok));
        }
    }

    /// Closing the window before a verdict ends the round as closed, so the
    /// AI waiting on it is told rather than left waiting.
    fn on_exit(&mut self) {
        if self.options.screenshot.is_some() {
            return;
        }
        self.follow(true);
        if !self.round.stage().is_done() {
            self.record(FoldStep::Close);
        }
    }
}
