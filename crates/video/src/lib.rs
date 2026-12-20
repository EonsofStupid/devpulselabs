//! Looping video → egui texture, the ADR-009 way: ffmpeg is a SUBPROCESS,
//! never a crate dep. One `ffmpeg -re -stream_loop -1 … -f rawvideo` pipe
//! per playing loop; a reader thread owns the pipe and publishes the newest
//! frame into a shared slot; the UI thread uploads it as a texture when it
//! changes. Decode happens at backdrop resolution (`DECODE_W×DECODE_H`,
//! cover-cropped by ffmpeg itself) — the loop sits under a 70% scrim, so
//! full-res decode would be pure waste.
//!
//! Failure is honest and quiet: no ffmpeg → no frames (callers paint the
//! poster/aurora instead), with a cooldown retry — never a panic, never a
//! spawn storm.

pub mod clip;

use dpl_proc::supervised::Owned;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Decode size — 16:9, cover-cropped by ffmpeg (`force_original_aspect_ratio
/// =increase` + center crop), so every frame is exactly this many pixels.
pub const DECODE_W: usize = 960;
pub const DECODE_H: usize = 540;
pub(crate) const FRAME_BYTES: usize = DECODE_W * DECODE_H * 4;
/// After a spawn/pipe failure, wait this long before trying ffmpeg again.
const RETRY_COOLDOWN: Duration = Duration::from_secs(10);
/// A loop no frame painted for this long is dropped, and its ffmpeg with it
/// (retired merge 11; known broken #19: every video ever shown used to keep
/// an endless ffmpeg until the app closed).
const EVICT_AFTER: Duration = Duration::from_secs(2);

static FFMPEG: OnceLock<PathBuf> = OnceLock::new();

/// The managed ffmpeg binary (same injection contract as the capture
/// engine). An uninjected player fails honestly and never searches PATH.
pub fn set_ffmpeg_path(p: PathBuf) {
    let _ = FFMPEG.set(p);
}

/// Whether an ffmpeg path was injected — surfaces use this to tell
/// "still decoding" apart from "this install has no media engine".
pub fn ffmpeg_available() -> bool {
    FFMPEG.get().is_some()
}

pub(crate) fn ffmpeg_program() -> PathBuf {
    FFMPEG
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("__devpulse_embedded_ffmpeg_not_configured__"))
}

/// The args for a realtime, endless, cover-cropped rawvideo pipe.
/// `-re` paces decode at the stream's native rate; `-stream_loop -1` loops
/// the input forever, so the pipe never ends.
fn pipe_args(path: &Path) -> Vec<String> {
    vec![
        "-v".into(),
        "error".into(),
        "-re".into(),
        "-stream_loop".into(),
        "-1".into(),
        "-i".into(),
        path.to_string_lossy().into_owned(),
        "-an".into(),
        "-vf".into(),
        format!(
            "scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}",
            w = DECODE_W,
            h = DECODE_H
        ),
        "-f".into(),
        "rawvideo".into(),
        "-pix_fmt".into(),
        "rgba".into(),
        "-".into(),
    ]
}

struct Shared {
    /// The newest decoded frame (RGBA, FRAME_BYTES long) + its sequence
    /// number. The reader writes, the UI thread reads — one slot is enough,
    /// a backdrop drops frames instead of queueing them.
    frame: Mutex<(u64, Vec<u8>)>,
    seq: AtomicU64,
    stop: AtomicBool,
    /// The running ffmpeg, owned here rather than by the reader thread, so
    /// stopping the player stops ffmpeg at once, even while the reader is
    /// blocked on a read that would never finish.
    child: Mutex<Option<Owned>>,
}

/// A lock that a panic elsewhere cannot turn into a second panic: the frame
/// slot and the child are whole after any write.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One looping video. `Clone` is cheap (Arc) so the handle can live in egui
/// temp memory. Dropping the LAST handle stops the reader and reaps ffmpeg.
#[derive(Clone)]
pub struct Player {
    shared: Arc<Shared>,
    /// UI-thread state, deliberately outside `Shared`.
    tex: Arc<Mutex<PlayerTex>>,
}

#[derive(Default)]
struct PlayerTex {
    handle: Option<egui::TextureHandle>,
    uploaded_seq: u64,
}

impl Player {
    /// Spawn the loop for `path`. Returns immediately; frames appear when
    /// ffmpeg delivers them (or never, if ffmpeg is absent — that's the
    /// poster path).
    pub fn open(path: PathBuf) -> Self {
        Self::reading(move || {
            let mut command = Command::new(ffmpeg_program());
            command.args(pipe_args(&path));
            command
        })
    }

