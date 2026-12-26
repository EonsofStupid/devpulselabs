//! One window for one round: the fold card, painted by the chat renderers
//! in ColdLight. The window writes the operator's steps into the round file
//! and follows the file for the AI's. A round with pictures (R326) shows
//! them on the left, with the notes the operator pins, and the card on the
//! right.

use crate::store;
use dpl_coldlight::patterns::grant::{fold_card, host_name, FoldAction, FoldDraft};
use dpl_coldlight::patterns::pictures::{pictures, Picture, PictureView};
use dpl_coldlight::{self as cl, Fluid, Tone};
use dpl_grant::fold::{choices_text, FoldRound, FoldStep};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How the window opens. `--window` and `--screenshot` serve the proofs, as
/// in the app: a screenshot run never writes to the round.
#[derive(Debug, Clone, Default)]
pub(crate) struct Options {
    pub(crate) window: Option<(f32, f32)>,
    pub(crate) screenshot: Option<PathBuf>,
    pub(crate) shot_frame: u32,
    /// Notes pinned before the first frame, for proofs (`--pin`).
    pub(crate) pins: Vec<dpl_grant::fold::PictureNote>,
}

/// How long a finished card stays up, so the operator sees it land.
const LINGER: Duration = Duration::from_millis(1500);
/// How often the window looks for the AI's next step.
const FOLLOW: Duration = Duration::from_millis(250);
/// The longest side a picture keeps as a texture. wgpu's usual limit is
/// 8192 px, and 4096 is already sharper than the card's room at full zoom.
const MAX_SIDE: u32 = 4096;
/// The window's size when the round shows pictures.
pub(crate) const WITH_PICTURES: (f32, f32) = (1360.0, 860.0);

/// One picture file, read into a texture; a file that cannot be read keeps
/// its reason, and the card still works. Called on a frame, so the
/// renderer's own texture limit is known: before the first frame egui
/// assumes 2048 px.
pub(crate) fn load(ctx: &egui::Context, path: &str) -> Picture {
    let limit = u32::try_from(ctx.input(|input| input.max_texture_side))
        .unwrap_or(MAX_SIDE)
        .min(MAX_SIDE);
    let label = Path::new(path).file_name().map_or_else(
        || path.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let image = image::open(path)
        .map_err(|error| error.to_string())
        .map(|image| {
            let image = if image.width().max(image.height()) > limit {
                image.resize(limit, limit, image::imageops::FilterType::Triangle)
            } else {
                image
            };
            let rgba = image.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let texture = ctx.load_texture(path, pixels, egui::TextureOptions::LINEAR);
            (texture, egui::vec2(size[0] as f32, size[1] as f32))
        });
    Picture { label, image }
}

pub(crate) fn run(path: PathBuf, options: Options) -> Result<(), String> {
    let round = store::load(&path)?;
    let default = if round.pictures().is_empty() {
        (960.0, 600.0)
    } else {
        WITH_PICTURES
    };
    let (width, height) = options.window.unwrap_or(default);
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
    /// The round's pictures, read on the first frame (R326).
    pictures: Option<Vec<Picture>>,
    view: PictureView,
    stamp: Option<SystemTime>,
    options: Options,
    frames: u32,
    done_at: Option<Instant>,
    error: Option<String>,
}

impl Card {
    fn new(path: PathBuf, round: FoldRound, options: Options) -> Self {
        let stamp = modified(&path);
        let mut draft = FoldDraft::new(&round);
        draft.notes.clone_from(&options.pins);
        Self {
            draft,
            path,
            round,
            pictures: None,
            view: PictureView::default(),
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
                    notes: self.draft.notes.clone(),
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
                    notes: self.draft.notes.clone(),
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
                notes: self.draft.notes.clone(),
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
                notes: self.draft.notes.clone(),
                note: self.draft.note.trim().to_owned(),
            },
            FoldAction::ApproveEdited | FoldAction::Choose => return,
        };
        self.record(step);
    }
}

impl Card {
    /// The pictures on the left, about three fifths, and the card on the
    /// right (R326).
    fn split(&mut self, ui: &mut egui::Ui, fluid: Fluid) -> Option<FoldAction> {
        // The AI's next step starts the draft again, notes included, before
        // the pictures paint the notes this frame.
        self.draft.follow(&self.round);
        let full = ui.available_rect_before_wrap();
        let gap = fluid.sp_5();
        let left = egui::Rect::from_min_size(
            full.min,
            egui::vec2((full.width() * 0.6 - gap * 0.5).round(), full.height()),
        );
        let right = egui::Rect::from_min_max(egui::pos2(left.max.x + gap, full.min.y), full.max);
        let round = &self.round;
        let shown = self.pictures.get_or_insert_with(|| {
            round
                .pictures()
                .iter()
                .map(|picture| load(ui.ctx(), picture))
                .collect()
        });
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| pictures(ui, shown, &mut self.view, &mut self.draft.notes),
        );
        let action = ui
            .scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
                fold_card(ui, &self.round, &mut self.draft)
            })
            .inner;
        ui.allocate_rect(full, egui::Sense::hover());
        action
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
                let action = if self.round.pictures().is_empty() {
                    fold_card(ui, &self.round, &mut self.draft)
                } else {
                    self.split(ui, fluid)
                };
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

/// `dpl-dev-fold view <image>…` (R326): the card's picture viewer alone,
/// with no question. Closing it prints the notes as JSON on stdout, so
/// whoever opened it reads them.
pub(crate) fn view(files: Vec<String>, options: Options) -> Result<(), String> {
    if files.is_empty() {
        return Err("view needs at least one picture".to_owned());
    }
    let (width, height) = options.window.unwrap_or(WITH_PICTURES);
    let viewport = egui::ViewportBuilder::default()
        .with_title("DevPULSE: pictures")
        .with_inner_size([width, height])
        .with_min_inner_size([640.0, 420.0]);
    let native = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "dpl-dev-fold-view",
        native,
        Box::new(move |cc| {
            dpl_coldlight::apply_theme(&cc.egui_ctx);
            Ok(Box::new(Viewer {
                notes: options.pins.clone(),
                files,
                pictures: None,
                view: PictureView::default(),
                options,
                frames: 0,
            }))
        }),
    )
    .map_err(|error| format!("the viewer window failed: {error}"))
}

struct Viewer {
    files: Vec<String>,
    /// Read on the first frame, as the card does.
    pictures: Option<Vec<Picture>>,
    view: PictureView,
    notes: Vec<dpl_grant::fold::PictureNote>,
    options: Options,
    frames: u32,
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.painter()
            .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, cl::surface::BASE);
        let fluid = Fluid::of(ui.max_rect());
        let inset = fluid.sp_5().round().clamp(0.0, 127.0) as i8;
        egui::Frame::new()
            .inner_margin(egui::Margin::same(inset))
            .show(ui, |ui| {
                let files = &self.files;
                let shown = self
                    .pictures
                    .get_or_insert_with(|| files.iter().map(|file| load(ui.ctx(), file)).collect());
                pictures(ui, shown, &mut self.view, &mut self.notes);
            });
        if let Some(ok) = dpl_shell::screenshot::frame(
            ui.ctx(),
            self.options.screenshot.as_deref(),
            &mut self.frames,
            self.options.shot_frame,
        ) {
            std::process::exit(i32::from(!ok));
        }
    }

    fn on_exit(&mut self) {
        if self.options.screenshot.is_none() {
            let notes = crate::mcp::notes_value(&self.files, &self.notes);
            println!("{}", serde_json::json!({ "notes": notes }));
        }
    }
}
