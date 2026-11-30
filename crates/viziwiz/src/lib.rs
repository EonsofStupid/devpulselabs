//! ViziWiz — the capture overlay (PV2), rebuilt in egui on the ported
//! engines. The palette is a compact ALWAYS-ON-TOP viewport with the old
//! four tabs (Img · Video · Session · Steps); region select is a borderless
//! fullscreen viewport over the FROZEN frame (`freeze_primary_to`) with the
//! magnifier loupe — the old app's own pattern, no window transparency
//! needed. While Steps records, the palette collapses to the REC pill.
//!
//! Every action calls an engine function and reports honestly in the
//! status line. Filing: `content_root()/inbox`, never-clobber names.
//!
//! Modules (the C2 alignment split): `palette` paints the palette + Save
//! card, `editor` is the frozen-frame region/polygon editor, `session`
//! the S1 session vehicle. State and every engine call live HERE.

use dpl_coldlight::Tone;
use dpl_engine_capture as cap;
use dpl_engine_steps::{
    normalize_meta_auto, CaptureMeta, Hotkey, RecoveryCandidate, StepsRecorder, StopResult,
};
use dpl_fabric::{Fabric, ShellEvent};
use dpl_landing::{
    CaptureKind, Destination, LandingMode, LandingPolicy, NameContext, BUCKET_SEEDS,
};
use egui::{ViewportBuilder, ViewportId};
use egui_pilot_ai::protocol::PilotViewportKey;
use egui_pilot_ai::ContextPilotExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub(crate) const TONE: Tone = Tone::Magenta; // wiredFRONT's tone — the capture family.
const PALETTE_KEY: &str = "devpulse.viziwiz.palette";

mod editor;
mod palette;
pub mod session;
mod steps;

use editor::{RegionSelect, SnipMode};
use palette::{PaletteActions, PaletteView, Tab};

/// The last successful still's SHAPE — Re-snip re-fires it against a
/// fresh frame without re-dragging (C1).
#[derive(Clone)]
enum LastSnip {
    Full,
    Window(u32),
    Region(cap::FracRect),
    Free(Vec<[f64; 2]>),
}

/// A capture waiting on the delay timer (C1): what to do when it fires.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PendingSnip {
    Full,
    Window,
    OpenEditor(SnipMode),
    Resnip,
}

/// A running video recording (record_ctl_to on its own thread).
struct VideoRec {
    stop: Arc<AtomicBool>,
    started: Instant,
    out: PathBuf,
    done: Arc<Mutex<Option<Result<cap::Recorded, String>>>>,
}

/// The C3 video matrix — engine ids + chip labels. AV1 is offered but
/// mp4 stays the default (CPU-heavy encode, the engine's own note).
pub(crate) const FORMATS: [(&str, &str); 3] =
    [("mp4", "MP4"), ("webm-vp9", "VP9"), ("webm-av1", "AV1")];
/// Audio modes — "system" needs a loopback device (Stereo Mix/virtual
/// cable on Windows); the engine errors honestly without one.
pub(crate) const AUDIO: [(&str, &str); 3] =
    [("none", "Silent"), ("system", "System"), ("mic", "Mic")];
/// Max-cap chip stops the recording automatically (touch law: a cycling
/// chip, not the old free-text seconds field — recorded deviation).
pub(crate) const CAPS: [(Option<u32>, &str); 4] = [
    (None, "no cap"),
    (Some(60), "1m"),
    (Some(300), "5m"),
    (Some(900), "15m"),
];

/// A capture waiting on the LandingCard (W9c) — any vehicle, one shape.
/// `path` is a file (still/video) or folder (session); guides use an empty
/// path until the engine files on Save.
pub(crate) struct PendingLanding {
    pub(crate) kind: CaptureKind,
    pub(crate) path: PathBuf,
    pub(crate) count: u32,
    pub(crate) name: String,
    /// Space/comma-separated entry; split on save.
    pub(crate) tags: String,
    /// General library ⇄ episode destination (guide strict-meta law).
    pub(crate) library: bool,
    pub(crate) show: String,
    pub(crate) episode: String,
}

/// Whether `land()` filed immediately or held for the card.
enum LandOutcome {
    Filed(String),
    Pending,
}

type GuideSaveResult = Result<(dpl_engine_steps::SavedGuide, CaptureMeta, u64), String>;

pub struct Viziwiz {
    open: bool,
    tab: Tab,
    status: String,
    rx: tokio::sync::broadcast::Receiver<ShellEvent>,
    /// Kept whole so a session can take a FRESH subscription at start —
    /// a broadcast receiver only sees traffic after it subscribes.
    fabric: Fabric,
    steps: Arc<StepsRecorder>,
    steps_note: Arc<Mutex<String>>,
    /// Stop acknowledges only after the capture worker is quiescent. Never
    /// wait for an OS capture call on the native paint thread.
    steps_stop: Option<std::sync::mpsc::Receiver<Result<StopResult, String>>>,
    recoverable_steps: Vec<RecoveryCandidate>,
    steps_prepared_meta: Option<CaptureMeta>,
    steps_save: Option<std::sync::mpsc::Receiver<GuideSaveResult>>,
    /// OS-global chords, queued on the hook thread, drained each frame.
    hotkeys: Arc<Mutex<Vec<Hotkey>>>,
    hook_wired: bool,
    /// The LandingCard's state — Some between capture-complete and Save/Discard.
    pending: Option<PendingLanding>,
    region: Option<RegionSelect>,
    video: Option<VideoRec>,
    /// The running session recording (S1), if any.
    session: Option<session::SessionRec>,
    windows: Vec<cap::WindowInfo>,
    picked_window: usize,
    /// C3 video matrix state — indices into FORMATS / AUDIO / CAPS.
    video_format: usize,
    video_audio: usize,
    video_cap: usize,
    /// false = primary screen, true = the picked window.
    video_window: bool,
    /// ffmpeg-enumerated microphones; filled when audio leaves Silent.
    audio_devices: Vec<cap::CaptureDevice>,
    picked_audio: usize,
    /// The last recording the engine verified and filed, with what it proved
    /// (frames + wall seconds) — what a drill measures after "saved".
    last_video: Option<(PathBuf, cap::Recorded)>,
    /// The capture delay in seconds — one chip cycles 0 → 3 → 5 → 10 (C1).
    delay: u8,
    /// A snap waiting out the delay; the status line counts it down.
    delay_armed: Option<(Instant, PendingSnip)>,
    /// The last successful still's shape — Re-snip's memory.
    last: Option<LastSnip>,
    /// W9: the operator's landing policy (mode + pattern), loaded from
    /// `.userdata`. Captures file ORGANIZED by it — never a flat dump.
    landing: LandingPolicy,
    /// A never-clobber sequence for the landing name template.
    land_seq: u32,
}

