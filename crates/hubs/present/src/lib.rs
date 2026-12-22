//! Present — the show machine's front door (D2), the presenter (D4), RUN
//! mode (RL, ruled 2026-10-25), and the show on any screen (R314).
//!
//! SHOWS lists the episodes; tapping one runs it. A lesson or an episode
//! can also be run from the Workbench: its Run buttons publish
//! `DeckCommand::Run` and this hub drains it, every frame, whatever the
//! route ([`Hub::windows`]). Run mode is locked (nothing editable, the
//! pinned cards). The show gets its OWN window, full screen on a display
//! the system reports ([`screens`]): with one display it runs there; with
//! two the app asks "show it on the other screen?" (with "Remember my
//! answer", kept per machine and pair); with more the operator picks. The
//! app's window stays where it is and usable. The PRESENTER — the
//! teleprompter: the active cue, its note, the beat list, up next, a timer,
//! with big Next / Back, tap-to-jump, and Swap screens — is its own window
//! beside the app, and opens at once when the show is on another display.
//! It drives the deck through this hub, and the show's keys work from it
//! too; the deck publishes `DeckEvent::Beat` on every real move and the
//! presenter follows it. Leaving the show (toolbar Home / home dot, or
//! Stop on the Present page) closes both windows.

use dpl_coldlight::{self as cl, Tone};
use dpl_doc::episode::Showing;
use dpl_fabric::{
    DeckCommand, DeckCommandReceiver, DeckEvent, DeckReceiver, Fabric, RunTarget, ShellEvent,
};
use dpl_hub::{Hub, HubId, HubSpec, Route, SubId, SubRoute};
use egui::RichText;
use egui_pilot_ai::{ContextPilotExt, NodeMetadata, PilotId, PilotKey, UiPilotExt};
use std::path::{Path, PathBuf};

mod screens;

pub const HUB: HubId = HubId("present");
pub const SHOWS: SubId = SubId("shows");

static SPEC: HubSpec = HubSpec {
    id: HUB,
    label: "Present",
    icon: "present",
    tone: Tone::Coral,
    subroutes: &[SubRoute {
        id: SHOWS,
        label: "Shows",
        blurb: "The shows — tap Run to show one full screen on the big screen.",
    }],
};

/// One slide as the teleprompter knows it: its folder name, step count,
/// and the colocated script when one exists (D5).
struct PrompterSlide {
    name: String,
    steps: usize,
    script: Option<dpl_doc::script::Script>,
}

/// What the presenter asks of the show (RL, "presenter drives").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PresenterAct {
    Next,
    Back,
    /// Card, tap.
    Jump(usize, usize),
    /// Put the slides on the presenter's screen and the presenter on the
    /// slides'.
    Swap,
}

/// A presenter button: big enough to hit on a touchscreen, a tooltip in
/// plain words, and a pilot id under `present.presenter`.
fn presenter_button(ui: &mut egui::Ui, key: &str, label: &str, tip: &str) -> bool {
    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(18.0).strong())
            .min_size(egui::vec2(132.0, 48.0)),
    );
    ui.pilot_track(
        &resp,
        NodeMetadata::new(
            PilotId::new("present.presenter").child(&PilotKey::new(key)),
            egui_pilot_ai::protocol::Role::Button,
            label,
        ),
    );
    cl::tip(resp, tip).clicked()
}

/// The teleprompter's state — built once per open from what runs, then
/// driven ONLY by `DeckEvent::Beat` off the fabric.
struct Presenter {
    rx: DeckReceiver,
    episode_title: String,
    rows: Vec<PrompterSlide>,
    index: usize,
    step: usize,
    started: std::time::Instant,
    /// Said once, plainly: the show's display went away and it came home.
    notice: Option<String>,
}

impl Presenter {
    fn open(showing: &Showing, content_root: &Path, rx: DeckReceiver) -> Result<Self, String> {
        let shown = showing.shown(content_root).map_err(|e| e.to_string())?;
        // The same walk as the deck, so beat N here is beat N there. A
        // broken script never blocks the prompter — the doctor names it;
        // here it reads as "no script".
        let rows: Vec<PrompterSlide> = shown
            .cards()
            .map(|card| PrompterSlide {
                name: card.label.clone(),
                steps: card.slide.as_ref().map(|s| s.step_count()).unwrap_or(1),
                script: card.script.clone(),
            })
            .collect();
        if rows.is_empty() {
            return Err("there are no cards to show".into());
        }
        Ok(Self {
            rx,
            episode_title: shown.title,
            rows,
            index: 0,
            step: 0,
            started: std::time::Instant::now(),
            notice: None,
        })
    }

    /// Apply every pending beat — the latest wins (signals, not jobs).
    fn drain(&mut self) {
        while let Ok(DeckEvent::Beat { index, step, .. }) = self.rx.try_recv() {
            self.index = index.min(self.rows.len().saturating_sub(1));
            self.step = step;
        }
    }

    /// The beat id at (slide, step) under the step semantics — beats[0]
    /// is "setup", then one per reveal (the D5 parity law).
    fn beat_at(&self, index: usize, step: usize) -> Option<&dpl_doc::script::ScriptBeat> {
        self.rows.get(index)?.script.as_ref()?.beats.get(step)
    }

    /// What follows the current beat: the next beat here, or the next
    /// slide's opening cue (else its name).
    fn up_next(&self) -> String {
        let here = &self.rows[self.index];
        if self.step + 1 < here.steps {
            if let Some(b) = self.beat_at(self.index, self.step + 1) {
                return format!("{} — {}", b.id, b.cue);
            }
            return format!("step {}", self.step + 1);
        }
        match self.rows.get(self.index + 1) {
            Some(next) => match self.beat_at(self.index + 1, 0) {
                Some(b) => format!("{} — {}", next.name, b.cue),
                None => next.name.clone(),
            },
            None => "end of show".into(),
        }
    }

    /// The teleprompter surface — one body for the real second viewport
    /// AND the harness's panel mode (same pixels, minus the OS window).
    /// Returns what the presenter asked of the show this frame.
    fn ui(&mut self, ui: &mut egui::Ui) -> Option<PresenterAct> {
        self.drain();
        // A remote, not a form: no button keeps the keyboard's focus here,
        // so Space and the arrows always go to the show (and never press a
        // focused Next a second time).
        if let Some(focused) = ui.ctx().memory(|m| m.focused()) {
            ui.ctx().memory_mut(|m| m.surrender_focus(focused));
        }
        // Its own solid ground — the OS window has no panel under it, and
        // the harness's panel mode sits over the show.
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, cl::surface::WELL);
        let mut act = None;
        let here = &self.rows[self.index];
        let elapsed = self.started.elapsed().as_secs();

