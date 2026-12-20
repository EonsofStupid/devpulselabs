//! Storage is selected before anything that could open or write library data.
//!
//! A computer with no library opens one by itself (`open-and-browse`, #386):
//! `ready` makes it in the program's own `library\`, and when old-layout
//! folders sit beside the program these pages bring them in first, showing
//! the copy. Nothing asks where the library should live; it can go anywhere
//! later, from the Library card. ST2a: these pages are the first stage of the
//! app's one window, and a library that isn't connected is looked for every
//! two seconds and opens by itself. ST3: a move asked for last session runs
//! here, before the library opens.

use dpl_coldlight::{self as cl, Fluid};
use dpl_files::{folder_name, FilePick, Picked};
use dpl_roots::Publish;
use egui_pilot_ai::protocol::Role;
use egui_pilot_ai::{NodeMetadata, PilotId, PilotKey, UiPilotExt};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::Duration;

/// The name a library takes when DevPULSE makes it by itself.
const FIRST_LIBRARY: &str = "My library";

/// Open the configured library, if it is there. `main` asks before any
/// window, and the pages below ask again when the person chooses.
///
/// A computer with no library gets one in the program's own folder, with no
/// question. Old folders beside the program are brought in by the pages
/// instead, so the copy can be seen.
pub fn ready() -> Result<(), String> {
    let layout = match dpl_roots::initialize() {
        Ok(layout) => layout,
        Err(_) if dpl_roots::needs_setup() && dpl_roots::legacy_source().is_none() => {
            let program = dpl_roots::program_folder()?;
            let home = program.join("library");
            dpl_roots::setup_imported(&program, FIRST_LIBRARY, Publish::New).map_err(|error| {
                format!(
                    "DevPULSE couldn't make your library in {}: {error}",
                    home.display()
                )
            })?;
            tracing::info!(library = %home.display(), "no library yet: one was made with the program");
            dpl_roots::initialize()?
        }
        Err(error) => return Err(error),
    };
    if let Some(notice) = dpl_roots::notice() {
        tracing::warn!(%notice, "library opened");
    }
    dpl_roots::ensure_rings()?;
    tracing::info!(
        library = %layout.library.display(),
        content = %layout.content.display(),
        assets = %layout.assets.display(),
        userdata = %layout.userdata.display(),
        "library ready"
    );
    Ok(())
}

/// The library pages: the first start's copy, the choice when no library
/// could be made, the Disconnected page and the honest retry. `main` shows
/// them until `opened`.
pub struct Startup {
    /// Where `roots.toml` goes, and the program's own `library\`.
    program: PathBuf,
    opened: bool,
    /// No library is open and none could be made by itself, or the person
    /// is choosing another from the Disconnected page.
    setup: bool,
    /// The configured library while it isn't connected (ST2a).
    away: Option<dpl_roots::Status>,
    /// Choosing another library from the Disconnected page: the choice
    /// replaces `roots.toml` once it finishes.
    switching: bool,
    /// What Locate… found in the folder the person browsed to.
    located: Option<Result<dpl_roots::Located, String>>,
    /// Set by the watch's thread when the library is back.
    found: Arc<AtomicBool>,
    watch: Option<dpl_roots::Watch>,
    ctx: egui::Context,
    error: Option<String>,
    /// The folder browser this page opened, and what its answer is for.
    pick: Option<(PagePick, FilePick)>,
    /// The program folder's old folders, coming in at the first start.
    bring: Option<Moving>,
    /// ST3: the library moving where the operator chose, before it opens.
    relocating: Option<Relocating>,
    /// Opens the library once it is chosen: `ready`, outside tests.
    open: fn() -> Result<(), String>,
    screenshot: Option<PathBuf>,
    shot_frame: u32,
    frames: u32,
}

/// What a folder chosen on these pages is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PagePick {
    /// Where the library that isn't connected is now.
    Locate,
    /// A folder for the library: one that holds a library opens it; an
    /// empty one gets a new library.
    Library,
}

struct Moving {
    progress: Arc<dpl_roots::MoveProgress>,
    done: mpsc::Receiver<Result<(), String>>,
}

/// ST3 (ruled 2026-10-31, "Restart, copy, then open"): the move asked for
/// last session, running on its own thread while this page shows it.
struct Relocating {
    to: PathBuf,
    progress: Arc<dpl_roots::MoveProgress>,
    /// A note about the old copy when there is one, or why nothing moved.
    done: mpsc::Receiver<Result<Option<String>, String>>,
    /// How it ended, kept on the page when there is something to read.
    outcome: Option<Result<Option<String>, String>>,
}

/// Copy the program folder's old folders into its own `library\` (R291's
/// default place) and open it: a copy, checked file by file; the old
/// folders are only read.
fn bring_in(program: &Path, source: &Path, ctx: &egui::Context) -> Result<Moving, String> {
    let plan = dpl_roots::plan_move(source, &program.join("library"))?;
    tracing::info!(
        from = %plan.source.display(),
        into = %plan.library.display(),
        files = plan.files(),
        "bringing in the old folders at the first start"
    );
    let progress = Arc::new(dpl_roots::MoveProgress::default());
    let (send, done) = mpsc::channel();
    let (program, counters, ctx) = (program.to_path_buf(), Arc::clone(&progress), ctx.clone());
    std::thread::spawn(move || {
        let result = dpl_roots::bring_in(
            &program,
            &plan.source,
            &plan.library,
            FIRST_LIBRARY,
            &counters,
            Publish::New,
        )
        .map(|_| ());
        let _ = send.send(result);
        ctx.request_repaint();
    });
    Ok(Moving { progress, done })
}