impl Viziwiz {
    pub fn new(fabric: &Fabric) -> Self {
        let steps_note = Arc::new(Mutex::new(String::new()));
        let note = Arc::clone(&steps_note);
        let sink_fabric = fabric.clone();
        // The FABRIC BRIDGE (the wiring pass): the recorder's FACTS reach
        // the fabric so the activity feed, status counter and the seam's
        // `/signals` see a recording live — State→Recording, Skip→Skipped,
        // stamped like every capture fact. The COMMAND that toggles
        // recording stays a direct call (`toggle_steps`), the faithful
        // single-process translation of PORT's cross-window `dpl:steps-cmd`.
        // Saved stays the index write-through's job (not double-emitted here).
        let sink: dpl_engine_steps::EventSink = Arc::new(move |ev| {
            if let Ok(mut n) = note.lock() {
                *n = format!("{ev:?}");
            }
            match &ev {
                dpl_engine_steps::StepsEvent::State { recording, count } => {
                    sink_fabric.publish_capture(dpl_fabric::CaptureEvent::Recording {
                        on: *recording,
                        count: *count,
                    });
                }
                dpl_engine_steps::StepsEvent::Skip(reason) => {
                    sink_fabric.publish_capture(dpl_fabric::CaptureEvent::Skipped {
                        reason: reason.clone(),
                    });
                }
                dpl_engine_steps::StepsEvent::Saved { .. } => {}
            }
        });
        Self {
            open: false,
            tab: Tab::Img,
            status: String::new(),
            rx: fabric.subscribe_shell(),
            fabric: fabric.clone(),
            steps: StepsRecorder::new(sink),
            steps_note,
            steps_stop: None,
            recoverable_steps: Vec::new(),
            steps_prepared_meta: None,
            steps_save: None,
            hotkeys: Arc::new(Mutex::new(Vec::new())),
            hook_wired: false,
            pending: None,
            region: None,
            video: None,
            session: None,
            windows: Vec::new(),
            picked_window: 0,
            video_format: 0,
            video_audio: 0,
            video_cap: 0,
            video_window: false,
            audio_devices: Vec::new(),
            picked_audio: 0,
            last_video: None,
            delay: 0,
            delay_armed: None,
            last: None,
            landing: LandingPolicy::load(&dpl_roots::userdata_root()),
            land_seq: 0,
        }
    }

    /// THE one write-through seam (signal-doctrine law 3): sidecar +
    /// index upsert + the `Saved` signal, identically for every vehicle.
    /// Capture NEVER fails because indexing did — a problem comes back
    /// as a status-line suffix (and a `Failed` signal); `Saved` fires
    /// ONLY after the write succeeded (signals report truth).
    fn index_and_signal(
        fabric: &dpl_fabric::Fabric,
        target: &Path,
        record: dpl_index::Record,
    ) -> String {
        let result = dpl_index::sidecar::write(target, &record)
            .and_then(|()| dpl_index::Index::open_default()?.upsert(&record));
        match result {
            Ok(()) => {
                fabric.publish_capture(dpl_fabric::CaptureEvent::Saved {
                    rel_path: record.rel_path,
                    kind: record.kind,
                    name: record.name,
                    location: record.location,
                    source: record.source,
                });
                String::new()
            }
            Err(e) => {
                fabric.publish_capture(dpl_fabric::CaptureEvent::Failed { error: e.clone() });
                format!(" · index: {e}")
            }
        }
    }

    /// X1 write-through for a fresh capture — builds the row, then the
    /// one seam above indexes + signals.
    fn index_capture(
        fabric: &dpl_fabric::Fabric,
        path: &Path,
        kind: CaptureKind,
        tags: &[String],
    ) -> String {
        let root = dpl_roots::content_root();
        let mut record = dpl_index::record_for_capture(path, &root, kind.as_str(), "viziwiz");
        record.tags = tags.to_vec();
        Self::index_and_signal(fabric, path, record)
    }

    /// The Save card's write-through (C2): the guide row carries the
    /// card's tags and — for an episode destination — the association,
    /// like the old `index_saved`. Same degrade law as `index_capture`.
    fn index_guide(fabric: &dpl_fabric::Fabric, path: &Path, meta: &CaptureMeta) -> String {
        let root = dpl_roots::content_root();
        let mut record =
            dpl_index::record_for_capture(path, &root, CaptureKind::Guide.as_str(), "viziwiz");
        record.tags = meta.tags.clone();
        if !meta.library {
            record.show_id = Some(meta.show.clone());
            record.episode_folder = Some(meta.episode.clone());
        }
        Self::index_and_signal(fabric, path, record)
    }

    /// X1 write-through for a finished VIDEO — the row carries the
    /// convention poster when it exists (C3; same degrade law).
    fn index_video(
        fabric: &dpl_fabric::Fabric,
        out: &Path,
        kind: CaptureKind,
        tags: &[String],
    ) -> String {
        let root = dpl_roots::content_root();
        let mut record = dpl_index::record_for_capture(out, &root, kind.as_str(), "viziwiz");
        record.tags = tags.to_vec();
        let poster = Self::poster_path(out);
        if poster.is_file() {
            if let Some(name) = poster.file_name() {
                let name = name.to_string_lossy();
                record.poster_rel_path = Some(match record.rel_path.rsplit_once('/') {
                    Some((parent, _)) => format!("{parent}/{name}"),
                    None => name.to_string(),
                });
            }
        }
        Self::index_and_signal(fabric, out, record)
    }

    fn inbox() -> Result<PathBuf, String> {
        let dir = dpl_roots::writable(&dpl_roots::content_root())?.join("inbox");
        std::fs::create_dir_all(&dir).map_err(|e| format!("inbox: {e}"))?;
        Ok(dir)
    }

    /// Never-clobber: `stem.ext`, then `stem-2.ext`, `stem-3.ext`…
    /// When `reserve_poster` is set (video), the companion `-poster.jpg`
    /// must also be free — stems must not collide across containers.
    fn unique_path(dir: &Path, stem: &str, ext: &str, reserve_poster: bool) -> PathBuf {
        let free = |s: &str| {
            let p = dir.join(format!("{s}.{ext}"));
            !p.exists() && (!reserve_poster || !Self::poster_path(&p).exists())
        };
        if free(stem) {
            return dir.join(format!("{stem}.{ext}"));
        }
        (2..)
            .map(|n| format!("{stem}-{n}"))
            .find(|s| free(s))
            .map(|s| dir.join(format!("{s}.{ext}")))
            .expect("unbounded range")
    }

    /// W9: `{date}` token from `compact_timestamp()` when YYYYMMDD-like.
    fn landing_date() -> String {
        let ts = dpl_engine_steps::compact_timestamp();
        if ts.len() >= 8 && ts[..8].chars().all(|c| c.is_ascii_digit()) {
            ts[..8].to_string()
        } else {
            String::new()
        }
    }