        ui.horizontal(|ui| {
            ui.label(RichText::new("PRESENTER").small().color(SPEC.tone.color()));
            ui.label(
                RichText::new(&self.episode_title)
                    .strong()
                    .color(cl::ink::STRONG),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{:02}:{:02}", elapsed / 60, elapsed % 60))
                        .monospace()
                        .color(cl::ink::BASE),
                );
                ui.label(
                    RichText::new(format!(
                        "slide {}/{} · step {}",
                        self.index + 1,
                        self.rows.len(),
                        self.step
                    ))
                    .monospace()
                    .small()
                    .color(cl::ink::SUBTLE),
                );
            });
        });
        if let Some(notice) = &self.notice {
            ui.label(RichText::new(notice.as_str()).color(Tone::Amber.color()));
        }
        ui.add_space(cl::space::S2);

        // Driving the show from here (RL): Back, Next, and the screens.
        ui.horizontal(|ui| {
            if presenter_button(ui, "back", "‹ Back", "Go back one tap") {
                act = Some(PresenterAct::Back);
            }
            if presenter_button(ui, "next", "Next ›", "Show the next tap") {
                act = Some(PresenterAct::Next);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if presenter_button(
                    ui,
                    "swap",
                    "Swap screens",
                    "Move the slides to the next screen",
                ) {
                    act = Some(PresenterAct::Swap);
                }
            });
        });
        ui.add_space(cl::space::S2);

        // The beat list: one chip per step, the active one lit; tap one to
        // go straight there.
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(here.name.as_str())
                    .monospace()
                    .small()
                    .color(cl::ink::SUBTLE),
            );
            for s in 0..here.steps {
                let id = self
                    .beat_at(self.index, s)
                    .map(|b| b.id.clone())
                    .unwrap_or_else(|| format!("step {s}"));
                let active = s == self.step;
                let chip = ui.add(
                    egui::Button::new(RichText::new(id).monospace().small().color(if active {
                        SPEC.tone.color()
                    } else {
                        cl::ink::MUTED
                    }))
                    .frame(false),
                );
                ui.pilot_track(
                    &chip,
                    NodeMetadata::new(
                        PilotId::new("present.presenter")
                            .child(&PilotKey::new(format!("beat/{s}"))),
                        egui_pilot_ai::protocol::Role::Button,
                        "Go to this tap",
                    ),
                );
                if cl::tip(chip, "Go straight to this tap").clicked() && !active {
                    act = Some(PresenterAct::Jump(self.index, s));
                }
            }
        });
        ui.add_space(cl::space::S3);

        // The ACTIVE CUE — the line to land, verbatim and big.
        match self.beat_at(self.index, self.step) {
            Some(beat) => {
                ui.label(
                    RichText::new(beat.cue.as_str())
                        .size(26.0)
                        .strong()
                        .color(cl::ink::STRONG),
                );
                if let Some(note) = &beat.note {
                    ui.add_space(cl::space::S1);
                    ui.label(RichText::new(note.as_str()).italics().color(cl::ink::MUTED));
                }
            }
            None => {
                ui.label(
                    RichText::new(format!("no script for this slide — {}", here.name))
                        .color(cl::ink::MUTED),
                );
            }
        }
        ui.add_space(cl::space::S3);

        ui.label(RichText::new("UP NEXT").small().color(cl::ink::SUBTLE));
        let next = ui.add(
            egui::Button::new(RichText::new(self.up_next()).color(cl::ink::BASE)).frame(false),
        );
        ui.pilot_track(
            &next,
            NodeMetadata::new(
                PilotId::new("present.presenter").child(&PilotKey::new("up-next")),
                egui_pilot_ai::protocol::Role::Button,
                "Up next",
            ),
        );
        if cl::tip(next, "Go on to this").clicked() {
            act = Some(PresenterAct::Next);
        }
        ui.add_space(cl::space::S3);

        // The prompter prose — the script body, inert by law.
        if let Some(script) = &here.script {
            if !script.body.trim().is_empty() {
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(script.body.as_str())
                                .small()
                                .color(cl::ink::BASE),
                        );
                    });
            }
        }
        // The clock ticks even between beats.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
        act
    }
}

/// This machine's name — the key its remembered answer is kept under, so a
/// portable app opened on another machine never borrows this one's screens.
fn machine() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "this-machine".into())
}

/// The show's own window, once its display is decided (R314).
#[derive(Debug, Clone, PartialEq)]
struct ShowPlace {
    /// Its display's place in the system's list.
    index: usize,
    /// Who that display is, so a reshuffled list still finds it.
    identity: String,
    /// The window system's number for the display the window is asked for
    /// (`with_monitor`). The same as `index` on Windows; on Linux winit and
    /// xcap number displays differently, so it is found by looking (R315).
    monitor: usize,
    /// Monitor numbers tried for this display so far.
    tried: usize,
    /// Frames to wait before looking where the window landed.
    settle_in: u8,
    /// The window is on its display (or cannot be told apart from it).
    settled: bool,
}

impl ShowPlace {
    /// Frames for a move or a full-screen change to take effect.
    const SETTLE_FRAMES: u8 = 20;

    fn on(index: usize, identity: String) -> Self {
        Self {
            index,
            identity,
            monitor: index,
            tried: 0,
            settle_in: Self::SETTLE_FRAMES,
            settled: false,
        }
    }

    /// Aim at another display: start from its own number again.
    fn aim(&mut self, index: usize, identity: String) {
        *self = Self::on(index, identity);
    }

    /// Where the window landed, once it has settled: keep it, or try the
    /// next monitor number (R315). `count` is how many displays there are.
    fn landed(&mut self, landing: screens::Landing, count: usize) {
        if self.settled {
            return;
        }
        if self.settle_in > 0 {
            self.settle_in -= 1;
            return;
        }
        match landing {
            screens::Landing::On(i) if i != self.index && self.tried + 1 < count => {
                self.tried += 1;
                self.monitor = (self.monitor + 1) % count;
                self.settle_in = Self::SETTLE_FRAMES;
            }
            screens::Landing::On(i) if i != self.index => {
                // Every number tried: go back to the first guess and stay.
                self.monitor = self.index;
                self.settled = true;
            }
            _ => self.settled = true,
        }
    }
}

/// A question waiting on the operator, over the app's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asking {
    /// Two displays: show it on the other one?
    Two {
        here: usize,
        other: usize,
        remember: bool,
    },
    /// Three or more: which one? `chosen` is the tile picked so far.
    Pick { here: usize, chosen: usize },
}

impl Asking {
    fn here(self) -> usize {
        match self {
            Self::Two { here, .. } | Self::Pick { here, .. } => here,
        }
    }
}

/// What the operator answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// Show it on this display.
    On(usize),
    /// Not now: the run stops.
    Cancel,
}

/// What the "Now showing" card asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NowAct {
    Script,
    Swap,
    Stop,
}

