//! The palette's paint layer — tabs, chips, the REC pill, and the W9c
//! LandingCard. Immediate viewports PAINT; every mutation rides
//! `PaletteActions` back to the owner in `lib.rs` (the card's text fields
//! edit the `PendingLanding` the owner lends for the frame).

use dpl_coldlight::{self as cl, Tone};
use dpl_landing::{CaptureKind, LandingMode};
use egui::{Align2, Color32, CornerRadius, FontId, RichText, Sense, StrokeKind};
use egui_pilot_ai::protocol::Role as PilotRole;
use egui_pilot_ai::{NodeMetadata, PilotId, PilotKey, UiPilotExt};

use crate::{PendingLanding, TONE};

/// This surface's id in `tokens/roles.json`.
const SURFACE: &str = "viziwiz";

const PALETTE_TITLE: PilotId = PilotId::new("viziwiz.title");
const PALETTE_CLOSE: PilotId = PilotId::new("viziwiz.close");
const TAB_IMG: PilotId = PilotId::new("viziwiz.tab.img");
const TAB_VIDEO: PilotId = PilotId::new("viziwiz.tab.video");
const TAB_SESSION: PilotId = PilotId::new("viziwiz.tab.session");
const TAB_STEPS: PilotId = PilotId::new("viziwiz.tab.steps");
const REGION_OPEN: PilotId = PilotId::new("viziwiz.region.open");
const SNAP_FULL: PilotId = PilotId::new("viziwiz.snap.full");
const FREEFORM: PilotId = PilotId::new("viziwiz.freeform");
const SNAP_WINDOW: PilotId = PilotId::new("viziwiz.snap.window");
const REFRESH_WINDOWS: PilotId = PilotId::new("viziwiz.windows.refresh");
const VIDEO_START: PilotId = PilotId::new("viziwiz.video.start");
const VIDEO_STOP: PilotId = PilotId::new("viziwiz.video.stop");
const VIDEO_TARGET: PilotId = PilotId::new("viziwiz.video.target");
const VIDEO_FORMAT: PilotId = PilotId::new("viziwiz.video.format");
const VIDEO_AUDIO: PilotId = PilotId::new("viziwiz.video.audio");
const VIDEO_CAP: PilotId = PilotId::new("viziwiz.video.cap");
const SESSION_START: PilotId = PilotId::new("viziwiz.session.start");
const SESSION_STOP: PilotId = PilotId::new("viziwiz.session.stop");
const STEPS_START: PilotId = PilotId::new("viziwiz.steps.start");
const STEPS_MARK: PilotId = PilotId::new("viziwiz.steps.mark");
const STEPS_STOP: PilotId = PilotId::new("viziwiz.steps.stop");
const STEPS_RECOVERY_REFRESH: PilotId = PilotId::new("viziwiz.steps.recovery.refresh");
const STEPS_RECOVER: PilotId = PilotId::new("viziwiz.steps.recover");
const DELAY_CYCLE: PilotId = PilotId::new("viziwiz.delay");
const RESNIP: PilotId = PilotId::new("viziwiz.resnip");
const LANDING_MODE: PilotId = PilotId::new("viziwiz.landing.mode");
const LANDING_BUCKET: PilotId = PilotId::new("viziwiz.landing.bucket");
const LANDING_NAME: PilotId = PilotId::new("viziwiz.landing.name");
const LANDING_TAGS: PilotId = PilotId::new("viziwiz.landing.tags");
const LANDING_DEST: PilotId = PilotId::new("viziwiz.landing.dest");
const LANDING_SAVE: PilotId = PilotId::new("viziwiz.landing.save");
const LANDING_DISCARD: PilotId = PilotId::new("viziwiz.landing.discard");

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Img,
    Video,
    Session,
    Steps,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Img, Tab::Video, Tab::Session, Tab::Steps];
    /// The registry icon id (tokens/icons.json) — painted Lucide (M2).
    fn icon(self) -> &'static str {
        match self {
            Tab::Img => "img",
            Tab::Video => "video",
            Tab::Session => "session",
            Tab::Steps => "steps",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Tab::Img => "Img",
            Tab::Video => "Video",
            Tab::Session => "Session",
            Tab::Steps => "Steps",
        }
    }

    fn pilot_id(self) -> PilotId {
        match self {
            Self::Img => TAB_IMG,
            Self::Video => TAB_VIDEO,
            Self::Session => TAB_SESSION,
            Self::Steps => TAB_STEPS,
        }
    }
}