    /// Policy tags + card tags, deduped in order.
    fn merged_tags(landing: &LandingPolicy, p: &PendingLanding) -> Vec<String> {
        let mut tags = landing.pattern.tags.clone();
        for t in p.tags.split([' ', ',']).filter(|t| !t.is_empty()) {
            let t = t.to_string();
            if !tags.contains(&t) {
                tags.push(t);
            }
        }
        tags
    }

    /// Pre-fill a pending row from an on-disk artifact + policy defaults.
    fn seed_pending(
        &self,
        kind: CaptureKind,
        path: PathBuf,
        title: Option<&str>,
        count: u32,
    ) -> PendingLanding {
        let policy = self.landing.for_kind(kind);
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                policy.pattern.expand_name(&NameContext {
                    app: title,
                    title,
                    kind: kind.as_str(),
                    seq: self.land_seq,
                    date: "",
                })
            });
        PendingLanding {
            kind,
            path,
            count,
            name,
            tags: policy.pattern.tags.join(" "),
            library: true,
            show: String::new(),
            episode: String::new(),
        }
    }

    /// Index one pending artifact (Auto path and Save on the card).
    fn index_landing(&self, p: &PendingLanding) -> String {
        let tags = Self::merged_tags(&self.landing, p);
        match p.kind {
            CaptureKind::Image => Self::index_capture(&self.fabric, &p.path, p.kind, &tags),
            CaptureKind::Video => Self::index_video(&self.fabric, &p.path, p.kind, &tags),
            CaptureKind::Session => Self::index_session(&self.fabric, &p.path, p.kind, &tags),
            CaptureKind::Guide => String::new(),
        }
    }

    /// W9c: ONE landing path — Auto files + signals; Ask (and Guide always)
    /// holds the card. Guide strict-meta stays on Save.
    fn land(&mut self, pending: PendingLanding) -> LandOutcome {
        let guide = pending.kind == CaptureKind::Guide;
        if !guide && self.landing.mode == LandingMode::Auto {
            LandOutcome::Filed(self.index_landing(&pending))
        } else {
            self.pending = Some(pending);
            self.set_open(true);
            LandOutcome::Pending
        }
    }

    /// W9: the ORGANIZED landing target — `inbox/<bucket>/<kind>/<name>.<ext>`
    /// per the operator's policy (dir created), with a never-clobber,
    /// policy-expanded name (never a bare `pix`). Falls back to a flat inbox
    /// only when the policy has no bucket. This is the anti-dumping-ground seam
    /// every vehicle mints its path through.
    fn land_target(
        &mut self,
        kind: CaptureKind,
        ext: &str,
        title: Option<&str>,
    ) -> Result<PathBuf, String> {
        let inbox = Self::inbox()?;
        self.land_seq += 1;
        let seq = self.land_seq;
        let date = Self::landing_date();
        let policy = self.landing.for_kind(kind);
        let dir = match policy.inbox_subdir(kind) {
            Some(sub) => {
                let d = inbox.join(sub);
                std::fs::create_dir_all(&d).map_err(|e| format!("land dir: {e}"))?;
                d
            }
            None => inbox,
        };
        let stem = policy.pattern.expand_name(&NameContext {
            app: title,
            title,
            kind: kind.as_str(),
            seq,
            date: &date,
        });
        let reserve_poster = kind == CaptureKind::Video;
        Ok(Self::unique_path(&dir, &stem, ext, reserve_poster))
    }

    /// W9c: organized session folder — `inbox/<bucket>/session/<name>/`.
    fn land_dir(&mut self, kind: CaptureKind, title: Option<&str>) -> Result<PathBuf, String> {
        let inbox = Self::inbox()?;
        self.land_seq += 1;
        let seq = self.land_seq;
        let date = Self::landing_date();
        let policy = self.landing.for_kind(kind);
        let parent = match policy.inbox_subdir(kind) {
            Some(sub) => {
                let d = inbox.join(sub);
                std::fs::create_dir_all(&d).map_err(|e| format!("land dir: {e}"))?;
                d
            }
            None => inbox,
        };
        let stem = policy.pattern.expand_name(&NameContext {
            app: title,
            title,
            kind: kind.as_str(),
            seq,
            date: &date,
        });
        Ok(session::session_dir_in(&parent, &stem))
    }

    /// Still capture finished on disk — route through `land()`.
    fn finish_still(&mut self, ctx: &egui::Context, path: PathBuf) -> String {
        let pending = self.seed_pending(CaptureKind::Image, path.clone(), None, 0);
        match self.land(pending) {
            LandOutcome::Filed(warn) => format!(
                "saved {}{}{}",
                path.display(),
                warn,
                Self::copy_to_clipboard(ctx, &path)
            ),
            LandOutcome::Pending => format!(
                "saved {} — review on the Save card{}",
                path.display(),
                Self::copy_to_clipboard(ctx, &path)
            ),
        }
    }

    fn capture_blocked(&mut self) -> bool {
        if self.steps_save.is_some() {
            self.status = "Saving guide — keeping the source recording".into();
            true
        } else if self.steps_stop.is_some() {
            self.status = "Stopping steps — waiting for the current capture".into();
            true
        } else if self.pending.is_some() {
            self.status =
                "a capture is waiting on the Save card — finish that capture first".into();
            self.set_open(true);
            true
        } else if self.steps.has_pending() && !self.steps.status().recording {
            self.begin_steps_stop();
            true
        } else if self.steps.status().recording {
            self.status = "Finish the current steps recording first".into();
            true
        } else {
            false
        }
    }

    /// The repo's poster convention: `x.mp4` → `x-poster.jpg`.
    fn poster_path(video: &Path) -> PathBuf {
        let stem = video
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "vix".into());
        video.with_file_name(format!("{stem}-poster.jpg"))
    }

    /// THE one palette-visibility write (W8): every open/close funnels
    /// here so `PaletteVisibility` fires exactly once per real change.
    fn set_open(&mut self, open: bool) {
        if self.open != open {
            self.open = open;
            self.fabric
                .publish_capture(dpl_fabric::CaptureEvent::PaletteVisibility { visible: open });
        }
    }

    pub fn toggle(&mut self) {
        self.set_open(!self.open);
    }

    /// Harness: open the palette at boot (`--viziwiz`).
    pub fn open_now(&mut self) {
        self.set_open(true);
    }

    /// Harness: fire the Img/Full action through the real handler and
    /// report the status line (`--viziwiz-snap` — Law 2 without a mouse).
    pub fn snap_full_now(&mut self, ctx: &egui::Context) -> &str {
        self.snap_full(ctx);
        &self.status
    }

    /// Harness: start a session through the REAL handler
    /// (`--session-drill` — Law 2 without a mouse).
    pub fn session_start_now(&mut self) -> &str {
        self.start_session();
        &self.status
    }

    /// Harness: request the running session's stop.
    pub fn session_stop_now(&mut self) {
        self.stop_session();
    }

    /// True while a session records or its video leg is still closing.
    pub fn session_active(&self) -> bool {
        self.session.is_some()
    }

    /// True while recording or waiting for the Stop acknowledgement.
    pub fn steps_recording(&self) -> bool {
        self.steps.status().recording || self.steps_stop.is_some()
    }

    /// The guide copy is still running; the Save card retains its draft.
    pub fn steps_saving(&self) -> bool {
        self.steps_save.is_some()
    }

    /// The honest status line — the drill's verdict source.
    pub fn status_text(&self) -> &str {
        &self.status
    }

    /// The Steps toggle (Ctrl+Shift+9, OS-global since C2): start when
    /// idle, stop into the Save card when recording.
    pub fn toggle_steps(&mut self) {
        if self.steps_stop.is_some() || self.steps_save.is_some() {
            return;
        }
        if self.steps.status().recording || (self.steps.has_pending() && self.pending.is_none()) {
            self.stop_steps();
        } else {
            self.start_steps();
        }
    }

    pub fn mark_step(&mut self) {
        if self.steps_stop.is_some() || self.steps_save.is_some() {
            return;
        }
        if let Err(e) = self.steps.mark() {
            self.status = e;
        }
    }

    /// Blank meta for the recording-folder auto path — the operator's
    /// real name/tags/destination arrive via the Save card on stop (C2).
    /// General library here: the auto path must never block on a
    /// destination (the first hotkey drill caught `library: false`
    /// refusing every start).
    fn blank_meta() -> CaptureMeta {
        CaptureMeta {
            library: true,
            show: String::new(),
            episode: String::new(),
            name: String::new(),
            tags: Vec::new(),
        }
    }

    /// The `--steps-drill` seam (W5.3): start the Steps recorder through
    /// the REAL handler (the palette button / Ctrl+Shift+9 path), with
    /// self-capture allowed so the drill can demonstrate this very app.
    pub fn steps_start_drill_now(&mut self) -> &str {
        self.steps.set_allow_self(true);
        self.start_steps();
        self.status_text()
    }

    /// Drill: mark THIS moment through the real Mark path (always kept).
    pub fn steps_mark_now(&mut self) {
        self.mark_step();
    }

    /// Drill: captured step count, straight from the recorder.
    pub fn steps_count(&self) -> u32 {
        self.steps.status().count
    }

    /// Drill: stop through the real handler — the guide goes PENDING on
    /// the Save card exactly like the operator's flow.
    pub fn steps_stop_now(&mut self) -> &str {
        self.stop_steps();
        self.status_text()
    }

    /// Drill: file the pending guide through the REAL Save-card path
    /// (seeded name + write-through index), like any capture. The strict
    /// meta law still holds — the drill only fills what the operator
    /// would have typed (a fallback name, a "drill" tag).
    pub fn steps_save_now(&mut self) -> &str {
        if self.steps_save.is_some() {
            return self.status_text();
        }
        if let Some(p) = self.pending.as_mut() {
            if p.name.trim().is_empty() {
                p.name = "drill-guide".into();
            }
            if p.tags.trim().is_empty() {
                p.tags = "drill".into();
            }
        }
        self.save_landing();
        self.status_text()
    }

    fn start_steps(&mut self) {
        if self.video.is_some()
            || self.session.is_some()
            || self.region.is_some()
            || self.delay_armed.is_some()
        {
            self.status = "Finish the current capture before starting a guide".into();
            return;
        }
        if self.capture_blocked() {
            self.tab = Tab::Steps;
            return;
        }
        match Self::inbox().and_then(|inbox| {
            let meta = normalize_meta_auto(Self::blank_meta(), "guide")?;
            self.steps.start(&inbox, meta)
        }) {
            Ok(()) => {
                self.status = "steps: recording".into();
                self.fabric
                    .publish_capture(dpl_fabric::CaptureEvent::Started {
                        mode: "steps".into(),
                        target: String::new(),
                    });
            }
            Err(e) => self.status = format!("steps: {e}"),
        }
    }

    /// Stop keeps the session PENDING and opens the Save card seeded
    /// from the first captured window's title (C2 — the old flow).
    fn stop_steps(&mut self) {
        self.begin_steps_stop();
    }

    /// The LandingCard's Save — guides keep strict metadata; other kinds
    /// index the on-disk artifact with merged tags.
    fn save_landing(&mut self) {
        if self.steps_stop.is_some() || self.steps_save.is_some() {
            return;
        }
        let Some(p) = self.pending.as_ref() else {
            return;
        };
        if p.kind == CaptureKind::Guide {
            self.save_guide_landing();
        } else {
            self.save_file_landing();
        }
    }

    fn save_file_landing(&mut self) {
        let Some(p) = self.pending.take() else {
            return;
        };
        let warn = self.index_landing(&p);
        self.status = format!("saved {}{}", p.path.display(), warn);
    }

    fn save_guide_landing(&mut self) {
        let Some(p) = self.pending.as_ref() else {
            return;
        };
        let pending_tags = PendingLanding {
            kind: CaptureKind::Guide,
            path: PathBuf::new(),
            count: p.count,
            name: p.name.clone(),
            tags: p.tags.clone(),
            library: p.library,
            show: p.show.clone(),
            episode: p.episode.clone(),
        };
        let tags = Self::merged_tags(&self.landing, &pending_tags);
        let meta = self.steps_prepared_meta.clone().unwrap_or(CaptureMeta {
            library: p.library,
            show: p.show.trim().to_string(),
            episode: p.episode.trim().to_string(),
            name: p.name.trim().to_string(),
            tags,
        });
        self.begin_steps_save(meta);
    }

    fn discard_landing(&mut self) {
        if self.steps_stop.is_some() || self.steps_save.is_some() {
            return;
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.kind == CaptureKind::Guide)
        {
            match self.steps.discard() {
                Ok(()) => {
                    self.pending = None;
                    self.steps_prepared_meta = None;
                    self.status = "Recording archived — source files retained".into();
                }
                Err(error) => self.status = format!("Could not archive recording: {error}"),
            }
            return;
        }
        if let Some(p) = self.pending.take() {
            match p.kind {
                CaptureKind::Guide => unreachable!("guides handled above"),
                CaptureKind::Session => {
                    let _ = std::fs::remove_dir_all(&p.path);
                }
                CaptureKind::Video => {
                    let _ = std::fs::remove_file(&p.path);
                    let poster = Self::poster_path(&p.path);
                    if poster.is_file() {
                        let _ = std::fs::remove_file(&poster);
                    }
                }
                CaptureKind::Image => {
                    let _ = std::fs::remove_file(&p.path);
                }
            }
        }
        self.status = "capture discarded".into();
    }

    /// C1: land the written still on the OS clipboard too — egui's own
    /// image clipboard, no extra dependency. Failure is a status suffix,
    /// never a block.
    fn copy_to_clipboard(ctx: &egui::Context, path: &Path) -> String {
        match image::open(path) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    &rgba,
                );
                ctx.copy_image(color);
                " · copied".into()
            }
            Err(e) => format!(" · clipboard: {e}"),
        }
    }

    fn snap_full(&mut self, ctx: &egui::Context) {
        if self.capture_blocked() {
            return;
        }
        let target = self.land_target(CaptureKind::Image, "png", None);
        let result = target.and_then(|out| {
            let primary = cap::list_targets()
                .0
                .into_iter()
                .find(|m| m.is_primary)
                .ok_or("no primary monitor")?;
            cap::still_monitor_to(&out, primary.id)?;
            Ok(out)
        });
        self.status = match result {
            Ok(p) => {
                self.last = Some(LastSnip::Full);
                self.finish_still(ctx, p)
            }
            Err(e) => e,
        };
    }

    fn snap_window(&mut self, ctx: &egui::Context) {
        let Some(win) = self.windows.get(self.picked_window) else {
            self.status = "pick a window first".into();
            return;
        };
        let (id, title) = (win.id, win.title.clone());
        self.snap_window_id(ctx, id, &title);
    }

    fn snap_window_id(&mut self, ctx: &egui::Context, id: u32, title: &str) {
        if self.capture_blocked() {
            return;
        }
        let target = self.land_target(CaptureKind::Image, "png", Some(title));
        let result = target.and_then(|out| {
            cap::still_window_to(&out, id)?;
            Ok(out)
        });
        self.status = match result {
            Ok(p) => {
                self.last = Some(LastSnip::Window(id));
                format!("{} ({title})", self.finish_still(ctx, p))
            }
            Err(e) => e,
        };
    }

    /// Re-snip (C1): re-fire the LAST successful still's shape against a
    /// fresh frame — no re-dragging. Region/Free go straight at the live
    /// screen (the engine's `still_*_to`); no freeze ceremony.
    fn resnip(&mut self, ctx: &egui::Context) {
        let Some(last) = self.last.clone() else {
            self.status = "nothing snapped yet — Re-snip repeats the last shape".into();
            return;
        };
        match last {
            LastSnip::Full => self.snap_full(ctx),
            LastSnip::Window(id) => self.snap_window_id(ctx, id, "re-snip"),
            LastSnip::Region(frac) => {
                if self.capture_blocked() {
                    return;
                }
                let target = self.land_target(CaptureKind::Image, "png", None);
                let result = target.and_then(|out| {
                    cap::still_region_to(&out, frac)?;
                    Ok(out)
                });
                self.status = match result {
                    Ok(p) => self.finish_still(ctx, p),
                    Err(e) => e,
                };
            }
            LastSnip::Free(points) => {
                if self.capture_blocked() {
                    return;
                }
                let target = self.land_target(CaptureKind::Image, "png", None);
                let result = target.and_then(|out| {
                    cap::still_freeform_to(&out, &points)?;
                    Ok(out)
                });
                self.status = match result {
                    Ok(p) => self.finish_still(ctx, p),
                    Err(e) => e,
                };
            }
        }
    }

    /// Fire a pending snap NOW, or arm the delay countdown (C1).
    fn arm_or_fire(&mut self, pending: PendingSnip, ctx: &egui::Context) {
        if self.delay == 0 {
            self.fire(pending, ctx);
        } else {
            let deadline = Instant::now() + std::time::Duration::from_secs(u64::from(self.delay));
            self.delay_armed = Some((deadline, pending));
            self.status = format!("snapping in {}s…", self.delay);
        }
    }

    fn fire(&mut self, pending: PendingSnip, ctx: &egui::Context) {
        if self.capture_blocked() {
            return;
        }
        match pending {
            PendingSnip::Full => self.snap_full(ctx),
            PendingSnip::Window => self.snap_window(ctx),
            PendingSnip::OpenEditor(mode) => self.begin_editor(ctx, mode),
            PendingSnip::Resnip => self.resnip(ctx),
        }
    }

    /// Start→Stop recording with the C3 matrix: screen or the picked
    /// window, 720p (the old default; the engine downscales), format +
    /// audio + cap from the chips. The engine owns every refusal.
    fn start_video(&mut self) {
        if self.capture_blocked() {
            return;
        }
        let (format_id, format_label) = FORMATS[self.video_format];
        let (audio_id, audio_label) = AUDIO[self.video_audio];
        let (cap_secs, _) = CAPS[self.video_cap];
        let target = if self.video_window {
            match self.windows.get(self.picked_window) {
                Some(w) => cap::RecTarget::Window(w.id),
                None => {
                    self.status = "pick a window first (Img tab scans them)".into();
                    return;
                }
            }
        } else {
            match cap::list_targets().0.into_iter().find(|m| m.is_primary) {
                Some(m) => cap::RecTarget::Monitor(m.id),
                None => {
                    self.status = "no primary monitor".into();
                    return;
                }
            }
        };
        // A mode that records audio needs a device: the picked one,
        // else the first enumerated — the engine refuses honestly when
        // "system" has none at all.
        let device = if audio_id == "none" {
            None
        } else {
            self.audio_devices
                .get(self.picked_audio)
                .or_else(|| self.audio_devices.first())
                .map(|d| d.id().to_string())
        };
        let result = self
            .land_target(CaptureKind::Video, cap::ext_for_format(format_id), None)
            .and_then(|out| {
                let stop = Arc::new(AtomicBool::new(false));
                let done = Arc::new(Mutex::new(None));
                let (t_stop, t_done, t_out) = (Arc::clone(&stop), Arc::clone(&done), out.clone());
                let opts = cap::VideoOpts {
                    height: 720,
                    format: format_id.into(),
                    audio: audio_id.into(),
                    audio_device: device,
                    max_seconds: cap_secs,
                };
                std::thread::Builder::new()
                    .name("viziwiz-video".into())
                    .spawn(move || {
                        let r =
                            cap::record_ctl_to(&t_out.to_string_lossy(), target, &opts, &t_stop);
                        if r.is_ok() {
                            let poster = Self::poster_path(&t_out);
                            cap::poster_for(&t_out.to_string_lossy(), &poster.to_string_lossy());
                        }
                        *t_done.lock().expect("video done lock") = Some(r);
                    })
                    .map_err(|e| format!("spawn: {e}"))?;
                Ok(VideoRec {
                    stop,
                    started: Instant::now(),
                    out,
                    done,
                })
            });
        match result {
            Ok(v) => {
                self.fabric
                    .publish_capture(dpl_fabric::CaptureEvent::Started {
                        mode: "video".into(),
                        target: v.out.display().to_string(),
                    });
                self.status = format!(
                    "recording {} · {format_label} · {audio_label}",
                    v.out.display()
                );
                self.video = Some(v);
            }
            Err(e) => self.status = e,
        }
    }

    /// Re-scan microphones through the bundled ffmpeg and return how many it
    /// found. A scan that cannot run is an error the status line shows — never
    /// a silently empty picker.
    fn refresh_audio_devices(&mut self) -> Result<usize, String> {
        let devices = cap::list_capture_devices()?;
        self.audio_devices = devices
            .into_iter()
            .filter(|d| d.kind == cap::DeviceKind::Audio)
            .collect();
        Ok(self.audio_devices.len())
    }

    /// Harness: start a recording through the REAL handler, optionally
    /// pinning the format (`--video-format`) and the audio mode
    /// (`--video-audio`). A mode with audio scans the real devices first and
    /// uses the first one found — exactly what the palette does when the
    /// operator leaves Silent without picking.
    pub fn video_start_now(&mut self, format: Option<&str>, audio: Option<&str>) -> &str {
        if let Some(f) = format {
            match FORMATS.iter().position(|(id, _)| *id == f) {
                Some(i) => self.video_format = i,
                None => {
                    self.status = format!("unknown video format {f:?}");
                    return &self.status;
                }
            }
        }
        if let Some(a) = audio {
            match AUDIO.iter().position(|(id, _)| *id == a) {
                Some(i) => self.video_audio = i,
                None => {
                    self.status = format!("unknown audio mode {a:?}");
                    return &self.status;
                }
            }
            if a != "none" {
                match self.refresh_audio_devices() {
                    Ok(0) => {
                        self.status = format!("audio {a}: no audio devices found");
                        return &self.status;
                    }
                    Ok(_) => self.picked_audio = 0,
                    Err(e) => {
                        self.status = format!("audio devices: {e}");
                        return &self.status;
                    }
                }
            }
        }
        self.start_video();
        &self.status
    }

    /// The last recording the engine verified and filed, with what it proved.
    pub fn last_video(&self) -> Option<(&Path, cap::Recorded)> {
        self.last_video.as_ref().map(|(p, r)| (p.as_path(), *r))
    }

    /// True while a recording runs or its thread is still closing.
    pub fn video_active(&self) -> bool {
        self.video.is_some()
    }

    /// Harness: request the running recording's stop.
    pub fn video_stop_now(&mut self) {
        self.stop_video();
    }

    fn stop_video(&mut self) {
        if let Some(v) = &self.video {
            v.stop.store(true, Ordering::Release);
            self.status = format!("stopping {}", v.out.display());
        }
    }

    /// Start a SESSION (S1): the folder artifact, the video leg on its
    /// thread, and a fresh fabric subscription feeding events.jsonl.
    fn start_session(&mut self) {
        if self.session.is_some() {
            return;
        }
        if self.capture_blocked() {
            return;
        }
        let rx = self.fabric.subscribe_shell();
        let rx_capture = self.fabric.subscribe_capture();
        let result = self.land_dir(CaptureKind::Session, None).and_then(|dir| {
            std::fs::create_dir_all(&dir).map_err(|e| format!("session: {e}"))?;
            let events = session::EventLog::create(&dir.join("events.jsonl"))?;
            let stop = Arc::new(AtomicBool::new(false));
            let done = Arc::new(Mutex::new(None));
            session::spawn_video(&dir, Arc::clone(&stop), Arc::clone(&done))?;
            Ok(session::SessionRec {
                dir,
                stop,
                started: Instant::now(),
                done,
                rx,
                rx_capture,
                events,
            })
        });
        match result {
            Ok(s) => {
                self.fabric
                    .publish_capture(dpl_fabric::CaptureEvent::Started {
                        mode: "session".into(),
                        target: s.dir.display().to_string(),
                    });
                self.status = format!("session recording {}", s.dir.display());
                self.session = Some(s);
            }
            Err(e) => self.status = e,
        }
    }

    fn stop_session(&mut self) {
        if let Some(s) = &self.session {
            s.stop.store(true, Ordering::Release);
            self.status = format!("stopping {}", s.dir.display());
        }
    }

    /// X1 write-through for a finished (or partial) session FOLDER —
    /// kind "session", poster when the video leg produced one. Same
    /// status-line degrade law as `index_capture`.
    fn index_session(
        fabric: &dpl_fabric::Fabric,
        dir: &Path,
        kind: CaptureKind,
        tags: &[String],
    ) -> String {
        let root = dpl_roots::content_root();
        let mut record = dpl_index::record_for_capture(dir, &root, kind.as_str(), "viziwiz");
        record.tags = tags.to_vec();
        if dir.join("session.jpg").is_file() {
            record.poster_rel_path = Some(format!("{}/session.jpg", record.rel_path));
        }
        Self::index_and_signal(fabric, dir, record)
    }

    /// Install the OS-global hook ONCE (first frame): chords queue on the
    /// hook thread and wake the UI — never any work over there (C2).
    fn wire_hotkeys(&mut self, ctx: &egui::Context) {
        if self.hook_wired {
            return;
        }
        self.hook_wired = true;
        let queue = Arc::clone(&self.hotkeys);
        let repaint = ctx.clone();
        // Claim the chords at boot (R314): the first DevPULSE window on this
        // computer owns them; a second window's chords stay with the first.
        dpl_engine_steps::shortcuts().ours();
        let sink: dpl_engine_steps::HotkeySink = Arc::new(move |hotkey| {
            if !dpl_engine_steps::shortcuts().ours() {
                return;
            }
            if let Ok(mut q) = queue.lock() {
                q.push(hotkey);
            }
            repaint.request_repaint();
        });
        dpl_engine_steps::install_hook(&self.steps, Some(sink));
    }

    /// Drive the overlay for this frame: consume summons + chords, then
    /// render the palette viewport (or the REC pill) and the editor.
    pub fn ui(&mut self, ctx: &egui::Context) {
        self.wire_hotkeys(ctx);
        self.poll_steps_save();
        self.poll_steps_stop();
        if self.steps_stop.is_none()
            && self.pending.is_none()
            && self.steps.has_pending()
            && !self.steps.status().recording
        {
            self.begin_steps_stop();
        }
        if self.steps_stop.is_some() || self.steps_save.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
        while let Ok(ev) = self.rx.try_recv() {
            if ev == ShellEvent::ViziwizSummon {
                self.set_open(true);
            }
        }
        let fired: Vec<Hotkey> = self
            .hotkeys
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default();
        for hotkey in fired {
            match hotkey {
                Hotkey::Palette => self.toggle(),
                Hotkey::ToggleSteps => self.toggle_steps(),
                // No error spam when idle — the old hotkey semantics.
                Hotkey::MarkStep => {
                    if self.steps.status().recording {
                        self.mark_step();
                    }
                }
            }
        }

        // A finished video thread reports once.
        if let Some(v) = &self.video {
            let done = v.done.lock().expect("video done lock").take();
            if let Some(result) = done {
                let out = v.out.clone();
                self.status = match result {
                    Ok(recorded) => {
                        let frames = recorded.frames;
                        let lost = recorded.lost_note();
                        self.last_video = Some((out.clone(), recorded));
                        let pending = self.seed_pending(CaptureKind::Video, out.clone(), None, 0);
                        match self.land(pending) {
                            LandOutcome::Filed(warn) => {
                                format!("saved {} ({frames} frames){lost}{warn}", out.display())
                            }
                            LandOutcome::Pending => format!(
                                "saved {} ({frames} frames){lost} — review on the Save card",
                                out.display()
                            ),
                        }
                    }
                    Err(e) => format!("video: {e}"),
                };
                self.video = None;
            }
        }

        // The running session: drain observed fabric traffic into the
        // track every frame; a finished video leg files the folder once.
        // A video ERROR still files — events.jsonl makes it a partial
        // session, and files are the truth.
        if let Some(s) = &mut self.session {
            s.drain();
            let done = s.done.lock().expect("session done lock").take();
            if let Some(result) = done {
                let dir = s.dir.clone();
                let n = s.events.count();
                let pending = self.seed_pending(CaptureKind::Session, dir.clone(), None, 0);
                let suffix = match self.land(pending) {
                    LandOutcome::Filed(warn) => warn,
                    LandOutcome::Pending => " — review on the Save card".into(),
                };
                self.status = match result {
                    Ok(recorded) => format!(
                        "session saved {} ({} frames · {n} events){}{suffix}",
                        dir.display(),
                        recorded.frames,
                        recorded.lost_note()
                    ),
                    Err(e) => format!("session video: {e} · partial kept ({n} events){suffix}",),
                };
                self.session = None;
            }
        }

        // The delay countdown (C1): fire when it elapses, tick otherwise.
        if let Some((deadline, pending)) = self.delay_armed {
            let now = Instant::now();
            if now >= deadline {
                self.delay_armed = None;
                self.fire(pending, ctx);
            } else {
                let left = (deadline - now).as_secs() + 1;
                self.status = format!("snapping in {left}s…");
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }

        if self.region.is_some() {
            self.region_viewport(ctx);
        }

        let recording_steps = self.steps.status().recording && self.steps_stop.is_none();
        if !self.open && !recording_steps {
            return;
        }

        // Sizes carry the claymorphic plate's chrome: a thin WELL gutter (6)
        // for the plate's directional shadow to fall into + the clay inner
        // margin (10) on each side.
        let size = if recording_steps {
            egui::vec2(248.0, 76.0)
        } else if self.pending.is_some() || self.tab == Tab::Steps {
            // The LandingCard needs the extra rows.
            egui::vec2(396.0, 400.0)
        } else {
            egui::vec2(396.0, 290.0)
        };
        let builder = ViewportBuilder::default()
            .with_title("ViziWiz")
            .with_inner_size(size)
            .with_always_on_top()
            .with_decorations(false)
            .with_resizable(false);

        // Immediate viewport: state lives here, the closure just paints.
        // The pending guide is LENT to the closure — its text fields edit
        // in place; Save/Discard come back as actions.
        let mut actions = PaletteActions::default();
        let tab = self.tab;
        let status = self.status.clone();
        let steps_state = self.steps.status();
        let steps_stopping = self.steps_stop.is_some();
        let steps_saving = self.steps_save.is_some();
        let steps_prepared = self.steps_prepared_meta.is_some();
        let recoverable_steps = &self.recoverable_steps;
        let mut pending = self.pending.take();
        let video_elapsed = self.video.as_ref().map(|v| v.started.elapsed().as_secs());
        let session_state = self
            .session
            .as_ref()
            .map(|s| (s.started.elapsed().as_secs(), s.events.count()));
        let windows: Vec<String> = self
            .windows
            .iter()
            .map(|w| format!("{} — {}", w.app, w.title))
            .collect();
        let picked = self.picked_window;
        let delay = self.delay;
        let video_window = self.video_window;
        let format_label = FORMATS[self.video_format].1;
        let audio_label = AUDIO[self.video_audio].1;
        let audio_silent = AUDIO[self.video_audio].0 == "none";
        let cap_label = CAPS[self.video_cap].1;
        let audio_devices = self.audio_devices.clone();
        let picked_audio = self.picked_audio;
        let note = self
            .steps_note
            .lock()
            .map(|n| n.clone())
            .unwrap_or_default();
        let landing_mode = self.landing.mode;
        let landing_bucket = self
            .landing
            .pattern
            .destination
            .bucket()
            .unwrap_or("scratch")
            .to_string();

        let mut close_requested = false;
        ctx.pilot_show_viewport_immediate(
            PilotViewportKey::new(PALETTE_KEY),
            ViewportId::from_hash_of("viziwiz"),
            builder,
            |ctx, _| {
                close_requested = ctx.input(|input| input.viewport().close_requested());
                egui::CentralPanel::default()
                    // The recessed WELL behind the plate — a thin gutter the
                    // claymorphic plate's directional shadow falls into.
                    .frame(
                        egui::Frame::new()
                            .fill(dpl_coldlight::surface::WELL)
                            .inner_margin(egui::Margin::same(6)),
                    )
                    .show(ctx, |ui| {
                        // The palette rides a claymorphic passive plane (the
                        // trait system, not a bespoke frame) — a soft extruded
                        // plate the dense capture chrome sits IN.
                        dpl_coldlight::clay()
                            .margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if steps_state.recording && !steps_stopping {
                                    palette::rec_pill(ui, steps_state.count, &mut actions);
                                } else {
                                    palette::palette(
                                        ui,
                                        &PaletteView {
                                            tab,
                                            status: &status,
                                            windows: &windows,
                                            picked,
                                            video_elapsed,
                                            video_window,
                                            format_label,
                                            audio_label,
                                            audio_silent,
                                            cap_label,
                                            audio_devices: &audio_devices,
                                            picked_audio,
                                            session_state,
                                            steps_note: &note,
                                            steps_stopping,
                                            steps_saving,
                                            steps_prepared,
                                            recoverable_steps,
                                            delay,
                                            landing_mode,
                                            landing_bucket: &landing_bucket,
                                        },
                                        pending.as_mut(),
                                        &mut actions,
                                    );
                                }
                            });
                    });
            },
        );
        actions.close |= close_requested;
        self.pending = pending;

        self.apply(actions, ctx);
        // A Stop requested by this frame's button needs another paint even
        // when the palette was already open and emitted no visibility fact.
        if self.steps_stop.is_some() || self.steps_save.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
    }

    fn apply(&mut self, actions: PaletteActions, ctx: &egui::Context) {
        if let Some(tab) = actions.tab {
            self.tab = tab;
            if tab == Tab::Img && self.windows.is_empty() {
                self.windows = cap::list_targets().1;
            }
        }
        if let Some(idx) = actions.pick_window {
            self.picked_window = idx;
        }
        if actions.close {
            self.set_open(false);
        }
        if actions.cycle_delay {
            self.delay = match self.delay {
                0 => 3,
                3 => 5,
                5 => 10,
                _ => 0,
            };
            self.status = if self.delay == 0 {
                "delay off".into()
            } else {
                format!("delay {}s", self.delay)
            };
        }
        if actions.snap_full {
            self.arm_or_fire(PendingSnip::Full, ctx);
        }
        if actions.snap_window {
            self.arm_or_fire(PendingSnip::Window, ctx);
        }
        if actions.begin_region {
            self.arm_or_fire(PendingSnip::OpenEditor(SnipMode::Rect), ctx);
        }
        if actions.begin_free {
            self.arm_or_fire(PendingSnip::OpenEditor(SnipMode::Free), ctx);
        }
        if actions.resnip {
            self.arm_or_fire(PendingSnip::Resnip, ctx);
        }
        if actions.refresh_windows {
            self.windows = cap::list_targets().1;
            self.status = format!("{} windows", self.windows.len());
        }
        if actions.cycle_format {
            self.video_format = (self.video_format + 1) % FORMATS.len();
            self.status = format!("format {}", FORMATS[self.video_format].1);
        }
        if actions.cycle_audio {
            self.video_audio = (self.video_audio + 1) % AUDIO.len();
            self.status = format!("audio {}", AUDIO[self.video_audio].1);
            // Leaving Silent needs the device list; enumerate once.
            if AUDIO[self.video_audio].0 != "none" && self.audio_devices.is_empty() {
                match self.refresh_audio_devices() {
                    Ok(0) => {
                        self.status = format!(
                            "audio {} · no devices found (system needs a loopback device)",
                            AUDIO[self.video_audio].1
                        );
                    }
                    Ok(_) => {}
                    Err(e) => self.status = format!("audio devices: {e}"),
                }
            }
        }
        if actions.refresh_audio {
            self.status = match self.refresh_audio_devices() {
                Ok(n) => format!("{n} audio devices"),
                Err(e) => format!("audio devices: {e}"),
            };
        }
        if let Some(idx) = actions.pick_audio {
            self.picked_audio = idx;
        }
        if actions.cycle_cap {
            self.video_cap = (self.video_cap + 1) % CAPS.len();
            self.status = format!("cap {}", CAPS[self.video_cap].1);
        }
        if actions.toggle_video_target {
            self.video_window = !self.video_window;
            if self.video_window && self.windows.is_empty() {
                self.windows = cap::list_targets().1;
            }
        }
        if actions.video_start {
            self.start_video();
        }
        if actions.session_start {
            self.start_session();
        }
        if actions.session_stop {
            self.stop_session();
        }
        if actions.video_stop {
            self.stop_video();
        }
        if actions.steps_start {
            self.start_steps();
        }
        if actions.steps_mark {
            self.mark_step();
        }
        if actions.steps_stop {
            self.stop_steps();
        }
        if actions.refresh_steps_recovery {
            self.refresh_steps_recovery();
        }
        if let Some(index) = actions.recover_steps {
            self.recover_steps(index);
        }
        if actions.landing_save {
            self.save_landing();
        }
        if actions.landing_discard {
            self.discard_landing();
        }
        if actions.cycle_landing_mode {
            self.landing.mode = match self.landing.mode {
                LandingMode::Auto => LandingMode::Ask,
                LandingMode::Ask => LandingMode::Auto,
            };
            let _ = dpl_roots::writable(&dpl_roots::userdata_root())
                .map(|userdata| self.landing.save(&userdata));
            self.status = format!(
                "landing: {}",
                match self.landing.mode {
                    LandingMode::Auto => "auto",
                    LandingMode::Ask => "ask",
                }
            );
        }
        if actions.cycle_bucket {
            Self::cycle_bucket(&mut self.landing);
            let _ = dpl_roots::writable(&dpl_roots::userdata_root())
                .map(|userdata| self.landing.save(&userdata));
            if let Some(b) = self.landing.pattern.destination.bucket() {
                self.status = format!("bucket: {b}");
            }
        }
    }

    fn cycle_bucket(landing: &mut LandingPolicy) {
        let current = landing
            .pattern
            .destination
            .bucket()
            .unwrap_or("scratch")
            .to_string();
        let mut options: Vec<String> = BUCKET_SEEDS.iter().map(|s| (*s).to_string()).collect();
        if !options.iter().any(|s| s == &current) {
            options.push(current.clone());
        }
        let idx = options.iter().position(|s| s == &current).unwrap_or(0);
        let next = options[(idx + 1) % options.len()].clone();
        landing.pattern.destination = Destination::LibraryBucket { bucket: next };
    }
}