pub struct PresentHub {
    fabric: Fabric,
    /// Run asks from other hubs (RL) — drained every frame.
    commands: DeckCommandReceiver,
    deck: Option<dpl_deck::DeckHost>,
    /// What is running — the presenter builds from it.
    showing: Option<Showing>,
    presenter: Option<Presenter>,
    /// Harness only: render the presenter surface in the MAIN viewport
    /// (the screenshot harness captures only that window).
    presenter_panel: bool,
    /// Where the presenter's window opens: beside the app's, once per run.
    presenter_at: Option<egui::Pos2>,
    /// The last open failure, shown honestly on the picker.
    error: Option<String>,
    /// A run that waits for this frame's displays to decide where it goes.
    deciding: bool,
    asking: Option<Asking>,
    /// The show's own window — every real run has one.
    show: Option<ShowPlace>,
    /// The harness's show (`--present`, `--run-lesson`): drawn in the app's
    /// window, full-bleed, at the window's real size.
    inline: bool,
    /// The displays as last read, and when (the frame clock, seconds).
    displays: Vec<screens::Display>,
    displays_read: f64,
    /// Harness only (`--displays`): this list stands in for the system's,
    /// and the show opens as an ordinary window, never the whole screen.
    injected: Option<Vec<screens::Display>>,
    /// The remembered two-screen answer's display name, read once.
    kept_name: Option<Option<String>>,
}

impl PresentHub {
    pub fn new(fabric: Fabric) -> Self {
        let commands = fabric.subscribe_deck_commands();
        Self {
            fabric,
            commands,
            deck: None,
            showing: None,
            presenter: None,
            presenter_panel: false,
            presenter_at: None,
            error: None,
            deciding: false,
            asking: None,
            show: None,
            inline: false,
            displays: Vec::new(),
            displays_read: f64::NEG_INFINITY,
            injected: None,
            kept_name: None,
        }
    }

    /// Harness only (`--displays`): stand a display list in for the
    /// system's, so scenarios prove one, two and three displays on any
    /// machine (`screens::parse` reads the words).
    pub fn inject_displays(&mut self, spec: &str) -> Result<(), String> {
        self.injected = Some(screens::parse(spec)?);
        Ok(())
    }

    /// Run a lesson by its id (the `--run-lesson` harness path), from its
    /// first card, in the app's window (shots keep their real window size).
    pub fn run_lesson(&mut self, id: &str) {
        self.run(Showing::Lesson(id.to_owned()), 0, false);
    }

    /// Open a show by its episode id, `show/episode`, or `template/<id>`
    /// (the picker-badge vocabulary; also the `--present` harness path).
    /// The union lists content first, so a real show wins a bare-id
    /// collision with a template. Unknown ids degrade to the picker.
    pub fn open_show(&mut self, id: &str) {
        let entries = dpl_doc::all_episodes(&dpl_roots::content_root());
        let Some(entry) = entries.iter().find(|e| {
            e.id == id
                || e.show
                    .as_deref()
                    .is_some_and(|s| format!("{s}/{}", e.id) == id)
                || (e.show.is_none() && format!("template/{}", e.id) == id)
        }) else {
            return;
        };
        let dir = entry.dir.clone();
        self.run(Showing::Episode(dir), 0, false);
    }

    /// Harness (R323 part 5): tap block `id` of the open show's card on
    /// its first frame, through the same dispatch a real tap takes.
    pub fn tap_drill(&mut self, id: &str) {
        if let Some(deck) = self.deck.as_mut() {
            deck.tap_block(id);
        }
    }

    /// Harness (D4 proofs): open the presenter in PANEL mode and walk
    /// the deck `n` beats through its real key path.
    pub fn presenter_drill(&mut self, n: usize) {
        self.presenter_panel = true;
        self.toggle_presenter();
        if let Some(deck) = self.deck.as_mut() {
            for _ in 0..n {
                deck.press(egui::Key::ArrowRight);
            }
        }
    }