/// What the palette closure asks the owner to do (immediate viewports
/// paint; the owner mutates).
#[derive(Default)]
pub(crate) struct PaletteActions {
    pub(crate) tab: Option<Tab>,
    pub(crate) close: bool,
    pub(crate) snap_full: bool,
    pub(crate) snap_window: bool,
    pub(crate) begin_region: bool,
    pub(crate) begin_free: bool,
    pub(crate) resnip: bool,
    pub(crate) cycle_delay: bool,
    pub(crate) refresh_windows: bool,
    pub(crate) pick_window: Option<usize>,
    pub(crate) video_start: bool,
    pub(crate) video_stop: bool,
    pub(crate) cycle_format: bool,
    pub(crate) cycle_audio: bool,
    pub(crate) cycle_cap: bool,
    pub(crate) toggle_video_target: bool,
    pub(crate) pick_audio: Option<usize>,
    pub(crate) refresh_audio: bool,
    pub(crate) session_start: bool,
    pub(crate) session_stop: bool,
    pub(crate) steps_start: bool,
    pub(crate) steps_mark: bool,
    pub(crate) steps_stop: bool,
    pub(crate) refresh_steps_recovery: bool,
    pub(crate) recover_steps: Option<usize>,
    pub(crate) landing_save: bool,
    pub(crate) landing_discard: bool,
    pub(crate) cycle_landing_mode: bool,
    pub(crate) cycle_bucket: bool,
}

/// Everything the palette closure READS this frame — bundled so the
/// paint fn stays inside the argument budget without an `#[allow]`
/// (the workspace law).
pub(crate) struct PaletteView<'a> {
    pub(crate) tab: Tab,
    pub(crate) status: &'a str,
    pub(crate) windows: &'a [String],
    pub(crate) picked: usize,
    pub(crate) video_elapsed: Option<u64>,
    pub(crate) video_window: bool,
    pub(crate) format_label: &'static str,
    pub(crate) audio_label: &'static str,
    pub(crate) audio_silent: bool,
    pub(crate) cap_label: &'static str,
    pub(crate) audio_devices: &'a [dpl_engine_capture::CaptureDevice],
    pub(crate) picked_audio: usize,
    pub(crate) session_state: Option<(u64, usize)>,
    pub(crate) steps_note: &'a str,
    pub(crate) steps_stopping: bool,
    pub(crate) steps_saving: bool,
    pub(crate) steps_prepared: bool,
    pub(crate) recoverable_steps: &'a [dpl_engine_steps::RecoveryCandidate],
    pub(crate) delay: u8,
    pub(crate) landing_mode: LandingMode,
    pub(crate) landing_bucket: &'a str,
}