/// Bytes in the plainest unit that reads well.
pub(crate) fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["bytes", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} bytes")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// A full-width touch button with its label centred, greyed out when not
/// `enabled`.
fn wide(ui: &mut egui::Ui, fluid: Fluid, enabled: bool, button: egui::Button) -> egui::Response {
    let size = [ui.available_width(), fluid.tap_min()];
    ui.add_enabled_ui(enabled, |ui| ui.add_sized(size, button))
        .inner
}

/// A Disconnected-page control, named for EguiPilotAI.
fn track(ui: &mut egui::Ui, response: &egui::Response, key: &str, role: Role, name: &str) {
    ui.pilot_track(
        response,
        NodeMetadata::new(
            PilotId::new("library.away").child(&PilotKey::new(key)),
            role,
            name,
        ),
    );
}

pub(crate) fn files(count: u64) -> String {
    if count == 1 {
        "1 file".into()
    } else {
        format!("{count} files")
    }
}

/// A copy's title, what it is doing, and how far it has got, by bytes so a
/// big video moves the bar: copying is the first half, checking the second.
fn copy_progress(ui: &mut egui::Ui, fluid: Fluid, title: &str, progress: &dpl_roots::MoveProgress) {
    let total_files = progress.total_files.load(Ordering::Relaxed);
    let total_bytes = progress.total_bytes.load(Ordering::Relaxed);
    let copied = progress.copied_files.load(Ordering::Relaxed);
    let copied_bytes = progress.copied_bytes.load(Ordering::Relaxed);
    let checked_bytes = progress.checked_bytes.load(Ordering::Relaxed);
    let whole = total_bytes.max(1) as f32;
    let (line, fraction) = if total_files == 0 {
        ("Looking through your files…".to_owned(), 0.0)
    } else if copied < total_files {
        (
            format!(
                "Copying {} of {} ({copied} of {})…",
                size(copied_bytes),
                size(total_bytes),
                files(total_files)
            ),
            copied_bytes as f32 / whole / 2.0,
        )
    } else {
        (
            format!(
                "Checking every file, byte for byte: {} of {}…",
                size(checked_bytes),
                size(total_bytes)
            ),
            0.5 + checked_bytes as f32 / whole / 2.0,
        )
    };
    ui.label(
        egui::RichText::new(title)
            .size(fluid.fs_h1())
            .color(cl::ink::STRONG),
    );
    ui.add_space(fluid.sp_3());
    ui.label(egui::RichText::new(line).size(fluid.fs_body_lg()));
    ui.add(egui::ProgressBar::new(fraction));
}

impl Startup {
    /// ST3: the move asked for last session, started at once. Nothing else
    /// runs: no watch, no other page, until it ends.
    pub fn moving(to: PathBuf, ctx: &egui::Context) -> Self {
        let mut startup = Self::pages(ctx, false, None, None);
        let progress = Arc::new(dpl_roots::MoveProgress::default());
        let (send, done) = mpsc::channel();
        let (counters, repaint) = (Arc::clone(&progress), ctx.clone());
        std::thread::spawn(move || {
            let result = dpl_roots::run_pending_move(&counters).map(|moved| {
                tracing::info!(
                    library = %moved.layout.library.display(),
                    old = %moved.old.display(),
                    "library moved; the old copy is kept"
                );
                moved.note
            });
            let _ = send.send(result);
            repaint.request_repaint();
        });
        startup.relocating = Some(Relocating {
            to,
            progress,
            done,
            outcome: None,
        });
        startup
    }

    /// Something the page must say besides why the library didn't open.
    pub fn say(mut self, notice: Option<String>) -> Self {
        self.error = match (self.error.take(), notice) {
            (Some(error), Some(notice)) => Some(format!("{error} {notice}")),
            (error, notice) => error.or(notice),
        };
        self
    }

    /// `error` is why the library didn't open. With no library and old
    /// folders beside the program, their copy starts at once.
    pub fn new(error: String, ctx: &egui::Context) -> Self {
        let setup = dpl_roots::needs_setup();
        let away = dpl_roots::status();
        let linked = away.as_ref().is_some_and(|status| status.linked);
        let legacy = dpl_roots::legacy_source().filter(|_| setup);
        // The Disconnected page says it plainly, and the first start's copy
        // says what it does; anything else is shown.
        let error = (!linked && legacy.is_none()).then_some(error);
        let mut startup = Self::pages(ctx, setup, away, error);
        if let Some(source) = legacy {
            match bring_in(&startup.program, &source, ctx) {
                Ok(moving) => startup.bring = Some(moving),
                Err(error) => {
                    startup.error = Some(format!("Your folders couldn't be brought in: {error}"));
                }
            }
        }
        if !setup {
            startup.look();
        }
        startup
    }