    fn toggle_presenter(&mut self) {
        if self.presenter.is_some() {
            self.presenter = None;
            return;
        }
        let Some(showing) = self.showing.clone() else {
            return;
        };
        // Subscribe FIRST, then ask for the snapshot — a receiver only
        // hears traffic after it subscribes.
        let rx = self.fabric.subscribe_deck();
        match Presenter::open(&showing, &dpl_roots::content_root(), rx) {
            Ok(p) => {
                self.presenter = Some(p);
                if let Some(deck) = &self.deck {
                    deck.publish_position();
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// RUN (RL): open `showing` at card `start`. With `take_screen` (every
    /// real Run), the displays decide where the show's own window goes
    /// (R314); the harness paths draw it in the app's window instead.
    fn run(&mut self, showing: Showing, start: usize, take_screen: bool) {
        let root = dpl_roots::content_root();
        let looks = dpl_doc::Looks::load(&root);
        match dpl_deck::DeckHost::open(&showing, &root, looks, start) {
            Ok(mut host) => {
                host.wire_fabric(self.fabric.clone());
                let was_inline = self.inline;
                self.deck = Some(host);
                self.showing = Some(showing);
                self.presenter = None;
                self.presenter_at = None;
                self.error = None;
                self.show = None;
                self.asking = None;
                self.deciding = take_screen;
                self.inline = !take_screen;
                if self.inline != was_inline {
                    self.fabric
                        .publish_shell(ShellEvent::FullBleedRequest(self.inline));
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn close_deck(&mut self) {
        if self.inline {
            self.fabric
                .publish_shell(ShellEvent::FullBleedRequest(false));
        }
        self.deck = None;
        self.presenter = None;
        self.presenter_at = None;
        self.showing = None;
        self.show = None;
        self.asking = None;
        self.deciding = false;
        self.inline = false;
    }

    /// Run asks from other hubs: the latest one wins.
    fn drain_commands(&mut self) {
        let mut ask = None;
        while let Ok(command) = self.commands.try_recv() {
            ask = Some(command);
        }
        if let Some(DeckCommand::Run { target, start }) = ask {
            let showing = match target {
                RunTarget::Lesson(id) => Showing::Lesson(id),
                RunTarget::Episode(dir) => Showing::Episode(dir),
            };
            self.run(showing, start, true);
        }
    }

    /// Read the displays: the system's, or the harness's stand-ins.
    fn read_displays(&mut self, now: f64) {
        self.displays = match &self.injected {
            Some(list) => list.clone(),
            None => screens::system(),
        };
        self.displays_read = now;
    }

    /// The display the app's own window is on: the one holding the
    /// window's centre, in the system's pixels.
    fn here(&self, ctx: &egui::Context) -> usize {
        let centre = ctx.input(|i| {
            let viewport = i.viewport();
            viewport.outer_rect.map(|rect| {
                rect.center().to_vec2() * viewport.native_pixels_per_point.unwrap_or(1.0)
            })
        });
        match centre {
            Some(c) => screens::display_at(&self.displays, c.x, c.y),
            None => screens::display_at(&self.displays, f32::NAN, f32::NAN),
        }
    }

    /// Where a real run goes (R314), decided with this frame's displays.
    fn decide(&mut self, ctx: &egui::Context) {
        self.read_displays(ctx.input(|i| i.time));
        let here = self.here(ctx);
        self.settle(here);
    }

    /// One display: the show runs on it. Two: ask, unless an answer is
    /// remembered for exactly this pair. Three or more: the operator picks.
    fn settle(&mut self, here: usize) {
        self.deciding = false;
        let kept = screens::remembered(&screens::answers_file(), &machine(), &self.displays);
        match screens::decide(&self.displays, here, kept.as_deref()) {
            screens::Decision::Show(index) => self.open_show_on(index, here),
            screens::Decision::Ask { here, other } => {
                self.asking = Some(Asking::Two {
                    here,
                    other,
                    remember: false,
                });
            }
            screens::Decision::Pick { here } => {
                let chosen = (here + 1) % self.displays.len().max(1);
                self.asking = Some(Asking::Pick { here, chosen });
            }
        }
    }

    /// Give the show its own window on display `index`. On another display
    /// than the app's, the script opens at once beside the app (R288
    /// "script on laptop"); on the app's own display it waits for the
    /// show's Cue, so it never covers the slides.
    fn open_show_on(&mut self, index: usize, here: usize) {
        let identity = self
            .displays
            .get(index)
            .map(screens::Display::identity)
            .unwrap_or_default();
        self.show = Some(ShowPlace::on(index, identity));
        if index != here && self.presenter.is_none() {
            self.toggle_presenter();
        }
    }

    /// The operator answered the question over the app.
    fn answer(&mut self, answer: Answer) {
        let Some(asking) = self.asking.take() else {
            return;
        };
        match answer {
            Answer::Cancel => self.close_deck(),
            Answer::On(index) => {
                if let Asking::Two { remember: true, .. } = asking {
                    if let Some(chosen) = self.displays.get(index).cloned() {
                        let kept = dpl_roots::writable(&screens::answers_file()).and_then(|file| {
                            screens::remember(&file, &machine(), &self.displays, &chosen)
                        });
                        if let Err(e) = kept {
                            self.error = Some(format!("could not remember the answer: {e}"));
                        }
                        self.kept_name = None;
                    }
                }
                self.open_show_on(index, asking.here());
            }
        }
    }

    /// While a show has its own window: every 2 s, read the displays again.
    /// The show follows its display through a reshuffle, and comes home to
    /// the app's display — never lost off screen — when its display goes.
    fn watch_displays(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if self.show.is_none() || self.injected.is_some() || now - self.displays_read < 2.0 {
            return;
        }
        self.read_displays(now);
        let here = self.here(ctx);
        self.follow(here);
    }

    fn follow(&mut self, here: usize) {
        let Some(show) = self.show.as_mut() else {
            return;
        };
        let (index, came_home) = screens::follow(&self.displays, &show.identity, here);
        if index != show.index {
            let identity = show.identity.clone();
            show.aim(index, identity);
        }
        if came_home {
            let identity = self
                .displays
                .get(index)
                .map(screens::Display::identity)
                .unwrap_or_default();
            show.aim(index, identity);
            if let Some(p) = self.presenter.as_mut() {
                p.notice = Some("The other screen went away — the show is here now.".into());
            }
        }
    }

    /// Swap: the show moves on to the next display (the other one, with two).
    fn swap(&mut self) {
        let count = self.displays.len();
        if let Some(show) = self.show.as_mut() {
            if count >= 2 {
                let index = (show.index + 1) % count;
                show.aim(index, self.displays[index].identity());
            }
        }
    }

    /// What the presenter asked, done to the deck.
    fn apply(&mut self, act: Option<PresenterAct>) {
        let Some(act) = act else {
            return;
        };
        match act {
            PresenterAct::Swap => self.swap(),
            other => {
                if let Some(deck) = self.deck.as_mut() {
                    match other {
                        PresenterAct::Next => deck.next(),
                        PresenterAct::Back => deck.back(),
                        PresenterAct::Jump(index, step) => deck.jump(index, step),
                        PresenterAct::Swap => {}
                    }
                }
            }
        }
    }

    /// The question over the app (R314): two displays ask "show it on the
    /// other screen?" with "Remember my answer"; three or more show the
    /// displays as they are arranged, to pick one.
    fn ask_ui(&mut self, ctx: &egui::Context) {
        let Some(mut asking) = self.asking else {
            return;
        };
        let mut answer = None;
        let mut open_page = false;
        let displays = &self.displays;
        let modal = egui::Modal::new(egui::Id::unique("dpl_present_screens")).show(ctx, |ui| {
            ui.set_width(480.0);
            match &mut asking {
                Asking::Two {
                    here,
                    other,
                    remember,
                } => {
                    ui.label(
                        RichText::new("TWO SCREENS")
                            .small()
                            .color(SPEC.tone.color()),
                    );
                    ui.label(
                        RichText::new("Show it on the other screen?")
                            .heading()
                            .color(cl::ink::STRONG),
                    );
                    ui.label(
                        RichText::new("The app stays here, and the script opens beside it.")
                            .color(cl::ink::MUTED),
                    );
                    ui.add_space(cl::space::S3);
                    let there = displays.get(*other).map(screens::Display::label);
                    let there = there.unwrap_or_else(|| "the other screen".into());
                    if ask_button(
                        ui,
                        "other",
                        &format!("Show on {there}"),
                        "Put the slides full screen on that screen",
                    ) {
                        answer = Some(Answer::On(*other));
                    }
                    ui.add_space(cl::space::S2);
                    let mine = displays.get(*here).map(|d| d.name.clone());
                    let mine = mine.unwrap_or_else(|| "this screen".into());
                    if ask_button(
                        ui,
                        "here",
                        &format!("Show here ({mine})"),
                        "Put the slides full screen on this screen",
                    ) {
                        answer = Some(Answer::On(*here));
                    }
                    ui.add_space(cl::space::S3);
                    let check = ui.checkbox(remember, "Remember my answer");
                    let mut node = NodeMetadata::new(
                        PilotId::new("present.ask").child(&PilotKey::new("remember")),
                        egui_pilot_ai::protocol::Role::Checkbox,
                        "Remember my answer",
                    )
                    .value(if *remember { "on" } else { "off" })
                    .checked(*remember);
                    // A tick is a tap: the harness taps it like the operator.
                    node.actions
                        .push(egui_pilot_ai::protocol::ActionKind::Click);
                    ui.pilot_track(&check, node);
                    cl::tip(
                        check,
                        "Next time these two screens are connected, skip this question",
                    );
                    let link = ui.link(
                        RichText::new("You can change this on the Present page")
                            .small()
                            .color(cl::ink::SUBTLE),
                    );
                    ui.pilot_track(
                        &link,
                        NodeMetadata::new(
                            PilotId::new("present.ask").child(&PilotKey::new("change")),
                            egui_pilot_ai::protocol::Role::Link,
                            "Change this on the Present page",
                        ),
                    );
                    if cl::tip(link, "Open the Present page, where the answer is kept").clicked() {
                        open_page = true;
                    }
                }
                Asking::Pick { here, chosen } => {
                    ui.label(
                        RichText::new(format!("{} SCREENS", displays.len()))
                            .small()
                            .color(SPEC.tone.color()),
                    );
                    ui.label(
                        RichText::new("Which screen should show it?")
                            .heading()
                            .color(cl::ink::STRONG),
                    );
                    ui.label(
                        RichText::new("Tap one. The app stays where it is.").color(cl::ink::MUTED),
                    );
                    ui.add_space(cl::space::S3);
                    if let Some(picked) = arrangement(ui, displays, *here, *chosen) {
                        *chosen = picked;
                    }
                    ui.add_space(cl::space::S3);
                    let name = displays.get(*chosen).map(|d| d.name.clone());
                    let name = name.unwrap_or_else(|| "that screen".into());
                    if ask_button(
                        ui,
                        "go",
                        &format!("Show on {name}"),
                        "Put the slides full screen on the screen you picked",
                    ) {
                        answer = Some(Answer::On(*chosen));
                    }
                }
            }
            ui.add_space(cl::space::S2);
            if ask_button(ui, "cancel", "Not now", "Do not run the show") {
                answer = Some(Answer::Cancel);
            }
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(Answer::Cancel);
        }
        self.asking = Some(asking);
        if open_page {
            self.fabric.publish_shell(ShellEvent::NavigateRequest {
                route: Route {
                    hub: HUB,
                    sub: SHOWS,
                },
            });
        }
        if let Some(answer) = answer {
            self.answer(answer);
        }
    }

    /// The show's own window: full screen on its display (R314), or, for
    /// harness stand-in displays, an ordinary window at a real size.
    fn show_window(&mut self, ctx: &egui::Context) {
        let (Some(place), Some(deck)) = (self.show.as_ref(), self.deck.as_mut()) else {
            return;
        };
        let builder = egui::ViewportBuilder::default().with_title("DevPULSE Show");
        let builder = if self.injected.is_some() {
            builder.with_inner_size([960.0, 540.0])
        } else {
            builder.with_monitor(place.monitor).with_fullscreen(true)
        };
        let mut action = dpl_deck::DeckAction::None;
        let mut close = false;
        let mut seen: Option<([f32; 2], Option<[f32; 2]>)> = None;
        // Registered with the pilot as `present.show`, so a scenario can
        // see the show open, press its keys, and capture it.
        ctx.pilot_show_viewport_immediate(
            egui_pilot_ai::protocol::PilotViewportKey::new("present.show"),
            show_viewport(),
            builder,
            |ui, _class| {
                action = deck.ui(ui);
                close = ui.ctx().input(|i| i.viewport().close_requested());
                // Where the window is, in the system's pixels: its display's
                // size, and its corner when the system reports one.
                let ppp = ui.ctx().pixels_per_point();
                seen = ui.ctx().input(|i| {
                    let viewport = i.viewport();
                    viewport.monitor_size.map(|size| {
                        (
                            [size.x * ppp, size.y * ppp],
                            viewport.outer_rect.map(|r| [r.min.x * ppp, r.min.y * ppp]),
                        )
                    })
                });
            },
        );
        close |= ctx.pilot_take_viewport_close_request(show_viewport());
        if self.injected.is_none() {
            let count = self.displays.len();
            let landing = match seen {
                Some((size, corner)) => screens::landed_on(&self.displays, size, corner),
                None => screens::Landing::Unknown,
            };
            if let Some(place) = self.show.as_mut() {
                place.landed(landing, count);
            }
        }
        match action {
            dpl_deck::DeckAction::Exit => close = true,
            dpl_deck::DeckAction::TogglePresenter => self.toggle_presenter(),
            dpl_deck::DeckAction::None => {}
        }
        if close {
            self.close_deck();
        }
    }

    /// The teleprompter's own window, beside the app's (ruled 2026-11-29:
    /// "Keep a separate window"). The show's keys work from here too: they
    /// are forwarded to the deck, so the laptop drives the big screen.
    fn presenter_window(&mut self, ctx: &egui::Context) {
        if self.presenter_panel || self.deck.is_none() {
            return;
        }
        let Some(p) = self.presenter.as_mut() else {
            return;
        };
        if self.presenter_at.is_none() {
            self.presenter_at = ctx
                .input(|i| i.viewport().outer_rect)
                .map(|rect| rect.min + egui::vec2(48.0, 64.0));
        }
        let mut builder = egui::ViewportBuilder::default()
            .with_title("DevPULSE Presenter")
            .with_inner_size([560.0, 720.0]);
        if let Some(at) = self.presenter_at {
            builder = builder.with_position(at);
        }
        let mut close = false;
        let mut act = None;
        let mut keys = Vec::new();
        // Registered with the pilot as `present.presenter`, so a scenario
        // can see it open and tell it from the show.
        ctx.pilot_show_viewport_immediate(
            egui_pilot_ai::protocol::PilotViewportKey::new("present.presenter"),
            presenter_viewport(),
            builder,
            |ui, _class| {
                act = p.ui(ui);
                keys = dpl_deck::pressed_keys(ui.ctx());
                close = ui.ctx().input(|i| i.viewport().close_requested());
            },
        );
        close |= ctx.pilot_take_viewport_close_request(presenter_viewport());
        if close {
            self.presenter = None;
        }
        if let Some(deck) = self.deck.as_mut() {
            for key in keys {
                deck.press(key);
            }
        }
        self.apply(act);
    }

    /// While a show runs in its own window: what is on, where, and the
    /// controls — the app stays usable around it (R314).
    fn now_showing(&mut self, ui: &mut egui::Ui) {
        if self.deck.is_none() {
            return;
        }
        let Some(place) = self.show.clone() else {
            ui.label(
                RichText::new("Choosing a screen for the show…")
                    .small()
                    .color(cl::ink::SUBTLE),
            );
            ui.add_space(cl::space::S2);
            return;
        };
        let title = self
            .deck
            .as_ref()
            .map(|deck| deck.title().to_owned())
            .unwrap_or_default();
        let where_ = self
            .displays
            .get(place.index)
            .map(screens::Display::label)
            .unwrap_or_else(|| "this screen".into());
        let script_open = self.presenter.is_some();
        let can_swap = self.displays.len() >= 2;
        let mut act = None;
        cl::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width().min(560.0));
            ui.label(
                RichText::new("NOW SHOWING")
                    .small()
                    .color(SPEC.tone.color()),
            );
            ui.label(RichText::new(&title).strong().color(cl::ink::STRONG));
            ui.label(
                RichText::new(format!("on {where_}"))
                    .small()
                    .color(cl::ink::MUTED),
            );
            ui.add_space(cl::space::S2);
            ui.horizontal_wrapped(|ui| {
                let (label, tip) = if script_open {
                    ("Hide the script", "Close the teleprompter window")
                } else {
                    ("Show the script", "Open the teleprompter beside the app")
                };
                if now_button(ui, "script", label, tip) {
                    act = Some(NowAct::Script);
                }
                if can_swap
                    && now_button(
                        ui,
                        "swap",
                        "Swap screens",
                        "Move the slides to the next screen",
                    )
                {
                    act = Some(NowAct::Swap);
                }
                if now_button(ui, "stop", "Stop the show", "Close the show's window") {
                    act = Some(NowAct::Stop);
                }
            });
        });
        ui.add_space(cl::space::S3);
        match act {
            Some(NowAct::Script) => self.toggle_presenter(),
            Some(NowAct::Swap) => self.swap(),
            Some(NowAct::Stop) => self.close_deck(),
            None => {}
        }
    }

    /// The remembered two-screen answer, kept here (R314, ruled 2026-11-29:
    /// no Settings page; the question links here).
    fn screens_line(&mut self, ui: &mut egui::Ui) {
        let kept = self
            .kept_name
            .get_or_insert_with(|| screens::remembered_name(&screens::answers_file(), &machine()))
            .clone();
        let mut forget = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("With two screens:")
                    .small()
                    .color(cl::ink::SUBTLE),
            );
            match &kept {
                Some(name) => {
                    ui.label(
                        RichText::new(format!("Run always shows on {name}"))
                            .small()
                            .color(cl::ink::BASE),
                    );
                    let resp = ui.small_button("Ask each time");
                    ui.pilot_track(
                        &resp,
                        NodeMetadata::new(
                            PilotId::new("present.screens").child(&PilotKey::new("forget")),
                            egui_pilot_ai::protocol::Role::Button,
                            "Ask each time",
                        ),
                    );
                    if cl::tip(resp, "Forget the remembered screen; Run asks again").clicked() {
                        forget = true;
                    }
                }
                None => {
                    let resp = ui.label(
                        RichText::new("Run asks where to show it")
                            .small()
                            .color(cl::ink::BASE),
                    );
                    ui.pilot_track(
                        &resp,
                        NodeMetadata::new(
                            PilotId::new("present.screens").child(&PilotKey::new("asks")),
                            egui_pilot_ai::protocol::Role::Label,
                            "Run asks where to show it",
                        ),
                    );
                    cl::tip(
                        resp,
                        "Tick \"Remember my answer\" when Run asks, to stop asking",
                    );
                }
            }
        });
        if forget {
            let done = dpl_roots::writable(&screens::answers_file())
                .and_then(|file| screens::forget(&file, &machine()));
            if let Err(e) = done {
                self.error = Some(format!("could not forget the answer: {e}"));
            }
            self.kept_name = None;
        }
        ui.add_space(cl::space::S2);
    }

    fn picker(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("The shows — tap one to present it")
                .small()
                .color(cl::ink::SUBTLE),
        );
        if let Some(e) = &self.error {
            ui.label(
                RichText::new(format!("could not open the show: {e}"))
                    .small()
                    .color(SPEC.tone.color()),
            );
        }
        ui.add_space(cl::space::S2);
        let mut open: Option<PathBuf> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // The union (X3): the operator's content shows FIRST,
                // then the seed templates, labelled as such.
                let root = dpl_roots::content_root();
                for entry in dpl_doc::all_episodes(&root) {
                    let (title, count) = match dpl_doc::episode::summary(&entry.dir, &root) {
                        Some(summary) => {
                            let n = summary.cards();
                            (summary.title, n)
                        }
                        None => (entry.id.clone(), 0),
                    };
                    let badge = match &entry.show {
                        Some(show) => format!("{show}/{}", entry.id),
                        None => format!("template · {}", entry.id),
                    };
                    let resp = cl::card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width().min(560.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&title).strong().color(cl::ink::STRONG));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("Run ›").small().color(SPEC.tone.color()),
                                    );
                                    ui.label(
                                        RichText::new(format!("{count} slides"))
                                            .small()
                                            .color(cl::ink::SUBTLE),
                                    );
                                    ui.label(
                                        RichText::new(&badge)
                                            .monospace()
                                            .small()
                                            .color(cl::ink::SUBTLE),
                                    );
                                },
                            );
                        });
                    });
                    let resp = resp.response.interact(egui::Sense::click());
                    ui.pilot_track(
                        &resp,
                        NodeMetadata::new(
                            PilotId::new("present.shows").child(&PilotKey::new(&entry.id)),
                            egui_pilot_ai::protocol::Role::Button,
                            title.clone(),
                        ),
                    );
                    if cl::tip(resp, "Run this show").clicked() {
                        open = Some(entry.dir.clone());
                    }
                    ui.add_space(cl::space::S2);
                }
            });
        if let Some(dir) = open {
            self.run(Showing::Episode(dir), 0, true);
        }
    }
}