pub(crate) fn palette(
    ui: &mut egui::Ui,
    view: &PaletteView<'_>,
    pending: Option<&mut PendingLanding>,
    actions: &mut PaletteActions,
) {
    let PaletteView {
        tab,
        status,
        windows,
        picked,
        video_elapsed,
        video_window,
        format_label,
        audio_label,
        audio_silent,
        cap_label,
        audio_devices,
        picked_audio,
        session_state,
        steps_note,
        steps_stopping,
        steps_saving,
        steps_prepared,
        recoverable_steps,
        delay,
        landing_mode,
        landing_bucket,
    } = *view;
    // Title row: identity + close.
    ui.horizontal(|ui| {
        let _ = cl::icon_label(ui, "snip", 14.0, TONE.color());
        let title = ui.label(RichText::new("ViziWiz").strong().color(cl::ink::STRONG));
        ui.pilot_track(
            &title,
            NodeMetadata::new(PALETTE_TITLE, PilotRole::Heading, "ViziWiz"),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pilot_chip(ui, PALETTE_CLOSE, "close", "", TONE, "Close the palette") {
                actions.close = true;
            }
        });
    });

    // The tab strip.
    ui.horizontal(|ui| {
        for t in Tab::ALL {
            let active = t == tab;
            let ink = if active { TONE.color() } else { cl::ink::MUTED };
            let tab_tip = match t {
                Tab::Img => "Snap still pictures of your screen",
                Tab::Video => "Record your screen as video",
                Tab::Session => "Record the screen and the app's own events together",
                Tab::Steps => "Turn your clicks into a step-by-step guide",
            };
            let response = ui
                .scope(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let _ = cl::icon_label(ui, t.icon(), 14.0, ink);
                    ui.selectable_label(active, RichText::new(t.label()).color(ink))
                })
                .inner;
            let response = cl::tip(response, tab_tip);
            let mut metadata =
                NodeMetadata::new(t.pilot_id(), PilotRole::Tab, t.label().to_string());
            metadata.selected = Some(active);
            ui.pilot_track(&response, metadata);
            if response.clicked() {
                actions.tab = Some(t);
            }
        }
    });
    policy_strip(ui, landing_mode, landing_bucket, actions);
    ui.separator();

    if steps_stopping {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Finishing the current capture…");
        });
    } else if let Some(p) = pending {
        ui.add_enabled_ui(!steps_saving, |ui| {
            landing_card(ui, p, steps_prepared, actions);
        });
        if steps_saving {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Saving guide…");
            });
        }
    } else {
        match tab {
            Tab::Img => {
                ui.horizontal(|ui| {
                    if pilot_chip(
                        ui,
                        REGION_OPEN,
                        "region",
                        "Region",
                        TONE,
                        "Draw a box around the part of the screen you want",
                    ) {
                        actions.begin_region = true;
                    }
                    if pilot_chip(ui, SNAP_FULL, "full", "Full", TONE, "Snap the whole screen") {
                        actions.snap_full = true;
                    }
                    if pilot_chip(
                        ui,
                        FREEFORM,
                        "free",
                        "Free",
                        TONE,
                        "Draw any shape around what you want",
                    ) {
                        actions.begin_free = true;
                    }
                    // The delay chip cycles 0 → 3 → 5 → 10 seconds (C1).
                    let delay_label = if delay == 0 {
                        "0s".to_string()
                    } else {
                        format!("{delay}s")
                    };
                    if pilot_chip(
                        ui,
                        DELAY_CYCLE,
                        "",
                        &delay_label,
                        TONE,
                        "Wait before snapping — taps cycle 0s, 3s, 5s, 10s",
                    ) {
                        actions.cycle_delay = true;
                    }
                    if pilot_chip(
                        ui,
                        RESNIP,
                        "",
                        "Re-snip",
                        TONE,
                        "Snap the same area again, no re-drawing",
                    ) {
                        actions.resnip = true;
                    }
                });
                ui.add_space(cl::space::S2);
                ui.horizontal(|ui| {
                    let _ = cl::icon_label(ui, "window", 15.0, cl::ink::MUTED);
                    let current = windows
                        .get(picked)
                        .cloned()
                        .unwrap_or_else(|| "no windows scanned".into());
                    egui::ComboBox::from_id_salt("viziwiz-window")
                        .width(220.0)
                        .selected_text(RichText::new(truncate(&current, 30)).small())
                        .show_ui(ui, |ui| {
                            for (i, w) in windows.iter().enumerate() {
                                if ui.selectable_label(i == picked, truncate(w, 44)).clicked() {
                                    actions.pick_window = Some(i);
                                }
                            }
                        });
                    if pilot_chip(
                        ui,
                        SNAP_WINDOW,
                        "snip",
                        "Snap",
                        TONE,
                        "Snap just the chosen window",
                    ) {
                        actions.snap_window = true;
                    }
                    if cl::tip(
                        ui.pilot_button(REFRESH_WINDOWS, "↻"),
                        "Theme for windows again",
                    )
                    .clicked()
                    {
                        actions.refresh_windows = true;
                    }
                });
                ui.label(
                RichText::new(
                    "Region arms · arrows nudge · Enter captures. Free: click a polygon closed.",
                )
                .small()
                .color(cl::ink::SUBTLE),
            );
            }
            Tab::Video => match video_elapsed {
                Some(secs) => {
                    ui.horizontal(|ui| {
                        let _ = cl::icon_label(ui, "rec", 15.0, Tone::Coral.color());
                        ui.label(
                            RichText::new(format!("REC {:02}:{:02}", secs / 60, secs % 60))
                                .monospace()
                                .color(Tone::Coral.color()),
                        );
                        if pilot_chip(
                            ui,
                            VIDEO_STOP,
                            "stop",
                            "Stop",
                            TONE,
                            "Stop and save the recording",
                        ) {
                            actions.video_stop = true;
                        }
                    });
                }
                None => {
                    // The C3 matrix: cycling chips (touch law) + the device
                    // list when a mode records audio.
                    ui.horizontal(|ui| {
                        let target = if video_window { "Window" } else { "Screen" };
                        if pilot_chip(
                            ui,
                            VIDEO_TARGET,
                            "",
                            target,
                            TONE,
                            "Record the whole screen, or just one window",
                        ) {
                            actions.toggle_video_target = true;
                        }
                        if pilot_chip(
                            ui,
                            VIDEO_FORMAT,
                            "",
                            format_label,
                            TONE,
                            "Video format — MP4 plays everywhere",
                        ) {
                            actions.cycle_format = true;
                        }
                        if pilot_chip(
                            ui,
                            VIDEO_AUDIO,
                            "",
                            audio_label,
                            TONE,
                            "Record silent, computer sound, or your mic",
                        ) {
                            actions.cycle_audio = true;
                        }
                        if pilot_chip(
                            ui,
                            VIDEO_CAP,
                            "",
                            cap_label,
                            TONE,
                            "Stop the recording automatically after this long",
                        ) {
                            actions.cycle_cap = true;
                        }
                    });
                    if !audio_silent {
                        ui.horizontal(|ui| {
                            let current = audio_devices
                                .get(picked_audio)
                                .map_or("no audio devices found", |d| d.name.as_str());
                            egui::ComboBox::from_id_salt("viziwiz-audio-device")
                                .width(220.0)
                                .selected_text(RichText::new(truncate(current, 30)).small())
                                .show_ui(ui, |ui| {
                                    for (i, d) in audio_devices.iter().enumerate() {
                                        if ui
                                            .selectable_label(
                                                i == picked_audio,
                                                truncate(&d.name, 44),
                                            )
                                            .clicked()
                                        {
                                            actions.pick_audio = Some(i);
                                        }
                                    }
                                });
                            if cl::tip(ui.button("↻"), "Scan for audio devices again").clicked() {
                                actions.refresh_audio = true;
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        if pilot_chip(
                            ui,
                            VIDEO_START,
                            "rec",
                            "Record",
                            TONE,
                            "Start recording with the settings above",
                        ) {
                            actions.video_start = true;
                        }
                    });
                    ui.label(
                    RichText::new(
                        "720p · Stop when done (or the cap stops it) · System audio needs a loopback device.",
                    )
                    .small()
                    .color(cl::ink::SUBTLE),
                );
                }
            },
            Tab::Session => match session_state {
                Some((secs, events)) => {
                    ui.horizontal(|ui| {
                        let _ = cl::icon_label(ui, "rec", 15.0, Tone::Coral.color());
                        ui.label(
                            RichText::new(format!("REC {:02}:{:02}", secs / 60, secs % 60))
                                .monospace()
                                .color(Tone::Coral.color()),
                        );
                        ui.label(
                            RichText::new(format!("{events} events"))
                                .small()
                                .color(cl::ink::SUBTLE),
                        );
                        if pilot_chip(
                            ui,
                            SESSION_STOP,
                            "stop",
                            "Stop",
                            TONE,
                            "Stop and save the session",
                        ) {
                            actions.session_stop = true;
                        }
                    });
                }
                None => {
                    ui.horizontal(|ui| {
                        if pilot_chip(
                            ui,
                            SESSION_START,
                            "rec",
                            "Record session",
                            TONE,
                            "Record the screen AND what the app does, together",
                        ) {
                            actions.session_start = true;
                        }
                    });
                    ui.label(
                    RichText::new(
                        "Screen video + a typed event track (routes, beats) — one session artifact.",
                    )
                    .small()
                    .color(cl::ink::SUBTLE),
                );
                }
            },
            Tab::Steps => {
                ui.horizontal(|ui| {
                    if pilot_chip(
                        ui,
                        STEPS_START,
                        "rec",
                        "Start guide",
                        TONE,
                        "Every click you make becomes a step-by-step picture guide",
                    ) {
                        actions.steps_start = true;
                    }
                });
                ui.label(
                RichText::new("Every click/Enter auto-snaps a step; Ctrl+Shift+9 toggles, Ctrl+Shift+X marks — from any app.")
                    .small()
                    .color(cl::ink::SUBTLE),
            );
                if !steps_note.is_empty() {
                    ui.label(
                        RichText::new(steps_note)
                            .small()
                            .monospace()
                            .color(cl::ink::MUTED),
                    );
                }
                steps_recovery(ui, recoverable_steps, actions);
            }
        }
    }

    ui.add_space(cl::space::S2);
    if !status.is_empty() {
        ui.label(
            RichText::new(status)
                .small()
                .monospace()
                .color(cl::ink::BASE),
        );
    }
}

/// Auto/Ask toggle + working-set bucket cycle (W9c policy strip).
fn policy_strip(ui: &mut egui::Ui, mode: LandingMode, bucket: &str, actions: &mut PaletteActions) {
    ui.horizontal(|ui| {
        let mode_label = match mode {
            LandingMode::Auto => "Auto",
            LandingMode::Ask => "Ask",
        };
        if pilot_chip(
            ui,
            LANDING_MODE,
            "",
            mode_label,
            TONE,
            "Auto files by pattern · Ask shows the Save card on every capture",
        ) {
            actions.cycle_landing_mode = true;
        }
        if pilot_chip(
            ui,
            LANDING_BUCKET,
            "",
            bucket,
            TONE,
            "Working-set bucket — taps cycle suggested folders",
        ) {
            actions.cycle_bucket = true;
        }
    });
}

fn landing_card_title(kind: CaptureKind, count: u32) -> String {
    match kind {
        CaptureKind::Guide => format!("Save your guide — {count} steps"),
        CaptureKind::Image => "Name your still".into(),
        CaptureKind::Video => "Name your video".into(),
        CaptureKind::Session => "Name your session".into(),
    }
}

/// The W9c LandingCard — guide keeps strict metadata; other kinds are
/// name + tags only.
fn landing_card(
    ui: &mut egui::Ui,
    p: &mut PendingLanding,
    prepared: bool,
    actions: &mut PaletteActions,
) {
    ui.label(
        RichText::new(landing_card_title(p.kind, p.count))
            .strong()
            .color(cl::ink::STRONG),
    );
    ui.add_space(cl::space::S1);
    ui.add_enabled_ui(!prepared, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("name").small().color(cl::ink::MUTED));
            let hint = if p.kind == CaptureKind::Guide {
                "kebab-case"
            } else {
                "display name"
            };
            let name = ui.add(
                egui::TextEdit::singleline(&mut p.name)
                    .hint_text(hint)
                    .desired_width(200.0),
            );
            ui.pilot_track(
                &name,
                NodeMetadata::new(LANDING_NAME, PilotRole::TextInput, "landing name")
                    .value(p.name.clone()),
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("tags").small().color(cl::ink::MUTED));
            let tags = ui.add(
                egui::TextEdit::singleline(&mut p.tags)
                    .hint_text("space or comma separated")
                    .desired_width(200.0),
            );
            ui.pilot_track(
                &tags,
                NodeMetadata::new(LANDING_TAGS, PilotRole::TextInput, "landing tags")
                    .value(p.tags.clone()),
            );
        });
        if p.kind == CaptureKind::Guide {
            ui.horizontal(|ui| {
                if ui.selectable_label(p.library, "General").clicked() {
                    p.library = true;
                }
                let episode = ui.selectable_label(!p.library, "Episode");
                ui.pilot_track(
                    &episode,
                    NodeMetadata::new(LANDING_DEST, PilotRole::Button, "destination")
                        .value(if p.library { "general" } else { "episode" }),
                );
                if episode.clicked() {
                    p.library = false;
                }
                if !p.library {
                    ui.add(
                        egui::TextEdit::singleline(&mut p.show)
                            .hint_text("show")
                            .desired_width(80.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut p.episode)
                            .hint_text("episode")
                            .desired_width(80.0),
                    );
                }
            });
        }
    });
    if prepared {
        ui.label(RichText::new("Save will finish the existing copy using these details.").small());
    }
    ui.add_space(cl::space::S1);
    ui.horizontal(|ui| {
        ui.add_enabled_ui(p.kind != CaptureKind::Guide || p.count > 0, |ui| {
            if pilot_chip(
                ui,
                LANDING_SAVE,
                "",
                "Save",
                TONE,
                "File this capture with the name and tags above",
            ) {
                actions.landing_save = true;
            }
        });
        if pilot_chip(
            ui,
            LANDING_DISCARD,
            "",
            if p.kind == CaptureKind::Guide {
                "Archive"
            } else {
                "Discard"
            },
            TONE,
            if p.kind == CaptureKind::Guide {
                "Close this recording and keep its source files in the library"
            } else {
                "Throw this capture away — deletes the file or folder"
            },
        ) {
            actions.landing_discard = true;
        }
    });
}