    fn pages(
        ctx: &egui::Context,
        setup: bool,
        away: Option<dpl_roots::Status>,
        error: Option<String>,
    ) -> Self {
        let args: Vec<String> = std::env::args().collect();
        let argument = |name: &str| {
            args.iter()
                .position(|arg| arg == name)
                .and_then(|index| args.get(index + 1))
        };
        Self {
            program: dpl_roots::program_folder().unwrap_or_default(),
            opened: false,
            setup,
            away,
            switching: false,
            located: None,
            found: Arc::new(AtomicBool::new(false)),
            watch: None,
            ctx: ctx.clone(),
            error,
            pick: None,
            bring: None,
            relocating: None,
            open: ready,
            screenshot: argument("--screenshot").map(PathBuf::from),
            shot_frame: argument("--shot-frame")
                .and_then(|value| value.parse().ok())
                .unwrap_or(6),
            frames: 0,
        }
    }

    /// ST3's page: the move's progress, then the library opens. A note about
    /// the old copy, or why nothing moved, stays on the page until Open my
    /// library is tapped.
    fn relocating(&mut self, ui: &mut egui::Ui, fluid: Fluid) {
        let Some(run) = self.relocating.as_mut() else {
            return;
        };
        let node = |key: &str| PilotId::new("library.moving").child(&PilotKey::new(key));
        if run.outcome.is_none() {
            copy_progress(ui, fluid, "Moving your library", &run.progress);
            let to = ui.label(
                egui::RichText::new(format!("To {}", run.to.display()))
                    .size(fluid.fs_body())
                    .color(cl::ink::MUTED),
            );
            ui.pilot_track(
                &to,
                NodeMetadata::new(
                    node("progress"),
                    Role::Label,
                    "Where your library is moving",
                )
                .value(run.to.display().to_string()),
            );
            ui.add_space(fluid.sp_3());
            let stopping = run.progress.stop.load(Ordering::Relaxed);
            let stop = cl::tip(
                wide(
                    ui,
                    fluid,
                    !stopping,
                    egui::Button::new(if stopping {
                        "Stopping…"
                    } else {
                        "Stop, and leave my library where it is"
                    }),
                ),
                "Stop copying and remove the partial copy. Your library stays where it is, unchanged.",
            );
            ui.pilot_track(
                &stop,
                NodeMetadata::new(node("stop"), Role::Button, "Stop the move"),
            );
            if stop.clicked() {
                run.progress.stop.store(true, Ordering::Relaxed);
            }
            match run.done.try_recv() {
                Ok(Ok(None)) => {
                    self.relocating = None;
                    let result = (self.open)();
                    self.finish(result);
                }
                Ok(outcome) => run.outcome = Some(outcome),
                Err(mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    run.outcome = Some(Err(
                        "The move stopped before it finished. Your library is where it was.".into(),
                    ));
                }
            }
            return;
        }
        let (title, text) = match &run.outcome {
            Some(Ok(note)) => (
                "Your library moved",
                format!(
                    "It opens from {}. {}",
                    run.to.display(),
                    note.as_deref().unwrap_or_default()
                ),
            ),
            Some(Err(error)) => ("Your library wasn't moved", error.clone()),
            None => return,
        };
        ui.label(
            egui::RichText::new(title)
                .size(fluid.fs_h1())
                .color(cl::ink::STRONG),
        );
        ui.add_space(fluid.sp_3());
        cl::card_frame().show(ui, |ui| {
            let said = ui.label(
                egui::RichText::new(&text)
                    .size(fluid.fs_body())
                    .color(cl::ink::BASE),
            );
            ui.pilot_track(
                &said,
                NodeMetadata::new(node("outcome"), Role::Alert, &text),
            );
        });
        ui.add_space(fluid.sp_3());
        let open = cl::tip(
            wide(
                ui,
                fluid,
                true,
                egui::Button::new("Open my library").selected(true),
            ),
            "Open DevPULSE on your library.",
        );
        ui.pilot_track(
            &open,
            NodeMetadata::new(node("open"), Role::Button, "Open my library"),
        );
        if open.clicked() {
            self.relocating = None;
            let result = (self.open)();
            self.finish(result);
        }
    }

    /// True once a library is open and the app can start.
    pub fn opened(&self) -> bool {
        self.opened
    }

    /// Look for the library every two seconds until it is back.
    fn look(&mut self) {
        let (found, ctx) = (Arc::clone(&self.found), self.ctx.clone());
        match dpl_roots::watch(move || {
            found.store(true, Ordering::Release);
            ctx.request_repaint();
        }) {
            Ok(watch) => self.watch = Some(watch),
            Err(error) => tracing::warn!(%error, "the library won't be looked for by itself"),
        }
    }

    fn publish(&self) -> Publish {
        if self.switching {
            Publish::Replace
        } else {
            Publish::New
        }
    }