/// A full-width button in the question over the app: touch-sized, a
/// tooltip in plain words, a pilot id under `present.ask`.
fn ask_button(ui: &mut egui::Ui, key: &str, label: &str, tip: &str) -> bool {
    // The answer offered first (the other screen; the picked one) wears the
    // hub's tone, so the default reads at a glance.
    let primary = key == "other" || key == "go";
    let words = RichText::new(label).size(16.0).strong();
    let button = if primary {
        egui::Button::new(words.color(SPEC.tone.color()))
            .stroke(egui::Stroke::new(1.5, SPEC.tone.color()))
    } else {
        egui::Button::new(words)
    };
    let resp = ui.add_sized([ui.available_width(), 44.0], button);
    ui.pilot_track(
        &resp,
        NodeMetadata::new(
            PilotId::new("present.ask").child(&PilotKey::new(key)),
            egui_pilot_ai::protocol::Role::Button,
            label,
        ),
    );
    cl::tip(resp, tip).clicked()
}

/// A button on the "Now showing" card, under `present.now`.
fn now_button(ui: &mut egui::Ui, key: &str, label: &str, tip: &str) -> bool {
    let resp =
        ui.add(egui::Button::new(RichText::new(label).strong()).min_size(egui::vec2(0.0, 36.0)));
    ui.pilot_track(
        &resp,
        NodeMetadata::new(
            PilotId::new("present.now").child(&PilotKey::new(key)),
            egui_pilot_ai::protocol::Role::Button,
            label,
        ),
    );
    cl::tip(resp, tip).clicked()
}