fn steps_recovery(
    ui: &mut egui::Ui,
    candidates: &[dpl_engine_steps::RecoveryCandidate],
    actions: &mut PaletteActions,
) {
    if pilot_chip(
        ui,
        STEPS_RECOVERY_REFRESH,
        "",
        "Find interrupted recordings",
        TONE,
        "Find unfinished step recordings in this library so you can review and save them",
    ) {
        actions.refresh_steps_recovery = true;
    }
    egui::ScrollArea::vertical()
        .max_height(110.0)
        .show(ui, |ui| {
            for (index, candidate) in candidates.iter().enumerate() {
                let key = PilotKey::new(candidate.dir.to_string_lossy().into_owned());
                ui.push_id(&candidate.dir, |ui| {
                    ui.horizontal(|ui| {
                        if pilot_chip(
                            ui,
                            STEPS_RECOVER.child(&key),
                            "",
                            "Recover",
                            TONE,
                            "Open this recording for review; recording stays stopped",
                        ) {
                            actions.recover_steps = Some(index);
                        }
                        let title = if candidate.seed_title.is_empty() {
                            "Untitled recording"
                        } else {
                            &candidate.seed_title
                        };
                        ui.label(format!(
                            "{} · {} steps",
                            truncate(title, 24),
                            candidate.count
                        ))
                        .on_hover_text(title);
                    });
                });
            }
        });
}