    fn finish(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.opened = true;
                self.watch = None;
            }
            Err(error) => {
                tracing::warn!(%error, "library startup refused");
                self.error = Some(error);
                if !self.switching {
                    self.setup = dpl_roots::needs_setup();
                }
            }
        }
    }

    /// Open the system's folder browser for `purpose`.
    fn browse(&mut self, purpose: PagePick, title: &str) {
        self.pick = Some((purpose, FilePick::folder(title, None, &self.ctx)));
    }

    /// The browser's answer, acted on once it comes.
    fn poll_pick(&mut self) {
        let Some((purpose, pick)) = &self.pick else {
            return;
        };
        let purpose = *purpose;
        match pick.poll() {
            Picked::Waiting => self.ctx.request_repaint_after(Duration::from_millis(100)),
            Picked::Cancelled => self.pick = None,
            Picked::Chosen(chosen) => {
                self.pick = None;
                let Some(folder) = chosen.into_iter().next() else {
                    return;
                };
                match purpose {
                    PagePick::Locate => self.located_at(&folder),
                    PagePick::Library => {
                        let result = dpl_roots::setup_linked(
                            &self.program,
                            &folder,
                            &folder_name(&folder),
                            self.publish(),
                        )
                        .and_then(|_| (self.open)());
                        self.finish(result);
                    }
                }
            }
        }
    }

    /// Locate…'s answer: this library opens where it is now; another
    /// library waits for the person to say so.
    fn located_at(&mut self, folder: &Path) {
        let located = dpl_roots::locate(&self.program, folder);
        if let Ok(dpl_roots::Located::Same(library)) = &located {
            let result = dpl_roots::link_to(&self.program, library).and_then(|()| (self.open)());
            self.finish(result);
        }
        self.located = Some(located);
    }

    /// The first start's copy, then the library opens. If it can't, the
    /// page says why and offers the other ways.
    fn bringing_in(&mut self, ui: &mut egui::Ui, fluid: Fluid) {
        let Some(moving) = self.bring.as_ref() else {
            return;
        };
        copy_progress(ui, fluid, "Bringing in your library", &moving.progress);
        ui.label(
            egui::RichText::new(format!(
                "Your folders are copied into {} and checked file by file. They stay exactly as they are.",
                self.program.join("library").display()
            ))
            .size(fluid.fs_body())
            .color(cl::ink::MUTED),
        );
        let landed = match moving.done.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                "The copy stopped before it finished. Your folders are as they were.".into(),
            )),
        };
        match landed {
            Some(result) => {
                self.bring = None;
                let result = result.and_then(|()| (self.open)());
                self.finish(result);
            }
            None => ui.ctx().request_repaint_after(Duration::from_millis(100)),
        }
    }

    /// No library could be made by itself, or another is being chosen from
    /// the Disconnected page: the program's own library, or a folder the
    /// person browses to.
    fn choose(&mut self, ui: &mut egui::Ui, fluid: Fluid) {
        let node = |key: &str| PilotId::new("library.choose").child(&PilotKey::new(key));
        if self.switching {
            let label = self
                .away
                .as_ref()
                .map(|status| status.label.clone())
                .unwrap_or_default();
            if cl::tip(
                ui.add(egui::Button::new("‹ Back").min_size(egui::vec2(0.0, fluid.tap_min()))),
                "Go back and wait for your library to be plugged in.",
            )
            .clicked()
            {
                self.switching = false;
                self.setup = false;
                self.error = None;
                self.look();
                return;
            }
            ui.add_space(fluid.sp_3());
            cl::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(format!(
                        "'{label}' stays on its drive, unchanged. The library you choose here opens instead, and DevPULSE stops looking for '{label}'."
                    ))
                    .size(fluid.fs_body())
                    .color(cl::ink::BASE),
                );
            });
            ui.add_space(fluid.sp_3());
        }
        let home = self.program.join("library").display().to_string();
        ui.label(
            egui::RichText::new(if self.switching {
                "Use a library on this machine"
            } else {
                "Your library"
            })
            .size(fluid.fs_h1())
            .color(cl::ink::STRONG),
        );
        ui.label(
            egui::RichText::new(
                "Your content, working files and app data stay together in one folder.",
            )
            .size(fluid.fs_body_lg()),
        );
        ui.add_space(fluid.sp_4());
        let browsing = self.pick.is_some();
        let here = wide(
            ui,
            fluid,
            !browsing,
            egui::Button::new(if dpl_roots::is_build() {
                "Use the library in this project"
            } else {
                "Use the library with the program"
            }),
        );
        ui.pilot_track(
            &here,
            NodeMetadata::new(
                node("home"),
                Role::Button,
                "Use the library with the program",
            ),
        );
        if cl::tip(
            here,
            &format!("Open the library at {home}, making it there first if there isn't one."),
        )
        .clicked()
        {
            let result = dpl_roots::setup_imported(&self.program, FIRST_LIBRARY, self.publish())
                .and_then(|_| (self.open)());
            self.finish(result);
        }
        let folder = wide(
            ui,
            fluid,
            !browsing,
            egui::Button::new(if browsing {
                "Choosing…"
            } else {
                "Choose a folder…"
            }),
        );
        ui.pilot_track(
            &folder,
            NodeMetadata::new(node("folder"), Role::Button, "Choose a folder"),
        );
        if cl::tip(
            folder,
            "Browse to your library's folder to open it, or to an empty folder, on any drive, to make a new library there.",
        )
        .clicked()
        {
            self.browse(PagePick::Library, "Choose your library's folder");
        }
    }

    /// A linked library that isn't plugged in (ST2a). It is looked for
    /// every two seconds and opens by itself; Locate… and another library are
    /// the person's other ways on.
    fn disconnected(&mut self, ui: &mut egui::Ui, fluid: Fluid, status: &dpl_roots::Status) {
        let title = format!("Your library '{}' isn't connected", status.label);
        let heading = ui.label(
            egui::RichText::new(&title)
                .size(fluid.fs_h1())
                .color(cl::ink::STRONG),
        );
        track(ui, &heading, "heading", Role::Heading, &title);
        ui.label(
            egui::RichText::new("Plug it in and it reconnects by itself, on any drive letter.")
                .size(fluid.fs_body_lg()),
        );
        ui.add_space(fluid.sp_2());
        ui.label(
            egui::RichText::new(format!("Last seen at {}", status.last_path.display()))
                .size(fluid.fs_body())
                .color(cl::ink::MUTED),
        );
        ui.label(
            egui::RichText::new("Looking for it every few seconds…")
                .size(fluid.fs_body())
                .color(cl::ink::MUTED),
        );
        ui.add_space(fluid.sp_4());
        let browsing = self.pick.is_some();
        let locate = wide(
            ui,
            fluid,
            !browsing,
            egui::Button::new(if browsing { "Choosing…" } else { "Locate…" }),
        );
        track(ui, &locate, "locate", Role::Button, "Locate…");
        if cl::tip(
            locate,
            "Browse to where your library's folder is now, on another drive or in another folder. It is only read.",
        )
        .clicked()
        {
            self.located = None;
            self.browse(PagePick::Locate, "Find your library's folder");
        }
        let mut open_other = None;
        match &self.located {
            Some(Ok(dpl_roots::Located::Other { library, label })) => {
                ui.add_space(fluid.sp_3());
                cl::card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(format!(
                            "That's '{label}', a different library. Open it instead? '{}' stays on its drive, and DevPULSE stops looking for it.",
                            status.label
                        ))
                        .size(fluid.fs_body())
                        .color(cl::ink::BASE),
                    );
                });
                ui.add_space(fluid.sp_3());
                let open = format!("Open '{label}'");
                let other = wide(ui, fluid, true, egui::Button::new(&open));
                track(ui, &other, "other", Role::Button, &open);
                if cl::tip(
                    other,
                    "Use this library from now on. Nothing in either library changes.",
                )
                .clicked()
                {
                    open_other = Some(library.clone());
                }
            }
            Some(Err(error)) => {
                ui.add_space(fluid.sp_3());
                cl::card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let said = ui.label(
                        egui::RichText::new(error)
                            .size(fluid.fs_body())
                            .color(cl::ink::BASE),
                    );
                    track(ui, &said, "refused", Role::Alert, error);
                });
            }
            _ => {}
        }
        if let Some(library) = open_other {
            let result = dpl_roots::link_to(&self.program, &library).and_then(|()| (self.open)());
            self.finish(result);
        }
        ui.add_space(fluid.sp_3());
        let here = ui.add_sized(
            [ui.available_width(), fluid.tap_min()],
            egui::Button::new("Use a library on this machine"),
        );
        track(
            ui,
            &here,
            "here",
            Role::Button,
            "Use a library on this machine",
        );
        if cl::tip(
            here,
            "Use the library with the program, or one in a folder you browse to. Your library on the drive is left as it is.",
        )
        .clicked()
        {
            self.switching = true;
            self.setup = true;
            self.located = None;
            self.error = None;
            self.watch = None;
        }
    }

    fn unavailable(&mut self, ui: &mut egui::Ui, fluid: Fluid) {
        ui.label(
            egui::RichText::new("Your library couldn't be opened")
                .size(fluid.fs_h1())
                .color(cl::ink::STRONG),
        );
        ui.label(
            egui::RichText::new("If your library is on a drive, connect it, then try again.")
                .size(fluid.fs_body_lg()),
        );
        ui.add_space(fluid.sp_4());
        if cl::tip(
            ui.add_sized(
                [ui.available_width(), fluid.tap_min()],
                egui::Button::new("Try again"),
            ),
            "Read your library's saved location and check its identity again.",
        )
        .clicked()
        {
            let result = (self.open)();
            self.finish(result);
        }
    }
}