/// The displays drawn the way the system arranges them, in proportion, to
/// tap one (three or more, R314). Returns the tile tapped this frame.
fn arrangement(
    ui: &mut egui::Ui,
    displays: &[screens::Display],
    here: usize,
    chosen: usize,
) -> Option<usize> {
    let (area, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 200.0),
        egui::Sense::hover(),
    );
    let left = displays.iter().map(|d| d.x).min().unwrap_or(0) as f32;
    let top = displays.iter().map(|d| d.y).min().unwrap_or(0) as f32;
    let right = displays
        .iter()
        .map(|d| d.x + d.width as i32)
        .max()
        .unwrap_or(1) as f32;
    let bottom = displays
        .iter()
        .map(|d| d.y + d.height as i32)
        .max()
        .unwrap_or(1) as f32;
    let scale =
        (area.width() / (right - left).max(1.0)).min(area.height() / (bottom - top).max(1.0));
    let used = egui::vec2((right - left) * scale, (bottom - top) * scale);
    let origin = area.center() - used / 2.0;
    let mut picked = None;
    for (i, d) in displays.iter().enumerate() {
        let tile = egui::Rect::from_min_size(
            origin + egui::vec2((d.x as f32 - left) * scale, (d.y as f32 - top) * scale),
            egui::vec2(d.width as f32 * scale, d.height as f32 * scale),
        )
        .shrink(3.0);
        let resp = ui.interact(
            tile,
            ui.scope_id().with(("display", i)),
            egui::Sense::click(),
        );
        let lit = i == chosen;
        let painter = ui.painter();
        painter.rect_filled(tile, 6.0, cl::surface::RAISED);
        painter.rect_stroke(
            tile,
            6.0,
            egui::Stroke::new(
                if lit { 2.0 } else { 1.0 },
                if lit {
                    SPEC.tone.color()
                } else {
                    cl::ink::SUBTLE
                },
            ),
            egui::StrokeKind::Inside,
        );
        let mut words = format!("{}\n{} × {}", d.name, d.width, d.height);
        if i == here {
            words.push_str("\nThis screen");
        }
        painter.text(
            tile.center(),
            egui::Align2::CENTER_CENTER,
            words,
            egui::FontId::proportional(12.0),
            if lit { cl::ink::STRONG } else { cl::ink::BASE },
        );
        ui.pilot_track(
            &resp,
            NodeMetadata::new(
                PilotId::new("present.pick").child(&PilotKey::new(format!("display/{i}"))),
                egui_pilot_ai::protocol::Role::Button,
                d.label(),
            )
            .value(if lit { "chosen" } else { "" }),
        );
        if cl::tip(resp, "Show it on this screen").clicked() {
            picked = Some(i);
        }
    }
    picked
}