/// Seed a Save-card name from the first captured window's title —
/// Scribe-style: "Downloads - File Explorer" suggests "downloads". The
/// trailing " - App" segment drops; the rest kebab-ifies. The operator
/// edits from there; the STRICT law applies on save.
fn seed_name(title: &str) -> String {
    let base = title
        .rsplit_once(" - ")
        .map(|(head, _)| head)
        .unwrap_or(title);
    let mut out = String::new();
    for c in base.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    // Window titles can be paths hundreds of chars long — an unclamped
    // seed mints folders that break Win32 cwd limits (seen live in the
    // W5.3 drill). 48 chars keeps names readable and filesystem-safe.
    out.truncate(48);
    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_path_never_clobbers() {
        let dir = std::env::temp_dir().join(format!("dpl-viziwiz-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = Viziwiz::unique_path(&dir, "pix", "png", false);
        assert!(first.ends_with("pix.png"));
        std::fs::write(&first, b"x").unwrap();
        let second = Viziwiz::unique_path(&dir, "pix", "png", false);
        assert!(second.ends_with("pix-2.png"), "{second:?}");
        std::fs::write(&second, b"x").unwrap();
        assert!(Viziwiz::unique_path(&dir, "pix", "png", false).ends_with("pix-3.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn video_stems_never_share_a_poster() {
        let dir = std::env::temp_dir().join(format!("dpl-vix-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = Viziwiz::unique_path(&dir, "clip", "mp4", true);
        assert!(first.ends_with("clip.mp4"));
        std::fs::write(&first, b"x").unwrap();
        std::fs::write(Viziwiz::poster_path(&first), b"x").unwrap();
        let second = Viziwiz::unique_path(&dir, "clip", "webm", true);
        assert!(
            second.ends_with("clip-2.webm"),
            "a webm must not reuse the mp4's stem (poster collision): {second:?}"
        );
        assert!(Viziwiz::poster_path(&second).ends_with("clip-2-poster.jpg"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn truncate_is_char_safe() {
        assert_eq!(palette::truncate("short", 30), "short");
        assert_eq!(palette::truncate("ABCDEFGHIJ", 5), "ABCD…");
    }

    #[test]
    fn seed_name_strips_the_app_and_kebabs() {
        assert_eq!(seed_name("Downloads - File Explorer"), "downloads");
        assert_eq!(
            seed_name("Users & Auth — Setup - Google Chrome"),
            "users-auth-setup"
        );
        assert_eq!(seed_name("Notepad"), "notepad");
        assert_eq!(seed_name(""), "", "empty seeds stay empty — the law asks");
        let monster = format!("C:\\{} - Console", "very\\deep\\path\\".repeat(20));
        assert!(
            seed_name(&monster).len() <= 48,
            "path-length titles clamp to filesystem-safe names"
        );
    }
}