/// The REC pill — the palette collapsed while Steps records.
pub(crate) fn rec_pill(ui: &mut egui::Ui, count: u32, actions: &mut PaletteActions) {
    ui.horizontal_centered(|ui| {
        // The pulse: alpha breathes on the motion runtime's loop.
        let t = ui.input(|i| i.time);
        let p = cl::motion::HOTSPOT_PULSE.at(t, 0.0, 0);
        let alpha = 140 + (110.0 * (1.0 - p)) as u8;
        let c = Tone::Coral.color();
        let _ = cl::icon_label(
            ui,
            "rec",
            16.0,
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha),
        );
        ui.label(
            RichText::new(format!("REC · {count}"))
                .monospace()
                .color(Tone::Coral.color()),
        );
        if pilot_chip(
            ui,
            STEPS_MARK,
            "mark",
            "Mark",
            TONE,
            "Keep THIS moment as a step (Ctrl+Shift+X from anywhere)",
        ) {
            actions.steps_mark = true;
        }
        if pilot_chip(
            ui,
            STEPS_STOP,
            "stop",
            "Stop",
            TONE,
            "Stop recording and name your guide",
        ) {
            actions.steps_stop = true;
        }
        ui.ctx().request_repaint(); // the pulse never rests while recording
    });
}