/// The presenter's own OS window.
fn presenter_viewport() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("dpl_presenter")
}

/// The show's own OS window (R314).
fn show_viewport() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("dpl_show")
}

impl Hub for PresentHub {
    fn spec(&self) -> &'static HubSpec {
        &SPEC
    }

    /// Every frame, whatever the route: a Run asked from anywhere, the
    /// question over the app, the show's own window and the teleprompter's.
    fn windows(&mut self, ctx: &egui::Context) {
        self.drain_commands();
        if self.deciding {
            self.decide(ctx);
        }
        self.ask_ui(ctx);
        self.watch_displays(ctx);
        self.show_window(ctx);
        self.presenter_window(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, route: Route) {
        let _ = route; // one subroute — SHOWS is the whole hub.
                       // Harness panel mode (D4 proofs): the presenter surface owns the
                       // main well — the same pixels its own window would carry.
        if self.presenter_panel {
            if let Some(p) = self.presenter.as_mut() {
                let act = p.ui(ui);
                self.apply(act);
                return;
            }
        }
        // The harness's show, in this window at its real size.
        if self.inline {
            if let Some(deck) = self.deck.as_mut() {
                match deck.ui(ui) {
                    dpl_deck::DeckAction::Exit => self.close_deck(),
                    dpl_deck::DeckAction::TogglePresenter => self.toggle_presenter(),
                    dpl_deck::DeckAction::None => {}
                }
                return;
            }
        }
        self.now_showing(ui);
        self.screens_line(ui);
        self.picker(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch episode: slide "a" (1 step, scripted), slide "b"
    /// (2 steps - one reveal - scripted), slide "c" (1 step, NO script).
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("dpl-present-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let slide = |name: &str, reveals: Vec<String>| {
            let mut doc = dpl_doc::Slide::new("title@1");
            doc.blocks = vec![
                dpl_doc::Block::text("title", format!("slide {name}")),
                dpl_doc::Block::text("sub", "beat"),
            ];
            doc.reveals = reveals;
            dpl_doc::save(&dir.join(name), &doc).unwrap();
        };
        slide("a", vec![]);
        slide("b", vec!["sub".into()]);
        slide("c", vec![]);
        std::fs::write(
            dir.join("a").join(dpl_doc::script::SCRIPT_FILE),
            "---\nslideId: a\ntitle: A\nbeats:\n  - id: setup\n    cue: open strong\n---\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("b").join(dpl_doc::script::SCRIPT_FILE),
            "---\nslideId: b\ntitle: B\nbeats:\n  - id: setup\n    cue: set it up\n  - id: sub\n    cue: land the reveal\n    note: softly\n---\n",
        )
        .unwrap();
        let ep = dpl_doc::Episode {
            v: dpl_doc::SCHEMA_V,
            id: "t".into(),
            title: "Test show".into(),
            chapters: vec![dpl_doc::Chapter {
                id: "one".into(),
                title: "One".into(),
                slides: vec!["a".into(), "b".into(), "c".into()],
            }],
        };
        dpl_doc::save_episode(&dir, &ep).unwrap();
        dir
    }

    /// D4's whole loop headlessly: the deck publishes on its real key
    /// path, the presenter hears it over the fabric and resolves the
    /// scripted cue - one-way, typed, no reach-in.
    #[test]
    fn the_presenter_follows_the_deck_over_the_fabric() {
        let dir = scratch("sync");
        let fabric = Fabric::new();
        let showing = Showing::Episode(dir);
        let mut deck = dpl_deck::DeckHost::open(
            &showing,
            Path::new("/nowhere"),
            dpl_doc::Looks::builtin_only(),
            0,
        )
        .unwrap();
        deck.wire_fabric(fabric.clone());
        let mut p =
            Presenter::open(&showing, Path::new("/nowhere"), fabric.subscribe_deck()).unwrap();
        deck.publish_position();
        p.drain();
        assert_eq!((p.index, p.step), (0, 0));
        assert_eq!(p.beat_at(0, 0).unwrap().cue, "open strong");

        deck.press(egui::Key::ArrowRight); // -> b/setup
        deck.press(egui::Key::ArrowRight); // -> b/sub
        p.drain();
        assert_eq!((p.index, p.step), (1, 1), "the latest beat wins");
        let beat = p.beat_at(p.index, p.step).unwrap();
        assert_eq!(beat.cue, "land the reveal");
        assert_eq!(beat.note.as_deref(), Some("softly"));
    }

    #[test]
    fn up_next_walks_beats_then_slides_then_ends_honestly() {
        let dir = scratch("upnext");
        let fabric = Fabric::new();
        let mut p = Presenter::open(
            &Showing::Episode(dir),
            Path::new("/nowhere"),
            fabric.subscribe_deck(),
        )
        .unwrap();
        // At a/setup: next is b's opening cue (a has one step), b named by
        // its own words.
        assert_eq!(p.up_next(), "slide b \u{2014} set it up");
        // At b/setup: the next beat on the SAME slide.
        (p.index, p.step) = (1, 0);
        assert_eq!(p.up_next(), "sub \u{2014} land the reveal");
        // At b/sub: c follows, unscripted - its name, honestly.
        (p.index, p.step) = (1, 1);
        assert_eq!(p.up_next(), "slide c");
        // At c: nothing follows.
        (p.index, p.step) = (2, 0);
        assert_eq!(p.up_next(), "end of show");
        // c is unscripted - the active cue degrades honestly too.
        assert!(p.beat_at(2, 0).is_none());
    }

    /// RL "presenter drives": what the presenter asks moves the deck, and
    /// the deck's beat comes back to the presenter over the fabric.
    #[test]
    fn the_presenter_drives_the_deck_and_hears_it_back() {
        let dir = scratch("drive");
        let fabric = Fabric::new();
        let mut hub = PresentHub::new(fabric.clone());
        hub.run(Showing::Episode(dir), 0, false);
        hub.toggle_presenter();
        assert!(hub.presenter.is_some());
        let at = |hub: &PresentHub| hub.deck.as_ref().unwrap().position();
        hub.apply(Some(PresenterAct::Next));
        assert_eq!((at(&hub).index, at(&hub).step), (1, 0));
        hub.apply(Some(PresenterAct::Jump(1, 1)));
        assert_eq!((at(&hub).index, at(&hub).step), (1, 1));
        hub.apply(Some(PresenterAct::Back));
        assert_eq!((at(&hub).index, at(&hub).step), (1, 0));
        let p = hub.presenter.as_mut().unwrap();
        p.drain();
        assert_eq!((p.index, p.step), (1, 0), "the presenter follows");
        // Swap moves the show on to the other display.
        hub.inject_displays("Laptop:1920x1080@0,0*;TV:3840x2160@1920,0")
            .unwrap();
        hub.read_displays(0.0);
        hub.open_show_on(1, 0);
        hub.apply(Some(PresenterAct::Swap));
        assert_eq!(hub.show.as_ref().unwrap().index, 0);
        hub.apply(Some(PresenterAct::Swap));
        assert_eq!(hub.show.as_ref().unwrap().index, 1);
    }

    /// A run asked from another hub opens here, at the card it names, and
    /// waits for the frame's displays to decide where it goes (R314).
    #[test]
    fn a_run_ask_from_another_hub_opens_the_show() {
        let dir = scratch("ask");
        let fabric = Fabric::new();
        let mut hub = PresentHub::new(fabric.clone());
        fabric.publish_deck_command(DeckCommand::Run {
            target: RunTarget::Episode(dir),
            start: 2,
        });
        hub.drain_commands();
        assert_eq!(hub.deck.as_ref().unwrap().position().index, 2);
        assert!(hub.deciding, "the displays decide where it goes");
        assert!(!hub.inline, "a real run gets its own window");
        assert!(
            hub.presenter.is_none(),
            "nothing opens before the screen is known"
        );
    }

    /// R314 on one display: the show runs there, and the script waits for
    /// Cue rather than covering the slides.
    #[test]
    fn one_display_runs_the_show_there() {
        let mut hub = PresentHub::new(Fabric::new());
        hub.inject_displays("Laptop:1920x1080@0,0*").unwrap();
        hub.run(Showing::Episode(scratch("one")), 0, true);
        hub.read_displays(0.0);
        hub.settle(0);
        assert_eq!(hub.asking, None, "one display never asks");
        assert_eq!(hub.show.as_ref().unwrap().index, 0);
        assert!(hub.presenter.is_none(), "the script waits for Cue");
    }

    /// R314 on two displays: the app asks, offering the other screen
    /// first; showing there opens the script beside the app; "Not now"
    /// stops the run.
    #[test]
    fn two_displays_ask_and_the_answer_places_the_show() {
        let mut hub = PresentHub::new(Fabric::new());
        hub.inject_displays("Laptop:1920x1080@0,0*;Studio TV:3840x2160@1920,0")
            .unwrap();
        hub.run(Showing::Episode(scratch("two")), 0, true);
        hub.read_displays(0.0);
        hub.settle(0);
        assert_eq!(
            hub.asking,
            Some(Asking::Two {
                here: 0,
                other: 1,
                remember: false
            })
        );
        assert!(hub.show.is_none(), "nothing shows until the answer");
        hub.answer(Answer::On(1));
        assert_eq!(hub.asking, None);
        assert_eq!(hub.show.as_ref().unwrap().index, 1);
        assert!(hub.presenter.is_some(), "the script opens beside the app");

        hub.run(Showing::Episode(scratch("two-cancel")), 0, true);
        hub.settle(0);
        hub.answer(Answer::Cancel);
        assert!(hub.deck.is_none(), "Not now stops the run");
        assert!(hub.show.is_none());
    }

    /// R314 on three or more: the operator picks, starting from a display
    /// other than the app's.
    #[test]
    fn three_displays_let_the_operator_pick() {
        let mut hub = PresentHub::new(Fabric::new());
        hub.inject_displays("A:1920x1080@0,0*;B:1920x1080@1920,0;C:1280x720@3840,0")
            .unwrap();
        hub.run(Showing::Episode(scratch("three")), 0, true);
        hub.read_displays(0.0);
        hub.settle(0);
        assert_eq!(hub.asking, Some(Asking::Pick { here: 0, chosen: 1 }));
        hub.answer(Answer::On(2));
        assert_eq!(hub.show.as_ref().unwrap().index, 2);
    }

    /// The show's display goes away mid-show: the show comes home to the
    /// app's display, and the script says so once.
    #[test]
    fn a_lost_display_brings_the_show_home() {
        let mut hub = PresentHub::new(Fabric::new());
        hub.inject_displays("Laptop:1920x1080@0,0*;Studio TV:3840x2160@1920,0")
            .unwrap();
        hub.run(Showing::Episode(scratch("lost")), 0, true);
        hub.read_displays(0.0);
        hub.settle(0);
        hub.answer(Answer::On(1));
        hub.inject_displays("Laptop:1920x1080@0,0*").unwrap();
        hub.read_displays(1.0);
        hub.follow(0);
        assert_eq!(hub.show.as_ref().unwrap().index, 0);
        assert!(hub.presenter.as_ref().unwrap().notice.is_some());
    }

    /// R315: on Linux the window system numbers displays differently, so
    /// the show looks where it landed and tries the next number until it is
    /// on its display; on Windows the first number is right and nothing
    /// moves. Twins it cannot tell apart are left where they are.
    #[test]
    fn the_show_finds_its_display_by_looking() {
        let settle = |place: &mut ShowPlace, landing, count| {
            for _ in 0..=ShowPlace::SETTLE_FRAMES {
                place.landed(landing, count);
            }
        };
        // Windows: landed on the chosen display at once.
        let mut place = ShowPlace::on(1, "TV|3840x2160".into());
        settle(&mut place, screens::Landing::On(1), 2);
        assert!(place.settled);
        assert_eq!(place.monitor, 1);
        // Linux: number 1 is the laptop there; the next number is the TV.
        let mut place = ShowPlace::on(1, "TV|3840x2160".into());
        settle(&mut place, screens::Landing::On(0), 3);
        assert!(!place.settled);
        assert_eq!(place.monitor, 2, "the next number is tried");
        settle(&mut place, screens::Landing::On(1), 3);
        assert!(place.settled);
        assert_eq!(place.monitor, 2);
        // Never found: every number tried, then back to the first guess.
        let mut place = ShowPlace::on(0, "TV|3840x2160".into());
        settle(&mut place, screens::Landing::On(1), 2);
        settle(&mut place, screens::Landing::On(1), 2);
        assert!(place.settled);
        assert_eq!(place.monitor, 0);
        // Twins with no corner: left where they are.
        let mut place = ShowPlace::on(1, "Twin|1920x1080".into());
        settle(&mut place, screens::Landing::Ambiguous, 2);
        assert!(place.settled);
        assert_eq!(place.monitor, 1);
    }
}