    /// A player over whatever `command` makes; the reader asks for a fresh
    /// one on each (re)start. Production passes ffmpeg; tests pass a fixture.
    fn reading(command: impl Fn() -> Command + Send + 'static) -> Self {
        let shared = Arc::new(Shared {
            frame: Mutex::new((0, Vec::new())),
            seq: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            child: Mutex::new(None),
        });
        let reader = Arc::clone(&shared);
        // No thread means no frames: the caller paints the poster, as it
        // does when ffmpeg is absent.
        let _ = std::thread::Builder::new()
            .name("dpl-video-loop".into())
            .spawn(move || reader_loop(&reader, &command));
        Self {
            shared,
            tex: Arc::new(Mutex::new(PlayerTex::default())),
        }
    }

    /// The current frame as a texture, uploading only when a new frame
    /// arrived. `None` until the first frame lands.
    pub fn texture(&self, ctx: &egui::Context) -> Option<egui::TextureId> {
        let latest = self.shared.seq.load(Ordering::Acquire);
        let mut tex = lock(&self.tex);
        if latest > tex.uploaded_seq {
            let guard = lock(&self.shared.frame);
            if guard.1.len() == FRAME_BYTES {
                let image =
                    egui::ColorImage::from_rgba_unmultiplied([DECODE_W, DECODE_H], &guard.1);
                match &mut tex.handle {
                    Some(h) => h.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        tex.handle = Some(ctx.load_texture(
                            "dpl-video-loop",
                            image,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
                tex.uploaded_seq = guard.0;
            }
        }
        tex.handle.as_ref().map(|h| h.id())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // The last handle (the reader thread holds the other `Arc` only
        // until it sees the stop): stop the reader, and stop ffmpeg now.
        if Arc::strong_count(&self.shared) <= 2 {
            self.shared.stop.store(true, Ordering::Release);
            drop(lock(&self.shared.child).take());
        }
    }
}

/// Run the loop's ffmpeg for the thread's lifetime: respawn on failure after
/// a cooldown; the child itself lives in `Shared`, so a stop kills it.
fn reader_loop(shared: &Shared, command: &dyn Fn() -> Command) {
    while !shared.stop.load(Ordering::Acquire) {
        let mut cmd = command();
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let Ok(mut owned) = dpl_proc::supervised::spawn("ffmpeg loop", &mut cmd) else {
            // No ffmpeg — sleep out the cooldown in small stoppable steps.
            cooldown(shared);
            continue;
        };
        let Some(mut out) = owned.take_stdout() else {
            cooldown(shared);
            continue;
        };
        *lock(&shared.child) = Some(owned);
        // A stop that came while ffmpeg was starting: it found no child.
        if shared.stop.load(Ordering::Acquire) {
            drop(lock(&shared.child).take());
            return;
        }
        let mut buf = vec![0u8; FRAME_BYTES];
        while out.read_exact(&mut buf).is_ok() {
            let seq = shared.seq.load(Ordering::Relaxed) + 1;
            {
                let mut slot = lock(&shared.frame);
                slot.0 = seq;
                // Reuse the allocation once it exists.
                if slot.1.len() == FRAME_BYTES {
                    slot.1.copy_from_slice(&buf);
                } else {
                    slot.1 = buf.clone();
                }
            }
            shared.seq.store(seq, Ordering::Release);
        }
        // The pipe closed: stopped (the child is already gone) or ffmpeg
        // failed. Either way, no ffmpeg outlives this pass.
        drop(lock(&shared.child).take());
        cooldown(shared);
    }
}

fn cooldown(shared: &Shared) {
    let until = Instant::now() + RETRY_COOLDOWN;
    while Instant::now() < until {
        if shared.stop.load(Ordering::Acquire) {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Cover-fit UVs: crop the texture (aspect `tex_a`) to fill a target of
/// aspect `rect_a` — the egui side of `object-fit: cover`.
pub fn cover_uv(tex_a: f32, rect_a: f32) -> egui::Rect {
    if !(tex_a.is_finite() && rect_a.is_finite()) || tex_a <= 0.0 || rect_a <= 0.0 {
        return egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    }
    if rect_a > tex_a {
        // Target is wider: full width, crop height.
        let keep = tex_a / rect_a;
        let m = (1.0 - keep) * 0.5;
        egui::Rect::from_min_max(egui::pos2(0.0, m), egui::pos2(1.0, 1.0 - m))
    } else {
        // Target is taller: full height, crop width.
        let keep = rect_a / tex_a;
        let m = (1.0 - keep) * 0.5;
        egui::Rect::from_min_max(egui::pos2(m, 0.0), egui::pos2(1.0 - m, 1.0))
    }
}

/// Paint `path`'s loop into `rect` — cover-fit (cropped to fill), or
/// `contain` (all of it, letterboxed, centred) — tinted by `tint` (an
/// entrance's fade). Returns where it landed, or `None` while no frame exists
/// yet (ffmpeg still starting, or absent) so the caller can paint the poster
/// instead. Players are cached in egui temp memory per path.
pub fn loop_backdrop(
    ui: &egui::Ui,
    rect: egui::Rect,
    path: &Path,
    contain: bool,
    tint: egui::Color32,
) -> Option<egui::Rect> {
    let id = egui::Id::unique(("dpl-video", path));
    let player = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Seen>(seen_id())
            .insert(id, Instant::now());
        d.get_temp_mut_or_insert_with(id, || Player::open(path.to_path_buf()))
            .clone()
    });
    watch_for_unpainted(ui.ctx());
    let painted = player.texture(ui.ctx()).map(|tex_id| {
        let aspect = DECODE_W as f32 / DECODE_H as f32;
        let (at, uv) = if contain {
            let scale = (rect.width() / aspect).min(rect.height());
            (
                egui::Rect::from_center_size(rect.center(), egui::vec2(aspect * scale, scale)),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            )
        } else {
            (rect, cover_uv(aspect, rect.aspect_ratio()))
        };
        ui.painter().image(tex_id, at, uv, tint);
        at
    });
    // A playing loop never rests; poll for the next frame at display pace.
    ui.ctx().request_repaint_after(Duration::from_millis(16));
    painted
}

/// When each cached loop was last painted, by its memory id.
type Seen = HashMap<egui::Id, Instant>;

fn seen_id() -> egui::Id {
    egui::Id::unique("dpl-video-seen")
}

/// Registers, once per context, the end-of-pass sweep that drops the loops
/// nothing painted lately.
fn watch_for_unpainted(ctx: &egui::Context) {
    let registered = egui::Id::unique("dpl-video-sweep");
    if ctx.data(|d| d.get_temp::<bool>(registered).unwrap_or(false)) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(registered, true));
    ctx.on_end_pass(
        "dpl-video-evict",
        Arc::new(|ui: &mut egui::Ui| evict_unpainted(ui.ctx(), Instant::now())),
    );
}

/// Drops every cached loop not painted within [`EVICT_AFTER`] of `now`. The
/// players are released on a worker, so the UI never waits on a stopping
/// ffmpeg. While any loop is cached, a repaint is asked for, so an idle
/// window still sweeps.
fn evict_unpainted(ctx: &egui::Context, now: Instant) {
    let (stale, still_cached) = ctx.data_mut(|d| {
        let seen = d.get_temp_mut_or_default::<Seen>(seen_id());
        let ids: Vec<egui::Id> = seen
            .iter()
            .filter(|(_, at)| now.saturating_duration_since(**at) > EVICT_AFTER)
            .map(|(id, _)| *id)
            .collect();
        for id in &ids {
            seen.remove(id);
        }
        let still_cached = !seen.is_empty();
        let players: Vec<Player> = ids
            .iter()
            .filter_map(|id| {
                let player = d.get_temp::<Player>(*id);
                d.remove::<Player>(*id);
                player
            })
            .collect();
        (players, still_cached)
    });
    if !stale.is_empty() {
        let _ = std::thread::Builder::new()
            .name("dpl-video-release".into())
            .spawn(move || drop(stale));
    }
    if still_cached {
        ctx.request_repaint_after(EVICT_AFTER);
    }
}

/// Resolve media through the library's single root owner, without parent
/// walking or an ambient CWD lookup. Missing files degrade to None.
pub fn locate_asset(rel: &str) -> Option<PathBuf> {
    dpl_roots::locate_asset(rel)
}

/// The location a linked file (`locations/<id>/…`) lives in, online or not
/// (ST5), for the offline note.
pub fn location_of(rel: &str) -> Option<dpl_roots::Location> {
    dpl_roots::location_of(rel)
}

/// A linked file's cached poster (ST5); it may not exist yet.
pub fn location_poster(rel: &str) -> Option<PathBuf> {
    dpl_roots::location_poster(rel)
}

/// The poster convention from the old repo: `x.mp4` → `x-poster.jpg`.
pub fn poster_of(video: &Path) -> PathBuf {
    let stem = video
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("poster");
    video.with_file_name(format!("{stem}-poster.jpg"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_uv_crops_height_for_wider_targets() {
        // 16:9 texture into a 32:9 target: full width, half the height kept.
        let uv = cover_uv(16.0 / 9.0, 32.0 / 9.0);
        assert_eq!((uv.min.x, uv.max.x), (0.0, 1.0));
        assert!((uv.min.y - 0.25).abs() < 1e-6 && (uv.max.y - 0.75).abs() < 1e-6);
    }

    #[test]
    fn cover_uv_crops_width_for_taller_targets() {
        let uv = cover_uv(16.0 / 9.0, 8.0 / 9.0);
        assert_eq!((uv.min.y, uv.max.y), (0.0, 1.0));
        assert!((uv.min.x - 0.25).abs() < 1e-6 && (uv.max.x - 0.75).abs() < 1e-6);
    }

    #[test]
    fn cover_uv_matching_aspect_is_the_full_texture() {
        let uv = cover_uv(16.0 / 9.0, 16.0 / 9.0);
        assert_eq!(
            uv,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
        );
        // Degenerate inputs degrade to full-texture, never NaN.
        let uv = cover_uv(0.0, 1.0);
        assert_eq!(uv.min, egui::pos2(0.0, 0.0));
    }

    #[test]
    fn pipe_args_loop_forever_at_native_rate_cover_cropped() {
        let args = pipe_args(Path::new("x.mp4"));
        let joined = args.join(" ");
        assert!(joined.contains("-re"), "realtime pacing: {joined}");
        assert!(joined.contains("-stream_loop -1"), "endless loop: {joined}");
        assert!(
            joined.contains("force_original_aspect_ratio=increase,crop=960:540"),
            "cover crop at decode: {joined}"
        );
        assert!(
            joined.ends_with("-pix_fmt rgba -"),
            "raw rgba to stdout: {joined}"
        );
    }

    #[test]
    fn poster_convention_matches_the_old_repo() {
        assert_eq!(
            poster_of(Path::new("assets/backdrops/dpl.mp4")),
            Path::new("assets/backdrops/dpl-poster.jpg")
        );
    }

    /// A fake ffmpeg: this test binary, as a fixture that never writes a
    /// frame, the stalled pipe that used to leave ffmpeg behind for good.
    fn stalled() -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", "tests::video_fixture", "--nocapture"])
            .env("DPL_VIDEO_FIXTURE", "stall");
        command
    }

    #[test]
    fn video_fixture() {
        if std::env::var("DPL_VIDEO_FIXTURE").as_deref() == Ok("stall") {
            std::thread::sleep(Duration::from_secs(30));
        }
    }

    fn loops_running() -> usize {
        dpl_proc::supervised::running()
            .iter()
            .filter(|running| running.name == "ffmpeg loop")
            .count()
    }

    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The two tests that start loops share the registry, so they run one
    /// at a time.
    static LOOPS: Mutex<()> = Mutex::new(());

    /// Known broken #19, the stalled half: dropping the last handle stops a
    /// loop whose ffmpeg never writes, at once.
    #[test]
    fn dropping_a_player_stops_its_stalled_ffmpeg() {
        let _one = lock(&LOOPS);
        let player = Player::reading(stalled);
        wait_until("the loop's ffmpeg starts", || loops_running() == 1);
        drop(player);
        wait_until("the loop's ffmpeg is stopped", || loops_running() == 0);
    }

    /// Known broken #19, the cache half: a loop nothing painted lately is
    /// evicted from egui's memory, and its ffmpeg stops with it.
    #[test]
    fn an_unpainted_loop_is_evicted_and_its_ffmpeg_stopped() {
        let _one = lock(&LOOPS);
        let ctx = egui::Context::default();
        let id = egui::Id::unique(("dpl-video", "fixture.mp4"));
        let shown = Instant::now();
        ctx.data_mut(|d| {
            d.insert_temp(id, Player::reading(stalled));
            d.get_temp_mut_or_default::<Seen>(seen_id())
                .insert(id, shown);
        });
        wait_until("the loop's ffmpeg starts", || loops_running() == 1);

        evict_unpainted(&ctx, shown + EVICT_AFTER / 2);
        assert!(
            ctx.data(|d| d.get_temp::<Player>(id).is_some()),
            "a loop painted just now stays"
        );
        evict_unpainted(&ctx, shown + EVICT_AFTER * 2);
        assert!(ctx.data(|d| d.get_temp::<Player>(id).is_none()));
        wait_until("the evicted loop's ffmpeg is stopped", || {
            loops_running() == 0
        });
    }
}