impl Startup {
    /// True while a copy runs: quitting would leave half a copy behind.
    fn copying(&self) -> bool {
        self.bring.is_some()
            || self
                .relocating
                .as_ref()
                .is_some_and(|run| run.outcome.is_none())
    }

    /// The page this moment calls for, what went wrong if anything, and
    /// Quit — except while a copy runs.
    fn body(&mut self, ui: &mut egui::Ui, fluid: Fluid) {
        self.poll_pick();
        let away = self.away.clone().filter(|status| status.linked);
        let copying = self.copying();
        if self.relocating.is_some() {
            self.relocating(ui, fluid);
        } else if self.bring.is_some() {
            self.bringing_in(ui, fluid);
        } else if self.setup {
            self.choose(ui, fluid);
        } else if let Some(status) = away {
            self.disconnected(ui, fluid, &status);
        } else {
            self.unavailable(ui, fluid);
        }
        if let Some(error) = &self.error {
            ui.add_space(fluid.sp_3());
            cl::card_frame().show(ui, |ui| {
                ui.label(
                    egui::RichText::new(error)
                        .size(fluid.fs_body())
                        .color(cl::ink::BASE),
                );
            });
        }
        ui.add_space(fluid.sp_3());
        if !copying
            && cl::tip(
                ui.add_sized(
                    [ui.available_width(), fluid.tap_min()],
                    egui::Button::new("Quit"),
                ),
                "Close DevPULSE Labs.",
            )
            .clicked()
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for Startup {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Closing the window mid-copy would leave a half copy behind, so it
        // means Stop. The page then says so, and Quit is back.
        let running = self
            .relocating
            .as_ref()
            .filter(|run| run.outcome.is_none())
            .map(|run| &run.progress)
            .or(self.bring.as_ref().map(|moving| &moving.progress));
        if let Some(progress) = running {
            if ui.input(|i| i.viewport().close_requested()) {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                progress.stop.store(true, Ordering::Relaxed);
            }
        }
        if self.found.swap(false, Ordering::AcqRel) && !self.opened {
            let result = (self.open)();
            self.finish(result);
        }
        crate::fit_window(ui.ctx());
        // Before the app's own backdrop exists, these pages sit on its surface.
        ui.painter()
            .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, cl::surface::BASE);
        let fluid = Fluid::of(ui.max_rect());
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(fluid.sp_6());
            let width = ui.available_width().min(fluid.panel_width() * 2.0);
            let inset = ((ui.available_width() - width) / 2.0).max(fluid.sp_4());
            ui.horizontal(|ui| {
                ui.add_space(inset);
                ui.vertical(|ui| {
                    ui.set_width((width - fluid.sp_4() * 2.0).max(0.0));
                    ui.label(
                        egui::RichText::new("DEVPULSE LABS")
                            .size(fluid.fs_eyebrow())
                            .color(cl::Tone::Cyan.color()),
                    );
                    ui.add_space(fluid.sp_4());
                    self.body(ui, fluid);
                });
            });
            ui.add_space(fluid.sp_6());
        });
        if let Some(ok) = dpl_shell::screenshot::frame(
            ui.ctx(),
            self.screenshot.as_deref(),
            &mut self.frames,
            self.shot_frame,
        ) {
            std::process::exit(i32::from(!ok));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use std::fs;
    use std::sync::atomic::AtomicU64;

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    /// A fresh scratch folder.
    fn folder(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "dpl-startup-{}-{nanos}-{}-{name}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    /// A scratch program folder holding today's three rings.
    fn scratch() -> PathBuf {
        let program = folder("program");
        fs::create_dir_all(program.join("content/library")).unwrap();
        fs::create_dir_all(program.join("assets/captures")).unwrap();
        fs::create_dir_all(program.join(".userdata/profiles")).unwrap();
        fs::write(program.join("content/library/slide.json"), b"{}").unwrap();
        fs::write(program.join("assets/captures/shot.png"), b"png").unwrap();
        fs::write(program.join(".userdata/index.db"), b"index").unwrap();
        program
    }

    /// The pages for `program`; opening a library only says so, so no test
    /// touches the process-wide library handle.
    fn page(program: &Path, setup: bool, away: Option<dpl_roots::Status>) -> Startup {
        Startup {
            program: program.to_path_buf(),
            opened: false,
            setup,
            away,
            switching: false,
            located: None,
            found: Arc::new(AtomicBool::new(false)),
            watch: None,
            ctx: egui::Context::default(),
            error: None,
            pick: None,
            bring: None,
            relocating: None,
            open: || Ok(()),
            screenshot: None,
            shot_frame: 0,
            frames: 0,
        }
    }

    fn pages(startup: Startup) -> egui_kittest::Harness<'static, Startup> {
        egui_kittest::Harness::builder()
            .with_size(egui::vec2(1100.0, 700.0))
            .build_ui_state(
                |ui, startup: &mut Startup| {
                    if startup.found.swap(false, Ordering::AcqRel) && !startup.opened {
                        let result = (startup.open)();
                        startup.finish(result);
                    }
                    let fluid = Fluid::of(ui.max_rect());
                    egui::ScrollArea::vertical().show(ui, |ui| startup.body(ui, fluid));
                },
                startup,
            )
    }

    /// Run the page until it opens a library, or give up after five seconds.
    fn until_opened(harness: &mut egui_kittest::Harness<'static, Startup>) {
        for _ in 0..500 {
            harness.run_steps(1);
            if harness.state().opened {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// `program` linked to a library named "DevPULSE drive", then unplugged:
    /// the page's status and where the library went.
    fn unplugged(program: &Path) -> (dpl_roots::Status, PathBuf) {
        let drive = folder("drive").join("library");
        dpl_roots::setup_linked(program, &drive, "DevPULSE drive", Publish::New).unwrap();
        let away = drive.with_file_name("moved");
        fs::rename(&drive, &away).unwrap();
        let status = dpl_roots::Status {
            label: "DevPULSE drive".into(),
            linked: true,
            last_path: drive,
            reason: "not connected".into(),
        };
        (status, away)
    }

    fn library_of(program: &Path) -> PathBuf {
        dpl_roots::Roots::open(program, None, None)
            .layout()
            .unwrap()
            .library
    }

    /// The first start with old folders beside the program: no question;
    /// they are copied into the program's library, which opens. The folders
    /// they came from are unchanged, and a location still names the same
    /// folder (M8).
    #[test]
    fn the_first_start_brings_the_old_folders_in_and_opens() {
        let program = scratch();
        fs::create_dir_all(program.join("near")).unwrap();
        let locations =
            br#"{"v":1,"locations":[{"id":"loc-near","label":"near","path":"near","sample":[]}]}"#;
        fs::write(program.join(".userdata/locations.json"), locations).unwrap();
        let mut startup = page(&program, true, None);
        startup.bring = Some(bring_in(&program, &program, &startup.ctx).unwrap());
        let mut harness = pages(startup);
        until_opened(&mut harness);
        assert!(harness.state().opened, "{:?}", harness.state().error);
        let library = program.join("library");
        assert!(program.join(dpl_roots::CONFIG_FILE).is_file());
        assert!(library.join(dpl_roots::MARKER_FILE).is_file());
        assert_eq!(
            fs::read(library.join("accounts/me/content/library/slide.json")).unwrap(),
            b"{}"
        );
        assert_eq!(
            fs::read(program.join("content/library/slide.json")).unwrap(),
            b"{}"
        );
        assert_eq!(
            fs::read(program.join(".userdata/index.db")).unwrap(),
            b"index"
        );
        let moved: serde_json::Value = serde_json::from_slice(
            &fs::read(library.join("accounts/me/.userdata/locations.json")).unwrap(),
        )
        .unwrap();
        let path = moved["locations"][0]["path"].as_str().unwrap();
        assert_eq!(
            fs::canonicalize(library.join(path)).unwrap(),
            fs::canonicalize(program.join("near")).unwrap(),
            "the location names the same folder from the new library"
        );
        assert_eq!(
            fs::read(program.join(".userdata/locations.json")).unwrap(),
            locations,
            "the old tree's record is only read"
        );
    }

    /// While the first start's copy runs, its progress shows and there is
    /// no Quit: quitting would leave half a copy behind. The copy here never
    /// ends, so the check can't race a fast machine.
    #[test]
    fn no_quit_while_the_first_start_copies() {
        let program = folder("program");
        let mut startup = page(&program, true, None);
        let (_send, done) = mpsc::channel();
        startup.bring = Some(Moving {
            progress: Arc::new(dpl_roots::MoveProgress::default()),
            done,
        });
        let mut harness = pages(startup);
        harness.run_steps(2);
        assert!(harness.query_by_label("Bringing in your library").is_some());
        assert!(
            harness.query_by_label("Quit").is_none(),
            "no quitting mid-copy"
        );
        assert!(!harness.state().opened);
    }

    /// A first start whose copy can't happen says why, touches nothing, and
    /// offers the program's library and a folder to browse to.
    #[test]
    fn a_first_start_that_cannot_bring_in_says_why() {
        let program = scratch();
        fs::create_dir_all(program.join("library")).unwrap();
        fs::write(program.join("library/notes.txt"), b"mine").unwrap();
        let refused = match bring_in(&program, &program, &egui::Context::default()) {
            Err(error) => error,
            Ok(_) => panic!("a busy library folder is refused"),
        };
        assert!(refused.contains("already holds files"), "{refused}");
        let mut startup = page(&program, true, None);
        startup.error = Some(format!("Your folders couldn't be brought in: {refused}"));
        let mut harness = pages(startup);
        harness.run_steps(2);
        assert!(harness
            .query_by_label("Use the library with the program")
            .is_some());
        assert!(harness.query_by_label("Choose a folder").is_some());
        assert!(!program.join(dpl_roots::CONFIG_FILE).exists());
        assert_eq!(
            fs::read(program.join("library/notes.txt")).unwrap(),
            b"mine"
        );
    }

    /// A folder chosen in the browser: an empty one gets a new library,
    /// named after the folder, and it opens.
    #[test]
    fn a_chosen_folder_becomes_the_library() {
        let program = folder("program");
        let chosen = folder("chosen").join("Spring course");
        fs::create_dir_all(&chosen).unwrap();
        let mut startup = page(&program, true, None);
        startup.pick = Some((PagePick::Library, FilePick::answered(vec![chosen.clone()])));
        let mut harness = pages(startup);
        harness.run_steps(2);
        assert!(harness.state().opened, "{:?}", harness.state().error);
        assert_eq!(library_of(&program), chosen);
        let marker = fs::read_to_string(chosen.join(dpl_roots::MARKER_FILE)).unwrap();
        assert!(marker.contains("Spring course"), "{marker}");
    }

    /// Closing the browser without choosing changes nothing.
    #[test]
    fn closing_the_browser_changes_nothing() {
        let program = folder("program");
        let mut harness = pages(page(&program, true, None));
        harness.run_steps(1);
        harness.get_by_label("Choose a folder").click();
        // The browser answers on its own thread.
        for _ in 0..500 {
            harness.run_steps(1);
            if harness.state().pick.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(harness.state().pick.is_none());
        assert!(!harness.state().opened);
        assert!(!program.join(dpl_roots::CONFIG_FILE).exists());
    }

    /// ST3's page: no Quit while the copy runs; a clean move opens the
    /// library by itself, and a note or a refusal waits to be read.
    #[test]
    fn the_moving_page_opens_the_library_or_says_why_it_waited() {
        let cases = [
            (Ok(None), None),
            (
                Ok(Some(
                    "Your old copy stays at D:\\old. It is no longer used.".to_owned(),
                )),
                Some("Your library moved"),
            ),
            (
                Err("E:\\DevPULSE already holds files.".to_owned()),
                Some("Your library wasn't moved"),
            ),
        ];
        for (outcome, said) in cases {
            let program = scratch();
            let mut startup = page(&program, false, None);
            let (send, done) = mpsc::channel();
            let progress = Arc::new(dpl_roots::MoveProgress::default());
            startup.relocating = Some(Relocating {
                to: program.join("drive"),
                progress: Arc::clone(&progress),
                done,
                outcome: None,
            });
            let mut harness = pages(startup);
            harness.run_steps(2);
            assert!(harness.query_by_label("Moving your library").is_some());
            assert!(
                harness.query_by_label("Quit").is_none(),
                "no quitting mid-copy"
            );
            harness.get_by_label("Stop the move").click();
            harness.run_steps(2);
            assert!(
                progress.stop.load(Ordering::Relaxed),
                "Stop tells the copy to stop"
            );
            send.send(outcome).unwrap();
            harness.run_steps(3);
            match said {
                None => assert!(harness.state().opened, "a clean move opens by itself"),
                Some(said) => {
                    assert!(harness.query_by_label(said).is_some(), "{said}");
                    assert!(!harness.state().opened, "the page waits to be read");
                    harness.get_by_label("Open my library").click();
                    harness.run_steps(2);
                    assert!(harness.state().opened);
                }
            }
        }
    }

    /// The Disconnected page names the library and opens the app with no
    /// tap once the watch finds it.
    #[test]
    fn the_library_opens_by_itself_when_it_is_found() {
        let program = folder("program");
        let (status, _) = unplugged(&program);
        let mut harness = pages(page(&program, false, Some(status)));
        harness.run_steps(2);
        assert!(harness
            .query_by_label("Your library 'DevPULSE drive' isn't connected")
            .is_some());
        assert!(!harness.state().opened);
        harness.state().found.store(true, Ordering::Release);
        harness.run_steps(1);
        assert!(harness.state().opened);
    }

    /// Locate… on the library itself opens it where it is now; on another
    /// library it asks before anything changes.
    #[test]
    fn locate_opens_this_library_and_asks_about_another() {
        let program = folder("program");
        let (status, moved) = unplugged(&program);
        let config = fs::read(program.join(dpl_roots::CONFIG_FILE)).unwrap();
        let other = folder("other").join("library");
        dpl_roots::setup_linked(&folder("elsewhere"), &other, "Other", Publish::New).unwrap();

        let mut startup = page(&program, false, Some(status));
        startup.pick = Some((PagePick::Locate, FilePick::answered(vec![other.clone()])));
        let mut harness = pages(startup);
        harness.run_steps(2);
        assert!(harness.query_by_label("Open 'Other'").is_some());
        assert!(!harness.state().opened);
        assert_eq!(
            fs::read(program.join(dpl_roots::CONFIG_FILE)).unwrap(),
            config,
            "nothing changes before the person says so"
        );
        harness.get_by_label("Open 'Other'").click();
        harness.run_steps(1);
        assert!(harness.state().opened, "{:?}", harness.state().error);
        assert_eq!(library_of(&program), other);

        let program = folder("program");
        let (status, moved_too) = unplugged(&program);
        let mut startup = page(&program, false, Some(status));
        startup.pick = Some((
            PagePick::Locate,
            FilePick::answered(vec![moved_too.clone()]),
        ));
        let mut harness = pages(startup);
        harness.run_steps(2);
        assert!(harness.state().opened, "{:?}", harness.state().error);
        assert_eq!(library_of(&program), moved_too);
        assert!(moved.join(dpl_roots::MARKER_FILE).is_file());
    }

    /// "Use a library on this machine" offers the program's library and a
    /// folder to browse to, and replaces `roots.toml` only once one finishes.
    #[test]
    fn another_library_here_replaces_roots_toml_only_once_chosen() {
        let program = folder("program");
        let (status, moved) = unplugged(&program);
        let config = fs::read(program.join(dpl_roots::CONFIG_FILE)).unwrap();
        let mut harness = pages(page(&program, false, Some(status)));
        harness.run_steps(1);
        harness
            .get_by_label("Use a library on this machine")
            .click();
        harness.run_steps(2);
        assert!(harness.state().setup && harness.state().switching);
        assert_eq!(
            fs::read(program.join(dpl_roots::CONFIG_FILE)).unwrap(),
            config
        );
        harness
            .get_by_label("Use the library with the program")
            .click();
        harness.run_steps(1);
        assert!(harness.state().opened, "{:?}", harness.state().error);
        assert_eq!(library_of(&program), program.join("library"));
        assert!(
            moved.join(dpl_roots::MARKER_FILE).is_file(),
            "the drive's library is left as it was"
        );
    }
}