/// A neubrutalist palette chip, painted from the ColdLight trait system
/// (`compose` → `ResolvedStyle`) — zero magic numbers, all of fill / edge /
/// hard-offset-shadow / ink sourced from `tokens/traits.json`. Compact
/// toolbar sizing is preserved; the authored hover/active states supply the
/// depth and the press (`[3,3]` → `[1,1]`). The back-glow is deliberately
/// omitted for these dense chips — its spread would bleed into neighbours
/// (the "lit-from-behind" glow is a hero-surface move). The `tip` is LAW —
/// every chip explains itself in layman language.
fn pilot_chip(
    ui: &mut egui::Ui,
    id: impl Into<egui_pilot_ai::PilotPath>,
    icon: &str,
    label: &str,
    tone: Tone,
    tip: &str,
) -> bool {
    // The chip's face: a painted registry icon, then the label (M2 — the
    // glyph used to ride inside the text; now icon and word are separate).
    const ICON: f32 = 14.0;
    const GAP: f32 = 5.0;
    let galley = (!label.is_empty()).then(|| {
        ui.painter()
            .layout_no_wrap(label.to_string(), FontId::proportional(13.0), cl::ink::BASE)
    });
    let content_w = ICON + galley.as_ref().map_or(0.0, |g| GAP + g.size().x);
    let (slot, resp) = ui.allocate_exact_size(egui::vec2(content_w + 24.0, 30.0), Sense::click());
    let state = if resp.is_pointer_button_down_on() {
        cl::TraitState::Active
    } else if resp.hovered() {
        cl::TraitState::Hover
    } else {
        cl::TraitState::Idle
    };
    // The capture palette is its own surface, so it gets its own row in
    // tokens/roles.json rather than a treatment written in here. A palette
    // chip is the ORDINARY kind — the REC button is the one that shouts.
    let b = cl::binding(SURFACE, cl::Intent::Chrome);
    let style = b.style(tone, state);
    let cr = CornerRadius::same(style.radius);
    let painter = ui.painter();
    // The hard offset shadow (a shape, never a blur) — the primary shadow the
    // trait authors; behind_shapes' glow is skipped here (dense-row bleed).
    if let Some(shadow) = style.shadows.first() {
        painter.add(egui::Shape::from(shadow.as_shape(slot, cr)));
    }
    painter.rect_filled(slot, cr, style.fill);
    if style.edge.width > 0.0 {
        painter.rect_stroke(slot, cr, style.edge, StrokeKind::Inside);
    }
    let start_x = slot.center().x - content_w / 2.0;
    cl::draw_icon(
        painter,
        icon,
        egui::Rect::from_center_size(
            egui::pos2(start_x + ICON / 2.0, slot.center().y),
            egui::vec2(ICON, ICON),
        ),
        style.ink,
    );
    if !label.is_empty() {
        painter.text(
            egui::pos2(start_x + ICON + GAP, slot.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            style.ink,
        );
    }
    ui.pilot_track(
        &resp,
        NodeMetadata::new(
            id,
            PilotRole::Button,
            if label.is_empty() { icon } else { label },
        ),
    );
    cl::tip(resp, tip).clicked()
}

pub(crate) fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}
