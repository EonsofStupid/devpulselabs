//! The binary: boot eframe, register hubs (one line each — Law 4), wire the
//! fabric, and carry the self-verification harness.
//!
//! `devpulselabs --screenshot out.png` boots the real app, paints a few
//! frames, captures its own window to PNG, and exits — Law 2 (test the real
//! artifact) with no human in the loop.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_backfill;
mod backend;
mod chat;
#[cfg(feature = "eguipilotai-devtools")]
mod coach_fabric;
#[cfg(feature = "eguipilotai-devtools")]
mod coach_signals;
#[cfg(feature = "eguipilotai-devtools")]
mod drive;
mod storage_startup;
#[cfg(test)]
mod test_isolation;

use dpl_fabric::Fabric;
use dpl_hub::{Hub, Route};
use dpl_shell::Shell;

/// Recover AI cost from sessions already on disk (Phase 3 §3.2c).
///
/// Only providers DECLARING `history_backfill` are walked, so a live-only
/// transport is excluded structurally rather than by a special case. A
/// missing history root is not an error — the operator simply has not run
/// that provider here.
fn run_ai_backfill(fabric: &dpl_fabric::Fabric, analytics_root: &std::path::Path) {
    use dpl_chat_store::{HistoryLimits, JsonlHistorySource};

    // Windows names the profile folder USERPROFILE and leaves HOME unset on a
    // normal launch, as `local_chat_history_catalog` reads it.
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    let Some(home) = home.map(std::path::PathBuf::from) else {
        tracing::warn!("AI backfill: no profile folder — cannot locate provider sessions");
        return;
    };
    // Each provider stores its sessions in its own well-known place.
    let codex_root = home.join(".codex/sessions");
    let claude_root = home.join(".claude/projects");

    let mut sources = Vec::new();
    let codex = codex_root.exists().then(|| {
        JsonlHistorySource::open(
            &codex_root,
            dpl_ai_codex::CodexHistoryDecoder,
            HistoryLimits::default(),
        )
    });
    let claude = claude_root.exists().then(|| {
        JsonlHistorySource::open(
            &claude_root,
            dpl_ai_claude::ClaudeHistoryDecoder,
            HistoryLimits::default(),
        )
    });
    if let Some(Ok(source)) = codex.as_ref() {
        if let Some(usage) = dpl_ai_host::usage::usage_for(dpl_ai_codex::PROVIDER) {
            sources.push((source, usage));
        }
    }
    if let Some(Ok(source)) = claude.as_ref() {
        if let Some(usage) = dpl_ai_host::usage::usage_for(dpl_ai_claude::PROVIDER) {
            sources.push((source, usage));
        }
    }
    if sources.is_empty() {
        tracing::info!("AI backfill: no provider sessions found on this machine");
        return;
    }
    match ai_backfill::run(fabric, analytics_root, &sources) {
        Ok(report) => tracing::info!(?report, "AI backfill complete"),
        Err(error) => tracing::warn!(%error, "AI backfill did not complete"),
    }
}

fn main() -> eframe::Result {
    // Structured logs: `RUST_LOG=debug devpulselabs` — info by default.
    tracing_subscriber::fmt()
        // Stdout is reserved for EguiPilotAI's private framed transport in a
        // devtools launch. Keeping diagnostics on stderr also makes run
        // bundles complete without corrupting protocol bytes.
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    // Select and validate storage before any stores, upgrades or drills run.
    // A missing drive must never become an empty library somewhere else:
    // without its library, the window opens on the library pages (ST2a). A
    // computer with no library at all opens one with the program, bringing
    // in old folders beside it first (`open-and-browse`, #386).
    // ST2b: every document write asks the library first, so nothing is
    // written while it is unplugged or onto a drive that took its letter.
    dpl_doc::set_write_guard(dpl_roots::writable);
    dpl_comp::set_write_guard(dpl_roots::writable);
    dpl_ledger::set_write_guard(dpl_roots::writable);
    let library = storage_startup::ready();
    // ST3 (ruled 2026-10-31, "Restart, copy, then open"): a move asked for
    // last session runs now, before anything opens the library. A library
    // that isn't here can't move, so its move is forgotten, said plainly.
    let mut move_cancelled = None;
    let moving = match (&library, dpl_roots::pending_move()) {
        (Ok(()), Ok(Some(to))) => Some(to),
        (_, Ok(None)) => None,
        (Err(_), Ok(Some(to))) => {
            tracing::warn!(to = %to.display(), "your library isn't connected, so the move you asked for was cancelled");
            let _ = dpl_roots::cancel_move();
            move_cancelled = Some(format!(
                "Your library wasn't moved to {}: it wasn't connected when DevPULSE opened. Nothing was changed.",
                to.display()
            ));
            None
        }
        (_, Err(error)) => {
            tracing::warn!(%error, "the move you asked for couldn't be read, so it was cancelled");
            let _ = dpl_roots::cancel_move();
            None
        }
    };
    match (&library, &moving) {
        (Ok(()), None) => open_library(),
        (Ok(()), Some(to)) => {
            tracing::info!(to = %to.display(), "moving the library before it opens");
        }
        (Err(_), _) if dpl_roots::needs_setup() && dpl_roots::legacy_source().is_some() => {
            tracing::info!("first start: the old folders beside the program come into its library");
        }
        (Err(error), _) => tracing::warn!(%error, "library startup needs attention"),
    }
    // Same honesty law, applied to AI accounting: name which providers
    // report usage and which do not, so an empty cost column is explained
    // rather than mysterious.
    dpl_ai_host::usage::log_census();
    // Managed ffmpeg (the original's tools.rs law, ported): resolve ONE
    // absolute binary at boot and inject it into every engine seam, so a
    // double-clicked exe with a stale Explorer PATH still previews,
    // probes, and renders. W6.
    init_ffmpeg();
    // Managed pdftoppm (same law): the staged poppler tree feeds PDF →
    // page-slide rasterization without touching PATH.
    init_pdftoppm();
    let args: Vec<String> = std::env::args().collect();
    let shot: Option<std::path::PathBuf> = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from);
    let production_bible = args
        .iter()
        .position(|a| a == "--open-production-bible")
        .and_then(|i| args.get(i + 1))
        .map(|path| std::path::absolute(path).unwrap_or_else(|_| path.into()));
    // `--route hub/sub` — boot anywhere, so every surface can prove itself.
    let boot_route: Option<(String, String)> = args
        .iter()
        .position(|a| a == "--route")
        .and_then(|i| args.get(i + 1))
        .and_then(|r| {
            r.split_once('/')
                .map(|(h, s)| (h.to_string(), s.to_string()))
        })
        .or_else(|| {
            production_bible.as_ref().map(|_| {
                (
                    dpl_hub_wiredfront::HUB.0.to_owned(),
                    dpl_hub_wiredfront::EDITOR.0.to_owned(),
                )
            })
        });
    // `--preset <id>` — dress the ROUTED surface in an authored preset before
    // the first frame, so the picker's effect is provable headlessly. It goes
    // through the same `set_chrome_preset` the picker calls, and is therefore
    // persisted the same way — which is the point of the drill.
    if let Some(id) = args
        .iter()
        .position(|a| a == "--preset")
        .and_then(|i| args.get(i + 1))
    {
        let surface = boot_route
            .as_ref()
            .map(|(hub, _)| hub.as_str())
            .unwrap_or("wiredfront");
        if dpl_coldlight::set_chrome_preset(surface, id) {
            eprintln!("preset: {surface} now wears {id}");
        } else {
            eprintln!("preset: {id:?} is not authored — keeping the current look");
            std::process::exit(2);
        }
    }

    // `--focus <template-id>` — boot the Workbench Library's TEMPLATES
    // section solo'd on one template, for per-template proof shots.
    let focus: Option<String> = args
        .iter()
        .position(|a| a == "--focus")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--lib-section <slug>` — boot the Workbench Library on ONE section by
    // its chip slug (seeds/templates/blocks/elements/themes/colors/presets/
    // fonts/moods), so every wall is provable on the real exe, not just
    // templates.
    let lib_section: Option<String> = args
        .iter()
        .position(|a| a == "--lib-section")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--author-editor` — mint a card on the Author surface and open its
    // overlay editor at boot. The overlay opens only on a tap, so this is how
    // it gets photographed; pair it with `--content-root` to write to scratch.
    let author_editor = args.iter().any(|a| a == "--author-editor");
    // `--author-layout <id>` — start a card from one layout (a component id)
    // and open its editor, the same path a tapped Layouts card takes, so any
    // component can be photographed as a real slide.
    let author_layout: Option<String> = args
        .iter()
        .position(|a| a == "--author-layout")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--author-interaction <id>` — start a card from one interaction (an
    // action id: open, show, pulse…) and open its On tap tab, the same path
    // a tapped Interactions card takes (R323 part 5).
    let author_interaction: Option<String> = args
        .iter()
        .position(|a| a == "--author-interaction")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--author-shelf <slug>` — show the Author surface on one shelf
    // (seeds/templates/blocks/elements/traits/interactions).
    let author_shelf: Option<String> = args
        .iter()
        .position(|a| a == "--author-shelf")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--card-tab <slug>` — open the card editor on one tab (words/background/
    // movement/quote/picture/on-tap/help). Words is the default, so this is
    // how any other tab gets photographed.
    let card_tab: Option<String> = args
        .iter()
        .position(|a| a == "--card-tab")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--author-container <kind>` — point the Author surface at one container
    // kind (lesson/guide/episode/deck), so a kind with nowhere to live yet can
    // be photographed saying so beside one that is real.
    let author_container: Option<String> = args
        .iter()
        .position(|a| a == "--author-container")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--author-draft <n>` — start n cards WITHOUT opening the editor, so the
    // filmstrip can be photographed with something in it rather than under an
    // overlay that covers it.
    let author_draft: usize = args
        .iter()
        .position(|a| a == "--author-draft")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    // `--shot-frame <n>` — capture later than the default frame 6, so sweep
    // animations can reach their rest state before the proof is taken.
    let shot_frame: u32 = args
        .iter()
        .position(|a| a == "--shot-frame")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok())
        .unwrap_or(6);
    // `--viziwiz` opens the overlay at boot; `--viziwiz-snap` fires a real
    // Img/Full snip through the palette's own handler and exits.
    let viziwiz_open = args.iter().any(|a| a == "--viziwiz");
    // `--mood <n>` pins the boot mood so backdrop proof shots reproduce.
    let mood: Option<usize> = args
        .iter()
        .position(|a| a == "--mood")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok());
    let viziwiz_snap = args.iter().any(|a| a == "--viziwiz-snap");
    // `--chat-open` opens the independent primary Chat peer at boot. The
    // named EguiPilotAI fixture uses this path; ordinary launches stay quiet.
    let chat_open = args.iter().any(|a| a == "--chat-open");
    // Authored Chat content is compile-time devtools-only. Production builds
    // cannot register fixture providers, people, messages, or interactions.
    #[cfg(feature = "eguipilotai-devtools")]
    let chat_authored = args.iter().any(|a| a == "--chat-authored");
    // Native proof presets are devtools-only and arrange the deterministic
    // authored fixture. They cannot activate a provider or Social transport.
    #[cfg(feature = "eguipilotai-devtools")]
    let chat_proof = args
        .iter()
        .position(|a| a == "--chat-proof")
        .and_then(|i| args.get(i + 1))
        .and_then(|value| chat::ChatProofMode::parse(value))
        .filter(|_| chat_authored);
    // `--steps-hotkey-drill` — send a REAL Ctrl+Shift+9 through the OS
    // (rdev::simulate) and verify the global hook starts, then stops, the
    // Steps recorder (C2). Real input end-to-end; the pilot never fakes
    // OS hooks.
    let steps_hotkey_drill = args.iter().any(|a| a == "--steps-hotkey-drill");
    // `--video-drill <secs>` — record the screen for real through the
    // palette's own handler, stop, and exit on the reported status (C3).
    // `--video-format <f>` pins the format so the matrix is drillable.
    let video_drill: Option<u32> = args
        .iter()
        .position(|a| a == "--video-drill")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok());
    let video_format: Option<String> = args
        .iter()
        .position(|a| a == "--video-format")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--video-audio <none|system|mic>` (D0.1a) pins the audio mode so the
    // drill proves the microphone really lands in the file, in sync.
    let video_audio: Option<String> = args
        .iter()
        .position(|a| a == "--video-audio")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--steps-drill <n>` (W5.3) — the AI-driven Steps proof: start the
    // recorder through the REAL handler (self-capture allowed), mark n
    // real moments (each a real focused-window capture), stop, and SAVE
    // through the real Save-card path. Exit by the recorder's verdict.
    let steps_drill: Option<u32> = args
        .iter()
        .position(|a| a == "--steps-drill")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok());
    // `--session-drill <secs>` — start a REAL session through the
    // palette's own handler, hop routes (observed fabric traffic), stop
    // after the window, exit on the recorder's own verdict (S1).
    let session_drill: Option<u32> = args
        .iter()
        .position(|a| a == "--session-drill")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok());
    // `--present <episode-id>` boots straight into the show, full-bleed —
    // the deck surface proves itself on the real exe.
    let present: Option<String> = args
        .iter()
        .position(|a| a == "--present")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--run-lesson <id>` runs one lesson from the library in Run mode (RL)
    // — the same path the Lessons page's Run takes, minus the full screen.
    let run_lesson: Option<String> = args
        .iter()
        .position(|a| a == "--run-lesson")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--displays "<Name:WxH@X,Y[*];...>"` — harness only (R314): a display
    // list that stands in for the system's, so scenarios prove one, two and
    // three displays on any machine; the show then opens as an ordinary
    // window, never the machine's whole screen.
    let displays: Option<String> = args
        .iter()
        .position(|a| a == "--displays")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--tap <block-id>` — with `--present`, tap one block of the first
    // card through the show's real dispatch, so what its chain does (a
    // pop-up, a video playing) can be photographed (R323 part 5). Repeat it
    // to tap again, in order: a block with no chain gives the tap to the
    // component's own machine (M5a: `--tap items --tap items` ticks two).
    let tap: Vec<String> = args
        .iter()
        .enumerate()
        .filter(|(_, a)| *a == "--tap")
        .filter_map(|(i, _)| args.get(i + 1).cloned())
        .collect();
    // `--presenter-drill <n>` — with `--present`, open the teleprompter
    // in PANEL mode (main-viewport screenshots) after walking the deck
    // n beats through its real key path (D4 proofs).
    let presenter_drill: Option<usize> = args
        .iter()
        .position(|a| a == "--presenter-drill")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok());
    // `--open-session <rel>` boots the SESSIONS player on one session
    // (S2) — the same code path a card tap takes.
    let open_session: Option<String> = args
        .iter()
        .position(|a| a == "--open-session")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--open-episode <id>` boots the Workbench episode wall on one
    // episode (D5 proofs) — the same code path a picker tap takes.
    let open_episode: Option<String> = args
        .iter()
        .position(|a| a == "--open-episode")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--open-replay <rel>` boots the GALLERY's in-place session player
    // (L1e) — the same code path a session-thumb tap takes.
    let open_replay: Option<String> = args
        .iter()
        .position(|a| a == "--open-replay")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--import-drill <dir>` (W2) imports every media file in the staged
    // folder at boot through the SAME seam an Explorer drop takes —
    // copy to the content tree, poster, index write-through, videos onto
    // the timeline. The real-exe proof of the import path.
    let import_drill: Option<String> = args
        .iter()
        .position(|a| a == "--import-drill")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--save-comp <name>` (R1z) saves the booted comp under `name`
    // through the Save chip's exact path — paired with `--import-drill`,
    // the reopen-last drill's first half.
    let save_comp: Option<String> = args
        .iter()
        .position(|a| a == "--save-comp")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--lottie-import <file>` (L2) imports a native Lottie and adds it to
    // the timeline — the native-Lottie drill.
    let lottie_import: Option<String> = args
        .iter()
        .position(|a| a == "--lottie-import")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--fx-drill <clip-rel> <fx-rel>` (L3): base cut + transformed/tinted
    // FX overlay, rendered synchronously — the alpha-overlay proof.
    let fx_drill: Option<(String, String)> = args
        .iter()
        .position(|a| a == "--fx-drill")
        .and_then(|i| Some((args.get(i + 1)?.clone(), args.get(i + 2)?.clone())));
    // `--preview-drill <rel>`: open the PREVIEW modal on a content-relative
    // artifact — the player proof (docs/plans/wiredfront-library-and-player.md).
    let preview_drill: Option<String> = args
        .iter()
        .position(|a| a == "--preview-drill")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--l4-drill` (L4): graded base + screen leak + matted overlay from
    // conventional scratch-root files — the blend/matte/LUT proof.
    let l4_drill = args.iter().any(|a| a == "--l4-drill");
    // `--mblur-drill`: a fast Lottie with both blur switches on, so a
    // screenshot of the VIEWER is the proof — not a CLI render.
    let mblur_drill = args.iter().any(|a| a == "--mblur-drill");
    // `--make-slide <asset-rel>` (W11) mints a media slide from a
    // content-relative artifact through the shelf's "Make slide" path —
    // image/video → one slide, `.pdf` → page slides.
    let make_slide: Option<String> = args
        .iter()
        .position(|a| a == "--make-slide")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--run-workflow <id>` (WF1) runs a registered workflow through the
    // Workflows tab's exact Run path — verdict on stdout; pair with
    // `--screenshot` to terminate.
    let run_workflow: Option<String> = args
        .iter()
        .position(|a| a == "--run-workflow")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--dry-run-workflow <id>` previews a workflow through the Dry-run
    // chip's exact path — would-do verdict on stdout; nothing touches disk,
    // generation never spends. Pair with `--screenshot` to terminate.
    let dry_run_workflow: Option<String> = args
        .iter()
        .position(|a| a == "--dry-run-workflow")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--open-rail <hub>` pins the accordion open on one house (L1a) —
    // proof shots of the unfolded rail reproduce. Unknown hub degrades to
    // a folded rail, never a panic.
    let open_rail: Option<String> = args
        .iter()
        .position(|a| a == "--open-rail")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // `--inspector` pins the inspector OVERLAY open — proof shots of the
    // floating panel reproduce (it is closed by default; content owns the
    // full width).
    let inspector = args.iter().any(|a| a == "--inspector");
    // The AGENT SEAM (R1v): localhost HTTP over the fabric so chat can
    // observe and drive the app. `--seam-port <n>` moves it; `--no-seam`
    // turns it off. A busy port logs and degrades — never a boot failure.
    let seam_port: Option<u16> = if args.iter().any(|a| a == "--no-seam") {
        None
    } else {
        Some(
            args.iter()
                .position(|a| a == "--seam-port")
                .and_then(|i| args.get(i + 1))
                .and_then(|n| n.parse().ok())
                .unwrap_or(7341),
        )
    };
    // Signal ledger (Phase 2): off by default. `--ledger` or `DPL_LEDGER=1`
    // starts the Parquet writer under `.userdata/analytics/`.
    let ledger = args.iter().any(|a| a == "--ledger")
        || std::env::var_os("DPL_LEDGER").is_some_and(|v| v != "0" && v != "false");
    // `--ai-backfill` — the PIGGYBACK pass: walk provider sessions already
    // on disk and recover the cost they already record. Off by default,
    // idempotent, and it only runs when the ledger is on — there is no
    // point recovering facts with nowhere to write them.
    let ai_backfill_on = args.iter().any(|a| a == "--ai-backfill");
    // (BS1 drill body — pre-window, exits by verdict; lives up here so
    // the flag block below stays a thin dispatcher like its siblings.)
    fn run_brainstorm_drill(
        scaffold: &dpl_workflows::BrainstormScaffold,
    ) -> Result<String, String> {
        use dpl_workflows::{BrainstormOp, BrainstormOrigin};
        let inbox = dpl_roots::content_root().join("inbox");
        let dir = dpl_workflows::fresh_dir(&inbox, "brainstorm");
        let stem = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "brainstorm".to_owned());
        let mut doc = dpl_workflows::mint_brainstorm(scaffold, &stem);
        let ops = [
            BrainstormOp::Seed {
                seed: "Drill: one video that explains the product".into(),
            },
            BrainstormOp::AddItem {
                id: "pain".into(),
                text: "Name the pain".into(),
                parent: None,
                origin: BrainstormOrigin::Operator,
                proposer: None,
            },
            BrainstormOp::AddItem {
                id: "demo".into(),
                text: "Show it working".into(),
                parent: None,
                origin: BrainstormOrigin::Assist,
                proposer: Some("codex".into()),
            },
            BrainstormOp::AddItem {
                id: "demo-fail".into(),
                text: "Show the old way failing first".into(),
                parent: Some("demo".into()),
                origin: BrainstormOrigin::Assist,
                proposer: Some("imagine".into()),
            },
            BrainstormOp::AdvancePhase,
            BrainstormOp::AddCluster {
                id: "open".into(),
                label: "The opening".into(),
            },
            BrainstormOp::AddCluster {
                id: "proof".into(),
                label: "The proof".into(),
            },
            BrainstormOp::AssignCluster {
                id: "pain".into(),
                cluster: Some("open".into()),
            },
            BrainstormOp::AssignCluster {
                id: "demo".into(),
                cluster: Some("proof".into()),
            },
            BrainstormOp::AdvancePhase,
        ];
        for op in &ops {
            dpl_workflows::apply(&mut doc, op)
                .map_err(|issues| format!("drill op refused: {issues:?}"))?;
        }
        dpl_workflows::save_brainstorm(&dir, &doc).map_err(|e| format!("save failed: {e}"))?;
        let reloaded =
            dpl_workflows::load_brainstorm(&dir).map_err(|e| format!("reload failed: {e}"))?;
        if reloaded != doc {
            return Err("round-trip drift: the reloaded board differs".into());
        }
        let faults = dpl_workflows::validate_brainstorm(&reloaded);
        if !faults.is_empty() {
            return Err(format!("worked board is invalid: {faults:?}"));
        }
        let prefill = dpl_workflows::distill(&reloaded)
            .map_err(|issues| format!("distill refused: {issues:?}"))?;
        dpl_workflows::save_intake_prefill(&dir, &prefill)
            .map_err(|e| format!("prefill save failed: {e}"))?;
        Ok(format!(
            "brainstormed {} → {} ({} ideas, {} groups, {} prefills)",
            scaffold.id,
            dir.display(),
            reloaded.items.len(),
            reloaded.clusters.len(),
            prefill.len()
        ))
    }

    // The headless drills write into the library and open no window, so
    // without a library they say why and stop.
    if let Err(error) = &library {
        let headless = [
            "--clone-seed",
            "--export-guide",
            "--brainstorm-drill",
            "--add-location",
        ];
        if args.iter().any(|arg| headless.contains(&arg.as_str())) {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }

    // `--add-location <dir>` — the headless ST5 drill: link a folder in
    // place as a location (record, index, cached posters), print its id,
    // exit by verdict; no window boots.
    if let Some(i) = args.iter().position(|a| a == "--add-location") {
        let Some(dir) = args.get(i + 1).filter(|a| !a.starts_with("--")) else {
            eprintln!("usage: --add-location <dir>");
            std::process::exit(2);
        };
        std::process::exit(
            match dpl_composer::link_location(std::path::Path::new(dir)) {
                Ok((location, line)) => {
                    println!("{} {line}", location.id);
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            },
        );
    }

    // `--clone-seed <seed-id> <show> <episode>` — the headless clone
    // drill (X3): copy a seed into the real content tree through the
    // engine (`dpl_doc::clone_episode`) and exit; no window boots.
    if let Some(i) = args.iter().position(|a| a == "--clone-seed") {
        let (Some(seed), Some(show), Some(ep)) =
            (args.get(i + 1), args.get(i + 2), args.get(i + 3))
        else {
            eprintln!("usage: --clone-seed <seed-id> <show> <episode>");
            std::process::exit(2);
        };
        let Some((_, dir)) = dpl_doc::list_episodes()
            .into_iter()
            .find(|(e, _)| e == seed)
        else {
            eprintln!("unknown seed episode {seed:?}");
            std::process::exit(2);
        };
        match dpl_doc::clone_episode(&dir, &dpl_roots::content_root(), show, ep) {
            Ok(dest) => {
                println!("cloned {seed} → {}", dest.display());
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }

    // `--export-guide <guide-rel> [<session-rel>]` — the headless W5
    // drill: run the EXACT Guide-tab export path (dpl_composer::run_export
    // — jail, mint, dpl-guide, index write-through), print the html path,
    // exit by verdict; no window boots.
    if let Some(i) = args.iter().position(|a| a == "--export-guide") {
        let Some(guide) = args.get(i + 1).filter(|a| !a.starts_with("--")) else {
            eprintln!("usage: --export-guide <guide-rel> [<session-rel>]");
            std::process::exit(2);
        };
        let session = args.get(i + 2).filter(|a| !a.starts_with("--")).cloned();
        match dpl_composer::run_export(
            &dpl_roots::content_root(),
            guide,
            session.as_deref(),
            None,
            dpl_guide::ExportOpts::default(),
            None,
        ) {
            Ok(export) => {
                println!("exported {}", export.html.display());
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }

    // `--brainstorm-drill <scaffold>` — the headless BS1 drill: mint a
    // board in the content inbox, work it through every phase with the
    // ONE op path, prove round-trip + no-clobber + distill, exit by
    // verdict; no window boots.
    if let Some(i) = args.iter().position(|a| a == "--brainstorm-drill") {
        let Some(scaffold_id) = args.get(i + 1).filter(|a| !a.starts_with("--")) else {
            eprintln!("usage: --brainstorm-drill <scaffold-id>");
            std::process::exit(2);
        };
        let Some(scaffold) = dpl_workflows::brainstorm_scaffold(scaffold_id) else {
            let all = dpl_workflows::brainstorm_scaffolds()
                .iter()
                .map(|s| s.id)
                .collect::<Vec<_>>()
                .join(", ");
            eprintln!("unknown scaffold {scaffold_id:?} — registered: {all}");
            std::process::exit(2);
        };
        std::process::exit(match run_brainstorm_drill(&scaffold) {
            Ok(line) => {
                println!("{line}");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        });
    }

    let mut options = native_options();
    if library.is_err() {
        options.viewport = options.viewport.with_title("DevPULSE Labs — your library");
    }

    let ran = eframe::run_native(
        "DevPULSE Labs",
        options,
        Box::new(move |cc| {
            dpl_coldlight::apply_theme(&cc.egui_ctx);
            // Semantic instrumentation is inert unless a test/devtools runtime
            // is explicitly compiled and privately launched.
            egui_pilot_ai::install(&cc.egui_ctx);
            // Media blocks: file:// images resolve through these loaders.
            egui_extras::install_image_loaders(&cc.egui_ctx);
            let boot = Boot {
                shot,
                boot_route,
                production_bible,
                focus,
                lib_section,
                author_editor,
                author_layout,
                author_interaction,
                author_shelf,
                author_container,
                author_draft,
                card_tab,
                shot_frame,
                viziwiz_open,
                viziwiz_snap,
                chat_open,
                #[cfg(feature = "eguipilotai-devtools")]
                chat_authored,
                #[cfg(feature = "eguipilotai-devtools")]
                chat_proof,
                steps_hotkey_drill,
                steps_drill,
                video_drill,
                video_format,
                video_audio,
                mood,
                present,
                run_lesson,
                presenter_drill,
                tap,
                displays,
                session_drill,
                open_session,
                open_replay,
                open_rail,
                inspector,
                open_episode,
                import_drill,
                save_comp,
                lottie_import,
                fx_drill,
                preview_drill,
                l4_drill,
                mblur_drill,
                make_slide,
                run_workflow,
                dry_run_workflow,
                seam_port,
                ledger,
                ai_backfill: ai_backfill_on,
                #[cfg(feature = "eguipilotai-devtools")]
                drive_calls: None,
            };
            #[cfg(feature = "eguipilotai-devtools")]
            let (pilot, drive) = pilot_runtime(cc);
            let mut root = Root {
                stage: match (library, moving) {
                    (Ok(()), Some(to)) => {
                        Stage::Library(Box::new(storage_startup::Startup::moving(to, &cc.egui_ctx)))
                    }
                    (Ok(()), None) => Stage::Opening,
                    (Err(error), _) => Stage::Library(Box::new(
                        storage_startup::Startup::new(error, &cc.egui_ctx).say(move_cancelled),
                    )),
                },
                boot: Some(boot),
                #[cfg(feature = "eguipilotai-devtools")]
                pilot,
                #[cfg(feature = "eguipilotai-devtools")]
                drive,
            };
            if matches!(root.stage, Stage::Opening) {
                root.open(&cc.egui_ctx);
            }
            Ok(Box::new(root))
        }),
    );
    if RESTART.load(std::sync::atomic::Ordering::Acquire) {
        // The same program and arguments, started as this one ends.
        let restarted = std::env::current_exe().and_then(|exe| {
            let mut command = std::process::Command::new(exe);
            command.args(std::env::args_os().skip(1));
            dpl_proc::quiet(&mut command).spawn()
        });
        if let Err(error) = restarted {
            tracing::error!(%error, "DevPULSE could not restart; open it again");
        }
    }
    ran
}

/// LS2 (ruled 2026-10-21, "upgrade once, keep backups"): every old slide
/// upgrades to dpl.slide/3 ONCE, its original kept beside it; inbox drafts
/// move into the library. A slide that cannot upgrade is left exactly as it
/// was, and named. Runs once a library is open, before the app starts.
fn open_library() {
    // ST5b: the pinned packs and Browse's libraries join Locations, once.
    match dpl_roots::adopt_old_lists() {
        Ok((0, _)) => {}
        Ok((joined, notes)) => {
            tracing::info!(
                joined,
                "pinned packs and Browse libraries moved into Locations"
            );
            for note in notes {
                tracing::warn!(%note, "a folder couldn't become a location");
            }
        }
        Err(error) => tracing::warn!(%error, "the old pack and library lists couldn't move in"),
    }
    // ST5, ST5c: a location whose drive came back on another letter, or
    // whose folder moved on its drive, is found before anything paints it.
    match dpl_roots::refresh_locations() {
        Ok(0) => {}
        Ok(back) => tracing::info!(back, "locations found where their folders are now"),
        Err(error) => tracing::warn!(%error, "locations could not be looked for"),
    }
    let (upgraded, failed) = dpl_doc::legacy::upgrade_content(&dpl_roots::content_root());
    for slide in &upgraded {
        tracing::info!(
            from = %slide.from.display(),
            to = %slide.to.display(),
            id = %slide.id,
            "slide upgraded to dpl.slide/3 (the original is kept beside it)"
        );
    }
    for (dir, error) in &failed {
        tracing::warn!(dir = %dir.display(), %error, "slide NOT upgraded — left as it was");
    }
}

/// Restart now was tapped (ST2b): once the window has closed and every store
/// flushed, `main` opens the app again on the library's new place.
static RESTART: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The one window (ST2a): the library pages until a library opens, then the
/// app in the same window. EguiPilotAI attaches once, at creation, so it
/// reaches both.
struct Root {
    stage: Stage,
    boot: Option<Boot>,
    #[cfg(feature = "eguipilotai-devtools")]
    pilot: Option<PilotRuntime>,
    /// The app's driver: AIs act through the seam, each action approved.
    #[cfg(feature = "eguipilotai-devtools")]
    drive: Option<drive::Drive>,
}

/// What a folder chosen from the Library card is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LibraryPick {
    Move,
    Open,
    Add,
}

/// How a Library card request ended.
enum LibraryDone {
    /// A move worked out, for the card to show.
    Plan(dpl_roots::SwitchPlan),
    /// A move recorded: DevPULSE restarts to run it.
    Moving(dpl_roots::SwitchPlan),
    /// Another library chosen: DevPULSE restarts on it.
    Opening(String),
    /// Something to say on the card.
    Said(String),
}

/// Point this program at the library in `folder`, so it opens there after
/// the restart. The library open now is left as it is.
fn point_at_library(folder: &std::path::Path) -> Result<LibraryDone, String> {
    let program = dpl_roots::program_folder()?;
    match dpl_roots::locate(&program, folder)? {
        dpl_roots::Located::Same(_) => Ok(LibraryDone::Said(
            "That's the library you have open.".into(),
        )),
        dpl_roots::Located::Other { library, label } => {
            dpl_roots::link_to(&program, &library)?;
            Ok(LibraryDone::Opening(label))
        }
    }
}

enum Stage {
    Library(Box<storage_startup::Startup>),
    /// The library is open; the app starts this frame.
    Opening,
    App(Box<App>),
}

impl Root {
    /// Start the app on the open library, in this same window.
    fn open(&mut self, ctx: &egui::Context) {
        let Some(boot) = self.boot.take() else {
            return;
        };
        #[cfg(feature = "eguipilotai-devtools")]
        let boot = Boot {
            drive_calls: self.drive.as_ref().map(drive::Drive::calls),
            ..boot
        };
        let mut app = App::new(boot);
        let repaint = ctx.clone();
        app.location_watch = dpl_roots::watch_locations(move || repaint.request_repaint())
            .map_err(|error| tracing::warn!(%error, "locations won't be watched"))
            .ok();
        app.backend = backend::BackendCell::start(ctx);
        if let Some(cell) = &app.backend {
            app.chat.attach_backend(cell.worker());
        }
        #[cfg(feature = "eguipilotai-devtools")]
        let app = {
            let mut app = app;
            if let Some(runtime) = &self.pilot {
                app.adopt_pilot(std::sync::Arc::clone(runtime));
            }
            app
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title("DevPULSE Labs".into()));
        self.stage = Stage::App(Box::new(app));
    }
}

impl eframe::App for Root {
    fn on_exit(&mut self) {
        if let Stage::App(app) = &mut self.stage {
            eframe::App::on_exit(app.as_mut());
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // The driver's approval card sits above whichever stage is showing.
        #[cfg(feature = "eguipilotai-devtools")]
        if let Some(drive) = &mut self.drive {
            drive.frame(ui.ctx());
        }
        let opened = match &mut self.stage {
            Stage::App(app) => {
                eframe::App::ui(app.as_mut(), ui, frame);
                return;
            }
            Stage::Library(startup) => {
                eframe::App::ui(startup.as_mut(), ui, frame);
                startup.opened()
            }
            Stage::Opening => true,
        };
        if opened {
            open_library();
            self.open(ui.ctx());
            ui.ctx().request_repaint();
        }
        // The app pumps the pilot itself; the library pages need it here.
        #[cfg(feature = "eguipilotai-devtools")]
        if let Some(runtime) = &self.pilot {
            let mut runtime = runtime
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            runtime.pump();
            if !runtime.is_stopped() {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(1));
            }
        }
    }
}

#[cfg(feature = "eguipilotai-devtools")]
type PilotRuntime = std::sync::Arc<
    std::sync::Mutex<egui_pilot_ai_runtime::RuntimeGuard<egui_pilot_ai_transport::HostTransport>>,
>;

/// The private devtools runtime, attached to the one window at creation.
/// `App::adopt_pilot` wires the app's half once a library is open.
///
/// A runner's private launch speaks stdio. Otherwise the runtime takes its
/// commands from the app's own driver, which the agent seam feeds (plan
/// `ai-drives-the-app` D1), each action approved before it runs.
#[cfg(feature = "eguipilotai-devtools")]
fn pilot_runtime(cc: &eframe::CreationContext<'_>) -> (Option<PilotRuntime>, Option<drive::Drive>) {
    if std::env::var_os("EGUIPILOTAI_STDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        let config = egui_pilot_ai_runtime::RuntimeConfig::new(
            env!("DPL_BUILD"),
            std::env::temp_dir().join("devpulse-drive"),
        );
        let (client, transport) = egui_pilot_ai_transport::channel_pair(64);
        let drive = drive::Drive::new(
            &cc.egui_ctx,
            client,
            config.session.clone(),
            config.session_nonce.clone(),
            env!("DPL_BUILD"),
        );
        let guard = egui_pilot_ai_runtime::RuntimeGuard::attach(
            &cc.egui_ctx,
            egui_pilot_ai_transport::HostTransport::Channel(transport),
            config,
        );
        guard.pilot().set_coach_palette(App::coach_palette());
        tracing::info!(
            "the app's driver is attached: AIs act through the seam, each action approved"
        );
        return (
            Some(std::sync::Arc::new(std::sync::Mutex::new(guard))),
            Some(drive),
        );
    }
    let Some(session) = std::env::var("EGUIPILOTAI_SESSION").ok() else {
        tracing::error!("EGUIPILOTAI_SESSION is required for private test launch");
        return (None, None);
    };
    let Some(session_nonce) = std::env::var("EGUIPILOTAI_NONCE").ok() else {
        tracing::error!("EGUIPILOTAI_NONCE is required for private test launch");
        return (None, None);
    };
    let Some(artifact_root) = std::env::var_os("EGUIPILOTAI_ARTIFACT_ROOT") else {
        tracing::error!("EGUIPILOTAI_ARTIFACT_ROOT is required for private test launch");
        return (None, None);
    };
    let mut config = egui_pilot_ai_runtime::RuntimeConfig::new(
        env!("DPL_BUILD"),
        std::path::PathBuf::from(artifact_root),
    );
    config.session.0 = session;
    config.session_nonce = session_nonce;
    config.max_commands_per_frame = 32;
    config.renderer_identity = cc.wgpu_render_state.as_ref().map(|state| {
        let info = state.adapter.get_info();
        egui_pilot_ai_runtime::protocol::RendererIdentity {
            os: std::env::consts::OS.into(),
            backend: format!("{:?}", info.backend),
            adapter: info.name,
            device_type: format!("{:?}", info.device_type),
            driver: format!("{} {}", info.driver, info.driver_info),
            renderer_version: "egui-wgpu-0.35".into(),
            surface_format: format!("{:?}", state.target_format),
            pixels_per_point: cc.egui_ctx.pixels_per_point(),
            font_bundle: "devpulse-coldlight-v1".into(),
            dithering: false,
        }
    });
    let guard = egui_pilot_ai_runtime::RuntimeGuard::attach(
        &cc.egui_ctx,
        egui_pilot_ai_transport::HostTransport::Stdio(
            egui_pilot_ai_transport::StdioTransport::stdio(64),
        ),
        config,
    );
    guard.pilot().set_coach_palette(App::coach_palette());
    tracing::info!("EguiPilotAI private devtools runtime attached");
    (
        Some(std::sync::Arc::new(std::sync::Mutex::new(guard))),
        None,
    )
}

/// Shared window geometry and adapter policy for startup and the main app.
fn native_options() -> eframe::NativeOptions {
    let options = eframe::NativeOptions {
        // MAXIMIZED — a fixed logical size overflows small displays at
        // dpr > 1 and shoves the status bar under the taskbar (the v1 bug).
        // The inner size only names the restored-state fallback.
        // `--window <w>x<h>` boots RESTORED at that size — proofs must
        // run at real window sizes, not only maximized (the footer bug
        // hid behind maximized-only screenshots).
        viewport: {
            let all: Vec<String> = std::env::args().collect();
            let restored: Option<(f32, f32)> = all
                .iter()
                .position(|a| a == "--window")
                .and_then(|i| all.get(i + 1))
                .and_then(|s| {
                    let (w, h) = s.split_once('x')?;
                    Some((w.parse().ok()?, h.parse().ok()?))
                });
            // Min small enough for scaled displays (the shell's zone test
            // pins chrome at ANY size); the fit guard owns the rest.
            let builder = egui::ViewportBuilder::default().with_min_inner_size([640.0, 480.0]);
            match restored {
                Some((w, h)) => builder.with_maximized(false).with_inner_size([w, h]),
                None => builder
                    .with_maximized(true)
                    .with_inner_size([1440.0, 900.0]),
            }
        },
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    #[cfg(feature = "eguipilotai-devtools")]
    let options = configure_pilot_adapter(options);

    options
}

/// The harness/boot flags, parsed once in `main` — one value, not a
/// nine-argument constructor.
struct Boot {
    shot: Option<std::path::PathBuf>,
    boot_route: Option<(String, String)>,
    production_bible: Option<std::path::PathBuf>,
    focus: Option<String>,
    lib_section: Option<String>,
    author_editor: bool,
    author_layout: Option<String>,
    author_interaction: Option<String>,
    author_shelf: Option<String>,
    author_container: Option<String>,
    author_draft: usize,
    card_tab: Option<String>,
    shot_frame: u32,
    viziwiz_open: bool,
    viziwiz_snap: bool,
    chat_open: bool,
    #[cfg(feature = "eguipilotai-devtools")]
    chat_authored: bool,
    #[cfg(feature = "eguipilotai-devtools")]
    chat_proof: Option<chat::ChatProofMode>,
    steps_hotkey_drill: bool,
    steps_drill: Option<u32>,
    video_drill: Option<u32>,
    video_format: Option<String>,
    video_audio: Option<String>,
    mood: Option<usize>,
    present: Option<String>,
    run_lesson: Option<String>,
    presenter_drill: Option<usize>,
    /// Harness only: blocks of the show's first card to tap, in order (R323
    /// part 5).
    tap: Vec<String>,
    /// Harness only: stand-in displays for Run (R314).
    displays: Option<String>,
    session_drill: Option<u32>,
    open_session: Option<String>,
    open_replay: Option<String>,
    open_rail: Option<String>,
    inspector: bool,
    open_episode: Option<String>,
    import_drill: Option<String>,
    save_comp: Option<String>,
    lottie_import: Option<String>,
    fx_drill: Option<(String, String)>,
    preview_drill: Option<String>,
    l4_drill: bool,
    mblur_drill: bool,
    make_slide: Option<String>,
    run_workflow: Option<String>,
    dry_run_workflow: Option<String>,
    /// The agent seam's port; None = `--no-seam`.
    seam_port: Option<u16>,
    /// Signal ledger (Phase 2) — Parquet writer under `.userdata/analytics/`.
    ledger: bool,
    /// The piggyback pass — recover cost from sessions already on disk.
    ai_backfill: bool,
    /// Where the seam hands the app's driver its calls (`POST /pilot`).
    #[cfg(feature = "eguipilotai-devtools")]
    drive_calls: Option<std::sync::mpsc::Sender<dpl_seam::PilotCall>>,
}

struct App {
    shell: Shell,
    /// The estate every holder shares, kept here so a reconnect can reopen
    /// it in place (ST2b).
    estate: Option<std::sync::Arc<dpl_estate::Estate>>,
    /// Another DevPULSE window had this library open first (R314): this
    /// window's estate is its own and not kept, and the banner says so.
    second_window: bool,
    /// Where the library was when the app opened, and how many times a
    /// library had opened then: a new count means it came back (ST2b).
    library_at: Option<std::path::PathBuf>,
    library_opened: u64,
    /// Looks for the library while it is unplugged.
    library_watch: Option<dpl_roots::Watch>,
    /// The Library card's request, on its own thread: walking a big library
    /// on a slow drive must never freeze the window.
    library_job: Option<std::sync::mpsc::Receiver<Result<LibraryDone, String>>>,
    /// The folder browser the Library card asked for, and what it is for.
    library_pick: Option<(LibraryPick, dpl_files::FilePick)>,
    /// Looks at every location every two seconds while the library is open
    /// (ST5a′), and repaints when one went, came back or moved.
    location_watch: Option<dpl_roots::Watch>,
    /// The backend's worker and the status bar's Backend cell (BE1).
    backend: Option<backend::BackendCell>,
    /// The locations' change count the indexer last looked at (ST5b).
    locations_seen: u64,
    /// The last-written ColdLight picks, so a write only happens when the
    /// operator actually changed something.
    chrome_choices: ChromeChoices,
    /// The one fabric — kept for the first-frame waker install (the
    /// egui Context exists only inside frames; doctrine law 6).
    fabric: Fabric,
    waker_installed: bool,
    viziwiz: dpl_viziwiz::Viziwiz,
    chat: chat::ChatWindowCoordinator,
    shot: Option<std::path::PathBuf>,
    frames: u32,
    shot_frame: u32,
    viziwiz_snap: bool,
    snap_frames: u32,
    steps_hotkey_drill: bool,
    hotkey_frames: u32,
    hotkey_phase: u8,
    hotkey_mark: u32,
    steps_drill: Option<u32>,
    sd_frames: u32,
    sd_phase: u8,
    sd_marks: u32,
    video_drill: Option<u32>,
    video_format: Option<String>,
    video_audio: Option<String>,
    video_frames: u32,
    video_started: Option<std::time::Instant>,
    session_drill: Option<u32>,
    drill_frames: u32,
    drill_started: Option<std::time::Instant>,
    #[cfg(feature = "eguipilotai-devtools")]
    pilot_runtime: Option<PilotRuntime>,
    #[cfg(feature = "eguipilotai-devtools")]
    coach_signals: Option<coach_signals::CoachSignals>,
    /// Every signal id a touchpoint may wait for in this build, resolved from
    /// the hub registry and the provider registrations at boot.
    #[cfg(feature = "eguipilotai-devtools")]
    coach_catalog: Vec<egui_pilot_ai::protocol::SignalId>,
    /// Durable stamped-signal writer. `None` when `--ledger` was not set.
    ledger: Option<dpl_ledger::LedgerTap>,
}

impl App {
    fn new(boot: Boot) -> Self {
        let Boot {
            shot,
            boot_route,
            production_bible,
            focus,
            lib_section,
            author_editor,
            author_layout,
            author_interaction,
            author_shelf,
            author_container,
            author_draft,
            card_tab,
            shot_frame,
            viziwiz_open,
            viziwiz_snap,
            chat_open,
            #[cfg(feature = "eguipilotai-devtools")]
            chat_authored,
            #[cfg(feature = "eguipilotai-devtools")]
            chat_proof,
            steps_hotkey_drill,
            steps_drill,
            video_drill,
            video_format,
            video_audio,
            mood,
            present,
            run_lesson,
            presenter_drill,
            tap,
            displays,
            session_drill,
            open_session,
            open_replay,
            open_rail,
            inspector,
            open_episode,
            import_drill,
            save_comp,
            lottie_import,
            fx_drill,
            preview_drill,
            l4_drill,
            mblur_drill,
            make_slide,
            run_workflow,
            dry_run_workflow,
            seam_port,
            ledger: ledger_on,
            ai_backfill: ai_backfill_on,
            #[cfg(feature = "eguipilotai-devtools")]
            drive_calls,
        } = boot;
        // Only the devtools build has a driver; the seam's `/pilot` answers
        // "not in this build" without one.
        #[cfg(not(feature = "eguipilotai-devtools"))]
        let drive_calls: Option<std::sync::mpsc::Sender<dpl_seam::PilotCall>> = None;
        let mut workbench = dpl_hub_workbench::WorkbenchHub::default();
        if let Some(id) = focus {
            workbench.set_focus(id);
        }
        // Section BEFORE focus would be pointless — `set_focus` pins TEMPLATES
        // — so the section seam runs after and wins when both are given.
        // Container BEFORE the drafts: a draft started under the wrong
        // heading would be labelled by the wrong container in the strip.
        if let Some(slug) = &author_container {
            workbench.author_container(slug);
        }
        if author_draft > 0 {
            workbench.author_draft(author_draft);
        }
        if author_editor {
            workbench.open_author_editor();
        }
        if let Some(id) = &author_layout {
            workbench.open_author_layout(id);
        }
        if let Some(id) = &author_interaction {
            workbench.open_author_interaction(id);
        }
        if let Some(slug) = &author_shelf {
            if !workbench.open_author_shelf(slug) {
                tracing::warn!(slug = %slug, "unknown --author-shelf; the shelf stays as it was");
            }
        }
        // After the editor seam: the tab only exists once the overlay is open,
        // and this opens one itself when nothing else did.
        if let Some(slug) = &card_tab {
            workbench.open_card_tab(slug);
        }
        if let Some(slug) = &lib_section {
            if !workbench.set_lib_section(slug) {
                tracing::warn!(
                    slug = %slug,
                    "unknown --lib-section; the Library opens on its default wall"
                );
            }
        }
        // The episode-wall seam (D5 proofs).
        if let Some(id) = &open_episode {
            workbench.open_episode(id);
        }
        // ONE fabric, shared: the shell publishes AND (since D2) listens;
        // the Present hub requests full-bleed over it.
        let fabric = Fabric::new();
        // Open the ledger ears AT FABRIC BIRTH — before boot drills publish —
        // so harness mutations land in Parquet exactly like real ones.
        let ledger = if ledger_on {
            let root = dpl_roots::userdata_root().join("analytics");
            match dpl_ledger::LedgerTap::open(&fabric, root.clone()) {
                Ok(tap) => {
                    tracing::info!(root = %root.display(), "signal ledger writing");
                    if ai_backfill_on {
                        run_ai_backfill(&fabric, &root);
                    }
                    Some(tap)
                }
                Err(e) => {
                    tracing::warn!(error = %e, "signal ledger failed to open — continuing without it");
                    None
                }
            }
        } else {
            None
        };
        // Open the shell's signal ears AT FABRIC BIRTH (W8): the boot
        // drills below publish real signals; ears opened later miss them.
        let shell_capture_rx = fabric.subscribe_capture();
        let shell_jobs_rx = fabric.subscribe_jobs();
        let shell_providers_rx = fabric.subscribe_providers();
        let mut present_hub = dpl_hub_present::PresentHub::new(fabric.clone());
        if let Some(spec) = &displays {
            if let Err(e) = present_hub.inject_displays(spec) {
                eprintln!("{e}");
            }
        }
        if let Some(id) = &present {
            present_hub.open_show(id);
        } else if let Some(id) = &run_lesson {
            present_hub.run_lesson(id);
        }
        // The teleprompter drill (D4 proofs) rides an open show.
        if let (Some(n), true) = (presenter_drill, present.is_some() || run_lesson.is_some()) {
            present_hub.presenter_drill(n);
        }
        if present.is_some() || run_lesson.is_some() {
            for id in &tap {
                present_hub.tap_drill(id);
            }
        }
        // Ring-0 estate (Fjall+Moka): durable shell route + WiredFRONT
        // lastComp for the agent seam. Open failure never kills the app.
        // A second DevPULSE window on this library (R314) finds it held: it
        // keeps an estate of its own, not saved, and says so.
        let mut second_window = false;
        let estate: Option<std::sync::Arc<dpl_estate::Estate>> =
            match dpl_estate::Estate::open_guarded(
                &dpl_roots::userdata_root().join("estate"),
                std::sync::Arc::new(dpl_roots::writable),
            ) {
                Ok(e) => {
                    if let Some(aside) = e.stepped_aside() {
                        // Says it ONCE, plainly, and names where the old store
                        // went. The estate only ever held `shell/route` and
                        // `wiredfront/last-comp`, so the cost is that the app
                        // reopens on the default route — not lost work.
                        tracing::warn!(
                            stale = %aside.display(),
                            "estate was unreadable (older on-disk format) — moved aside and started fresh; \
                             the remembered route and last comp reset"
                        );
                    }
                    Some(std::sync::Arc::new(e))
                }
                Err(dpl_estate::OpenError::InUse(held)) => {
                    second_window = true;
                    let own = std::env::temp_dir()
                        .join("devpulselabs-second-window")
                        .join(format!("estate-{}", std::process::id()));
                    let _ = std::fs::remove_dir_all(&own);
                    match dpl_estate::Estate::open(&own) {
                        Ok(e) => {
                            tracing::info!(
                                held = %held.display(),
                                own = %own.display(),
                                "another DevPULSE window has this library open — this window keeps its own estate, not saved"
                            );
                            Some(std::sync::Arc::new(e))
                        }
                        Err(e) => {
                            tracing::warn!(%e, "second window's own estate failed — durable seam state disabled");
                            None
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!(%e, "estate open failed — durable seam state disabled");
                    None
                }
            };
        // The harness path into the SESSIONS player (S2).
        let mut wiredfront = dpl_hub_wiredfront::WiredfrontHub::default();
        // WIRE THE FABRIC BEFORE THE DRILLS (W8 fix): harness mutations
        // must signal exactly like real actions — the old ordering ran
        // import/pin/save drills against an unwired hub, silently
        // emitting nothing.
        workbench.wire_fabric(&fabric);
        let (workflows, workflow_requests) = dpl_fabric::workflow_channel();
        wiredfront.wire_fabric(&fabric, workflow_requests);
        if let Some(path) = production_bible {
            workflows
                .try_send(dpl_fabric::WorkflowRequest::OpenIntakeSource(path))
                .expect("the newly wired workflow editor has an empty request queue");
        }
        if let Some(est) = &estate {
            wiredfront.wire_estate(std::sync::Arc::clone(est));
        }
        if let Some(rel) = &open_session {
            wiredfront.open_session(rel);
        }
        // The gallery's in-place replay seam (L1e).
        if let Some(rel) = &open_replay {
            wiredfront.open_replay(rel);
        }
        // The import seam's real-exe drill (W2): the SAME path an
        // Explorer drop takes, headlessly staged.
        if let Some(dir) = &import_drill {
            wiredfront.import_drill(std::path::Path::new(dir));
        }
        // R1z's harness seam: persist the drilled comp (and the
        // last-comp state) through the Save chip's exact path.
        if let Some(name) = &save_comp {
            wiredfront.save_comp(name);
        }
        // L2: import a native Lottie onto the timeline (the drill seam).
        if let Some(file) = &lottie_import {
            wiredfront.import_lottie(std::path::Path::new(file));
        }
        // L3: the alpha-overlay proof — base cut + transformed/tinted FX
        // overlay, rendered synchronously before the first frame.
        if let Some(rel) = &preview_drill {
            wiredfront.preview_drill(rel);
        }
        if let Some((clip, fx)) = &fx_drill {
            wiredfront.fx_drill(clip, fx);
        }
        // L4's harness seam: blend + matte + LUT in one synchronous proof.
        if mblur_drill {
            wiredfront.mblur_drill();
        }
        if l4_drill {
            wiredfront.l4_drill();
        }
        // W11's harness seam: mint a media slide from an artifact through the
        // shelf's exact "Make slide" path (image/video → one, pdf → pages).
        if let Some(rel) = &make_slide {
            wiredfront.make_slide(rel);
        }
        // WF1's harness seam: run a registered workflow through the
        // Workflows tab's exact Run path (jobs facts ride the wired fabric).
        if let Some(id) = &run_workflow {
            wiredfront.run_workflow(id);
        }
        // The honest preview: the same census, none of the spend.
        if let Some(id) = &dry_run_workflow {
            wiredfront.dry_run_workflow(id);
        }
        // No launch-directory authority: the project host discovers adapters
        // off-thread after validating the selected project.
        let codex_activation = chat::project::unconfigured_codex();
        let grok_activation = chat::project::unconfigured_grok();
        // One census, read BEFORE the registrations so activation can be
        // derived from what is actually on this machine (H1 §3.1). The same
        // value is threaded into the chat window config below — the roots are
        // never walked twice.
        #[cfg(feature = "eguipilotai-devtools")]
        let history_catalog = if chat_authored {
            dpl_chat_store::HistoryCatalog::default()
        } else {
            local_chat_history_catalog()
        };
        #[cfg(not(feature = "eguipilotai-devtools"))]
        let history_catalog = local_chat_history_catalog();
        // Chat providers register as data. The peer-window UI never names one;
        // only independently qualified subscription activation is projected.
        // Conversation transport remains visibly blocked.
        #[cfg(feature = "eguipilotai-devtools")]
        let authored_chat = chat_authored.then(dpl_chat_testkit::authored_chat);
        #[cfg(feature = "eguipilotai-devtools")]
        let chat_registrations = authored_chat.as_ref().map_or_else(
            || {
                catalog_registrations(
                    &[
                        (
                            "codex",
                            codex_activation.activation().clone(),
                            codex_activation.activation_capability_qualified(),
                        ),
                        (
                            "grok",
                            grok_activation.activation().clone(),
                            grok_activation.activation_capability_qualified(),
                        ),
                    ],
                    &history_catalog,
                )
            },
            |fixture| fixture.providers.clone(),
        );
        #[cfg(not(feature = "eguipilotai-devtools"))]
        let chat_registrations = catalog_registrations(
            &[
                (
                    "codex",
                    codex_activation.activation().clone(),
                    codex_activation.activation_capability_qualified(),
                ),
                (
                    "grok",
                    grok_activation.activation().clone(),
                    grok_activation.activation_capability_qualified(),
                ),
            ],
            &history_catalog,
        );
        // Read the registered providers before the registrations are moved —
        // the coach catalog names them so an agent can wait for one provider's
        // activation rather than any provider's.
        #[cfg(feature = "eguipilotai-devtools")]
        let coach_providers: Vec<dpl_ai_core::provider::ProviderId> = chat_registrations
            .iter()
            .map(|registration| registration.manifest.descriptor.id)
            .collect();
        let chat_runtime =
            dpl_chat_runtime::ChatRuntime::try_from_registrations(chat_registrations)
                .unwrap_or_else(|error| {
                    tracing::error!(%error, "chat provider registry rejected");
                    dpl_chat_runtime::ChatRuntime::default()
                });
        // The authored fixture's conversations are chat's half of its
        // registrations; they join the runtime once it holds the providers.
        #[cfg(feature = "eguipilotai-devtools")]
        let chat_runtime = {
            let mut chat_runtime = chat_runtime;
            if let Some(fixture) = authored_chat.as_ref() {
                if let Err(error) = fixture.seed(&mut chat_runtime) {
                    tracing::error!(%error, "authored chat fixture rejected");
                }
            }
            chat_runtime
        };
        // The registry — a new hub is ONE line here and nothing else.
        let hubs: Vec<Box<dyn Hub>> = vec![
            Box::new(dpl_hub_home::HomeHub),
            // The doctrine map (§3): the operator's content rides right
            // under Home. Shows are discovered once at boot.
            Box::new(dpl_hub_shows::ShowsHub::new()),
            Box::new(present_hub),
            Box::new(workbench),
            Box::new(wiredfront),
            Box::new(dpl_hub_coach::CoachHub::new()),
        ];
        // The lite route launcher's targets: each registered hub's label and
        // its home route (HubSpec::default_route → first subroute). Built here,
        // before `hubs` is moved into the shell, and handed to the peer window.
        // The FULL hub/sub census, one entry per SUBROUTE in the one
        // route grammar (`hub/sub`, the seam's `route_str` law) — no
        // longer the hub-defaults "lite launcher" list this began as:
        // /route validates against and navigates through exactly what
        // the platform registers (BND1).
        let chat_routes: Vec<(String, Route)> = hubs
            .iter()
            .flat_map(|hub| {
                let spec = hub.spec();
                spec.subroutes.iter().map(move |sub| {
                    (
                        format!("{}/{}", spec.id.0, sub.id.0),
                        Route {
                            hub: spec.id,
                            sub: sub.id,
                        },
                    )
                })
            })
            .collect();
        // Registry for estate hydrate + the agent seam (same specs the shell has).
        let seam_registry = dpl_seam::Registry::new(hubs.iter().map(|h| h.spec()).collect());
        #[cfg(feature = "eguipilotai-devtools")]
        let coach_catalog = coach_signals::declare(hubs.iter().map(|h| h.spec()), coach_providers);

        let mut viziwiz = dpl_viziwiz::Viziwiz::new(&fabric);
        if viziwiz_open {
            viziwiz.open_now();
        }
        let mut shell = Shell::with_ears(
            hubs,
            fabric.clone(),
            shell_capture_rx,
            shell_jobs_rx,
            shell_providers_rx,
        );
        if second_window {
            shell.set_library_notice(Some(dpl_shell::LibraryNotice::SecondWindow));
        }
        shell
            .register_window_accessory(dpl_shell::status::WindowAccessory {
                key: dpl_chat_window::WINDOW_KEY,
                pilot_id: dpl_chat_window::LAUNCHER_ID,
                icon: "bot",
                label: "Chat",
                tone: dpl_coldlight::Tone::Cyan,
                tooltip: "Open, restore, or focus the DevPULSE Chat peer window",
            })
            .unwrap_or_else(|key| panic!("duplicate shell window accessory: {key}"));
        // The provenance stamp (git hash · utc, build.rs) — the running app
        // proves which code it is, in the status grid's build cell.
        shell.set_build(env!("DPL_BUILD"));
        if let Some(m) = mood {
            shell.set_harness_mood(m);
        }
        // Recorded before the match consumes it: a harness route must not
        // become the operator's persisted landing route.
        let harness_route = boot_route.is_some();
        match boot_route {
            // The harness route: HubId/SubId are &'static str newtypes, so the
            // CLI strings are leaked once — a harness-only allocation.
            Some((h, s)) => {
                let route = Route {
                    hub: dpl_hub::HubId(Box::leak(h.into_boxed_str())),
                    sub: dpl_hub::SubId(Box::leak(s.into_boxed_str())),
                };
                shell.navigate(route);
            }
            // Estate restore when present + registry-valid; else the prep house.
            None => {
                if let Some(route) = dpl_seam::hydrated_route(estate.as_deref(), &seam_registry) {
                    shell.navigate(route);
                } else {
                    shell.navigate(Route {
                        hub: dpl_hub_wiredfront::HUB,
                        sub: dpl_hub_wiredfront::VIZIWIZ,
                    });
                }
            }
        }
        // Spawn the seam AFTER the boot navigate so we can seed last_route
        // (broadcast subscribers miss events published before they subscribe).
        if let Some(port) = seam_port {
            dpl_seam::spawn(dpl_seam::SeamBoot {
                fabric: fabric.clone(),
                registry: seam_registry,
                root: dpl_roots::content_root(),
                estate: estate.clone(),
                // A HARNESS route is never the operator's landing route.
                // `--route` exists so a surface can prove itself; seeding it
                // here persisted it to the estate, so the next plain
                // double-click opened wherever the last drill happened to
                // stop. Proof runs must not mutate operator state — the same
                // law that keeps proof-shot runs off the content index.
                seed: if harness_route {
                    None
                } else {
                    Some(shell.route())
                },
                port,
                // Where a client reads this launch's port and token.
                token_file: dpl_roots::userdata_root().join("seam.json"),
                pilot: drive_calls,
            });
        }
        // `--open-rail <hub>` — the accordion pinned open (L1a proofs).
        // The CLI string is leaked once, like the boot route's.
        if let Some(h) = open_rail {
            shell.set_open_house(Some(dpl_hub::HubId(Box::leak(h.into_boxed_str()))));
        }
        // `--inspector` — the overlay pinned open for proof shots.
        if inspector {
            shell.set_inspector_open(true);
        }
        if present.is_some() || run_lesson.is_some() {
            // The harness path: the hub opened its deck before the shell
            // subscribed to the fabric, so full-bleed is set directly.
            shell.navigate(Route {
                hub: dpl_hub_present::HUB,
                sub: dpl_hub_present::SHOWS,
            });
            shell.set_full_bleed(true);
        }
        // One session, one determinism gate. Evidence-forced when this boot
        // is a proof shot — policy, not operator whim (§9.2).
        let determinism = dpl_intent::DeterminismGate::default();
        if shot.is_some() {
            determinism.force_evidence();
            fabric.publish_intent(dpl_fabric::IntentEvent::DeterminismChanged {
                mode: dpl_intent::DeterminismMode::Strict,
                cause: Some(dpl_intent::StrictCause::Evidence),
            });
        }
        shell.attach_determinism(determinism.clone());
        let chat = chat::ChatWindowCoordinator::new(
            &fabric,
            chat_runtime,
            chat::ChatWindowConfig {
                workflows,
                initial_route: shell.route(),
                catalog: history_catalog,
                routes: chat_routes,
                authored_models: {
                    #[cfg(feature = "eguipilotai-devtools")]
                    {
                        authored_chat.map(|fixture| (fixture.social, fixture.interactions))
                    }
                    #[cfg(not(feature = "eguipilotai-devtools"))]
                    {
                        None
                    }
                },
                codex_activation,
                grok_activation,
                open_at_boot: chat_open,
                estate: estate.clone(),
                #[cfg(feature = "eguipilotai-devtools")]
                proof_mode: chat_proof,
            },
        );
        chat.attach_determinism(determinism);

        // What the operator last picked, applied before the first frame so the
        // app opens wearing it rather than flashing the authored look first.
        let chrome_choices = ChromeChoices::load(&dpl_roots::userdata_root());
        chrome_choices.apply();

        Self {
            shell,
            estate,
            second_window,
            library_at: dpl_roots::library(),
            library_opened: dpl_roots::generation(),
            library_watch: None,
            library_job: None,
            library_pick: None,
            location_watch: None,
            backend: None,
            locations_seen: 0,
            chrome_choices,
            fabric,
            waker_installed: false,
            viziwiz,
            chat,
            shot,
            frames: 0,
            shot_frame,
            viziwiz_snap,
            snap_frames: 0,
            steps_hotkey_drill,
            hotkey_frames: 0,
            hotkey_phase: 0,
            hotkey_mark: 0,
            steps_drill,
            sd_frames: 0,
            sd_phase: 0,
            sd_marks: 0,
            video_drill,
            video_format,
            video_audio,
            video_frames: 0,
            video_started: None,
            session_drill,
            drill_frames: 0,
            drill_started: None,
            #[cfg(feature = "eguipilotai-devtools")]
            pilot_runtime: None,
            #[cfg(feature = "eguipilotai-devtools")]
            coach_signals: None,
            #[cfg(feature = "eguipilotai-devtools")]
            coach_catalog,
            ledger,
        }
    }

    /// A location waiting to be indexed — one just added, a pinned pack
    /// moved in, an imported file's folder — is indexed once it is online
    /// (ST5b), whichever hub is showing. The shelf reloads when one ends.
    fn index_locations(&mut self, ctx: &egui::Context) {
        let seen = dpl_roots::locations_changed();
        if seen == self.locations_seen {
            return;
        }
        self.locations_seen = seen;
        let (fabric, ctx) = (self.fabric.clone(), ctx.clone());
        dpl_composer::index_waiting(move || {
            fabric.publish_capture(dpl_fabric::CaptureEvent::InboxChanged);
            ctx.request_repaint();
        });
    }

    /// The Library cell and card (ST3): where the library lives, every
    /// frame, and the card's requests. Move it records the move and restarts,
    /// so the copy runs before anything opens the library (ruled 2026-10-31).
    fn library_card(&mut self, ctx: &egui::Context) {
        self.shell
            .set_library_home(dpl_roots::home().map(|home| dpl_shell::LibraryHome {
                place: if home.drill {
                    "for this run".into()
                } else if home.linked {
                    format!(
                        "on {}",
                        home.path.file_name().map_or_else(
                            || home.path.display().to_string(),
                            |name| { name.to_string_lossy().into_owned() }
                        )
                    )
                } else {
                    "with the program".into()
                },
                path: home.path.display().to_string(),
                label: home.label,
                linked: home.linked,
                drill: home.drill,
            }));
        if let Some(request) = self.shell.take_library_request() {
            let browse = |title: &str| dpl_files::FilePick::folder(title, None, ctx);
            match request {
                dpl_shell::LibraryRequest::PlanHome => self.library_work(ctx, || {
                    dpl_roots::program_library()
                        .and_then(|to| dpl_roots::plan_switch(&to))
                        .map(LibraryDone::Plan)
                }),
                dpl_shell::LibraryRequest::Move(to) => self.library_work(ctx, move || {
                    dpl_roots::request_move(&to).map(LibraryDone::Moving)
                }),
                dpl_shell::LibraryRequest::ChooseMove => {
                    self.library_pick = Some((
                        LibraryPick::Move,
                        browse("Choose a folder for your library"),
                    ));
                }
                dpl_shell::LibraryRequest::OpenLibrary => {
                    self.library_pick = Some((LibraryPick::Open, browse("Open a library")));
                }
                dpl_shell::LibraryRequest::AddFolder => {
                    self.library_pick =
                        Some((LibraryPick::Add, browse("Add a folder to your library")));
                }
            }
        }
        if let Some((purpose, pick)) = &self.library_pick {
            let purpose = *purpose;
            match pick.poll() {
                dpl_files::Picked::Waiting => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                dpl_files::Picked::Cancelled => {
                    self.library_pick = None;
                    self.shell.set_library_said(None);
                }
                dpl_files::Picked::Chosen(chosen) => {
                    let Some(folder) = chosen.into_iter().next() else {
                        self.library_pick = None;
                        self.shell.set_library_said(None);
                        return;
                    };
                    self.library_pick = None;
                    match purpose {
                        LibraryPick::Move => self.library_work(ctx, move || {
                            dpl_roots::plan_switch(&folder).map(LibraryDone::Plan)
                        }),
                        LibraryPick::Open => {
                            self.library_work(ctx, move || point_at_library(&folder))
                        }
                        LibraryPick::Add => self.library_work(ctx, move || {
                            let name = dpl_files::folder_name(&folder);
                            dpl_roots::add_location(&folder, &name).map(|_| {
                                LibraryDone::Said(format!(
                                    "Added '{name}' to your library, where it is. Nothing in it was copied or changed."
                                ))
                            })
                        }),
                    }
                }
            }
        }
        let Some(done) = &self.library_job else {
            return;
        };
        let result = match done.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("That stopped before it finished. Nothing was changed.".into())
            }
        };
        self.library_job = None;
        match result {
            Ok(LibraryDone::Moving(plan)) => {
                tracing::info!(from = %plan.from.display(), to = %plan.to.display(), "library move asked for; restarting to run it");
                RESTART.store(true, std::sync::atomic::Ordering::Release);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Ok(LibraryDone::Opening(label)) => {
                tracing::info!(library = %label, "another library chosen; restarting on it");
                RESTART.store(true, std::sync::atomic::Ordering::Release);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Ok(LibraryDone::Plan(plan)) => {
                self.shell.set_library_plan(Ok(dpl_shell::LibraryPlanView {
                    from: plan.from.display().to_string(),
                    to: plan.to,
                    size: format!(
                        "{} · {}",
                        storage_startup::files(plan.files),
                        storage_startup::size(plan.bytes)
                    ),
                }));
            }
            Ok(LibraryDone::Said(said)) => self.shell.set_library_said(Some(said)),
            Err(error) => self.shell.set_library_plan(Err(error)),
        }
    }

    /// Run one Library card request on its own thread.
    fn library_work(
        &mut self,
        ctx: &egui::Context,
        work: impl FnOnce() -> Result<LibraryDone, String> + Send + 'static,
    ) {
        let (send, done) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(work());
            repaint.request_repaint();
        });
        self.library_job = Some(done);
    }

    /// A library unplugged mid-session (ST2b). Saves already refuse; here
    /// the banner shows and the watch looks for it. Back where it was, the
    /// estate reopens and kept edits save; back somewhere new, kept edits
    /// save there and the banner offers Restart now (ruled 2026-10-27).
    fn watch_library(&mut self, ctx: &egui::Context) {
        let label = dpl_roots::label().unwrap_or_default();
        if dpl_roots::is_unplugged() {
            if self.library_watch.is_none() {
                tracing::warn!(library = %label, "library unplugged; saves wait until it is back");
                let ctx = ctx.clone();
                self.library_watch = dpl_roots::watch(move || ctx.request_repaint())
                    .map_err(|error| tracing::warn!(%error, "the library won't be looked for"))
                    .ok();
            }
            self.shell
                .set_library_notice(Some(dpl_shell::LibraryNotice::Unplugged { label }));
            return;
        }
        if dpl_roots::generation() != self.library_opened {
            self.library_opened = dpl_roots::generation();
            self.library_watch = None;
            let now = dpl_roots::library();
            if now == self.library_at {
                // A second window's estate is its own, outside the library:
                // nothing to reopen, and it is still the second window.
                if self.second_window {
                    self.shell
                        .set_library_notice(Some(dpl_shell::LibraryNotice::SecondWindow));
                } else {
                    if let Some(estate) = &self.estate {
                        if let Err(error) =
                            estate.reopen(&dpl_roots::userdata_root().join("estate"))
                        {
                            tracing::warn!(%error, "estate could not reopen after the library came back");
                        }
                    }
                    self.shell.set_library_notice(None);
                }
                tracing::info!(library = %label, "library back; kept edits saving");
            } else {
                let place = now
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                tracing::info!(library = %label, %place, "library back somewhere new; Restart now offered");
                self.shell
                    .set_library_notice(Some(dpl_shell::LibraryNotice::Moved { label, place }));
            }
            self.shell.library_back();
        }
        if self.shell.take_restart() {
            RESTART.store(true, std::sync::atomic::Ordering::Release);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The app's half of the pilot: what a coach may wait for, the coach
    /// tap into the fabric, and chat's windows.
    #[cfg(feature = "eguipilotai-devtools")]
    fn adopt_pilot(&mut self, runtime: PilotRuntime) {
        {
            let guard = runtime
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard
                .pilot()
                .declare_coach_signals(self.coach_catalog.clone());
            // The reverse seam: every coach lifecycle fact becomes a stamped
            // COACH-domain signal. The tap is a witness — the devtools pipe
            // still drains its own copy.
            let fabric = self.fabric.clone();
            guard.pilot().set_coach_event_tap(move |event| {
                if let Some(event) = coach_fabric::to_fabric(event) {
                    fabric.publish_coach(event);
                }
            });
        }
        self.chat
            .attach_pilot_runtime(std::sync::Arc::clone(&runtime));
        self.pilot_runtime = Some(runtime);
        self.coach_signals = Some(coach_signals::CoachSignals::subscribe(&self.fabric));
    }

    /// Forward this frame's app signals to the coach so a touchpoint can wait
    /// on "the build finished" or "they landed on Workbench".
    ///
    /// One way, and the app decides what is publishable: the toolkit never
    /// subscribes to the fabric, so an agent can only wait for what the
    /// `coach_signals` catalog declares.
    #[cfg(feature = "eguipilotai-devtools")]
    fn publish_coach_signals(&mut self) {
        let (Some(signals), Some(runtime)) = (&mut self.coach_signals, &self.pilot_runtime) else {
            return;
        };
        let drained = signals.drain();
        if drained.is_empty() {
            return;
        }
        let runtime = runtime
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for signal in drained {
            runtime.pilot().note_coach_signal(signal);
        }
    }

    /// A coached control wears the ColdLight paint vocabulary: a crisp cyan
    /// edge, a gradient tint head, and black diffusion scatter dimming the
    /// rest of the screen — never a backdrop blur.
    #[cfg(feature = "eguipilotai-devtools")]
    fn coach_palette() -> egui_pilot_ai::CoachPalette {
        let accent = dpl_coldlight::Tone::Cyan;
        egui_pilot_ai::CoachPalette {
            ring: accent.color(),
            ring_width: 2.0,
            tint: accent.tint(),
            scatter: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 150),
            caption_plate: dpl_coldlight::surface::RAISED,
            caption_edge: dpl_coldlight::surface::HAIRLINE,
            caption_ink: dpl_coldlight::ink::STRONG,
            caption_font: egui::FontId::proportional(13.0),
            corner_radius: dpl_coldlight::RADIUS_SM,
        }
    }

    /// The harness: request a screenshot on `shot_frame` (default 6 — theme +
    /// fonts settled; pass a later frame to let sweeps reach rest first),
    /// save it when the event arrives, exit.
    fn screenshot_harness(&mut self, ctx: &egui::Context) {
        if let Some(ok) = dpl_shell::screenshot::frame(
            ctx,
            self.shot.as_deref(),
            &mut self.frames,
            self.shot_frame,
        ) {
            // process::exit skips Drop and eframe's own exit: run the exit
            // path, so durable events are flushed and the app's Postgres is
            // stopped (it was left running after every shot).
            eframe::App::on_exit(self);
            std::process::exit(i32::from(!ok));
        }
    }
}

/// Every AI in the catalog, registered in catalog order (AH1a): one list,
/// never a second hand-written one.
///
/// An AI whose catalog entry names a qualified adapter carries that adapter's
/// live activation. Every other AI starts in the state the catalog alone can
/// justify, and the presence probe and the machine scan say what is on this
/// computer once they answer.
fn catalog_registrations(
    adapters: &[(&str, dpl_ai_core::activation::ActivationState, bool)],
    history: &dpl_chat_store::HistoryCatalog,
) -> Vec<dpl_ai_core::registration::ProviderRegistration> {
    dpl_ai_core::catalog::catalog()
        .entries
        .iter()
        .map(|entry| {
            let adapter = entry
                .adapter
                .and_then(|name| adapters.iter().find(|(known, ..)| *known == name));
            let registration = match adapter {
                Some((_, activation, qualified)) => {
                    activation_registration(entry.manifest, activation.clone(), *qualified)
                }
                None => {
                    let mut planned =
                        dpl_ai_core::registration::ProviderRegistration::planned(entry.manifest);
                    if let Some(activation) = catalog_activation(entry) {
                        planned.activation = activation;
                    }
                    planned
                }
            };
            with_local_history(registration, history)
        })
        .collect()
}

/// What the catalog alone can say about an AI before anything is probed.
/// `None` keeps the planned state, for an AI whose own sign-in check will
/// answer.
fn catalog_activation(
    entry: &dpl_ai_core::catalog::CatalogEntry,
) -> Option<dpl_ai_core::activation::ActivationState> {
    use dpl_ai_core::activation::{ActivationState, RecoveryAction, RecoveryActionKind};
    use dpl_ai_core::catalog::EntryKind;

    if entry.presence.is_some() {
        return None;
    }
    let label = entry.manifest.descriptor.label;
    let detectable = !entry.installs.is_empty() || !entry.tells.is_empty();
    let (reason, get) = match entry.kind {
        EntryKind::Desktop if detectable => {
            ("Not found on this computer.".to_owned(), "Get the app")
        }
        EntryKind::Desktop => (
            "DevPULSE can't recognise this app on a computer yet.".to_owned(),
            "Read about it",
        ),
        EntryKind::Agent => (
            format!(
                "DevPULSE can't check for {label} on this computer yet. Chatting with it \
                 comes with the ACP adapter (A2b)."
            ),
            "Read about it",
        ),
    };
    Some(ActivationState::NotInstalled {
        reason,
        recovery: entry
            .homepage
            .map(|_| {
                vec![RecoveryAction::new(
                    RecoveryActionKind::InstallInstructions,
                    get,
                )]
            })
            .unwrap_or_default(),
    })
}

fn activation_registration(
    manifest: dpl_ai_core::provider::ProviderManifest,
    activation: dpl_ai_core::activation::ActivationState,
    subscription_auth_qualified: bool,
) -> dpl_ai_core::registration::ProviderRegistration {
    let mut registration = dpl_ai_core::registration::ProviderRegistration::planned(manifest);
    registration.activation = activation;
    if subscription_auth_qualified {
        registration
            .qualified_capabilities
            .insert(dpl_ai_core::capability::Capability::SubscriptionAuth);
    }
    registration
}

/// Local transcripts are a real, working capability — not a consolation
/// prize for a missing live adapter. A provider whose history root exists on
/// this machine is ACTIVATED for what it can actually do: read and page its
/// own past sessions. `can_send` stays false because it never gains
/// `StreamTurns`, so the composer disables itself with no new gate, and
/// `Experimental`'s reason string never over-claims what is wired.
///
/// The `is_activated` guard is what keeps this safe for Codex and Grok: a
/// provider that already activated LIVE keeps its own state and merely gains
/// the two history capabilities it genuinely has.
fn with_local_history(
    mut registration: dpl_ai_core::registration::ProviderRegistration,
    catalog: &dpl_chat_store::HistoryCatalog,
) -> dpl_ai_core::registration::ProviderRegistration {
    if !catalog.has_source(registration.manifest.descriptor.id) {
        return registration;
    }
    registration
        .qualified_capabilities
        .insert(dpl_ai_core::capability::Capability::ReadSessions);
    registration
        .qualified_capabilities
        .insert(dpl_ai_core::capability::Capability::PageHistory);
    if !registration.activation.is_activated() {
        registration.activation = dpl_ai_core::activation::ActivationState::Experimental {
            reason: "Local transcripts only — live turns are not qualified yet.".to_owned(),
            // No recovery action: nothing is broken and there is nothing for
            // the operator to fix. The live adapter simply is not built yet.
            recovery: Vec::new(),
        };
    }
    registration
}

fn local_chat_history_catalog() -> dpl_chat_store::HistoryCatalog {
    let mut catalog = dpl_chat_store::HistoryCatalog::default();
    #[cfg(windows)]
    let user_profile = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from);
    #[cfg(not(windows))]
    let user_profile = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let Some(user_profile) = user_profile else {
        tracing::warn!("Chat history disabled: user profile root is unavailable");
        return catalog;
    };

    let codex_root = user_profile.join(".codex").join("sessions");
    if codex_root.is_dir() {
        match dpl_chat_store::JsonlHistorySource::open(
            codex_root,
            dpl_ai_codex::CodexHistoryDecoder,
            dpl_chat_store::HistoryLimits::default(),
        ) {
            Ok(source) => {
                if let Err(error) = catalog.register(source) {
                    tracing::warn!(%error, "Codex history source rejected");
                }
            }
            Err(error) => tracing::warn!(%error, "Codex history source unavailable"),
        }
    }

    let claude_root = user_profile.join(".claude").join("projects");
    if claude_root.is_dir() {
        match dpl_chat_store::JsonlHistorySource::open(
            claude_root,
            dpl_ai_claude::ClaudeHistoryDecoder,
            dpl_chat_store::HistoryLimits::default(),
        ) {
            Ok(source) => {
                if let Err(error) = catalog.register(source) {
                    tracing::warn!(%error, "Claude history source rejected");
                }
            }
            Err(error) => tracing::warn!(%error, "Claude history source unavailable"),
        }
    }

    catalog
}

#[cfg(feature = "eguipilotai-devtools")]
fn configure_pilot_adapter(mut options: eframe::NativeOptions) -> eframe::NativeOptions {
    use egui_wgpu::wgpu::DeviceType;
    use std::sync::Arc;

    let Some(policy) = std::env::var("EGUIPILOTAI_ADAPTER_POLICY").ok() else {
        return options;
    };
    let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup else {
        return options;
    };
    setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
        let compatible = |adapter: &&egui_wgpu::wgpu::Adapter| {
            surface.is_none_or(|surface| adapter.is_surface_supported(surface))
        };
        let software = adapters
            .iter()
            .filter(compatible)
            .find(|adapter| adapter.get_info().device_type == DeviceType::Cpu);
        let hardware = adapters
            .iter()
            .filter(compatible)
            .find(|adapter| adapter.get_info().device_type != DeviceType::Cpu);
        let selected = match policy.as_str() {
            "software-required" => software,
            "hardware-required" => hardware,
            "hardware-preferred" | "hardware-then-software" => hardware.or(software),
            other => return Err(format!("unknown EguiPilotAI adapter policy `{other}`")),
        };
        selected.cloned().ok_or_else(|| {
            format!("adapter policy `{policy}` could not be satisfied by any compatible adapter")
        })
    }));
    options
}

/// `--video-drill`: after a VERIFIED save (the engine already refused a file
/// without its video — and, when asked, audio — stream), check the video
/// timeline against the wall clock a live microphone records on, and fail
/// past one frame (1/30 s). File durations cannot show this: the recorder's
/// `-shortest` trims both streams to the same length however far apart they
/// drifted. Returns the process exit code.
fn video_drill_sync(saved: Option<(&std::path::Path, dpl_engine_capture::Recorded)>) -> i32 {
    let Some((path, recorded)) = saved else {
        eprintln!("video-drill: saved, but the recording was not reported");
        return 1;
    };
    let limit = 1.0 / 30.0;
    let drift = recorded.drift_seconds();
    eprintln!(
        "video-drill: {} · {} frames = {:.3}s of video over {:.3}s of wall clock · drift {drift:.3}s (limit {limit:.3}s)",
        path.display(),
        recorded.frames,
        f64::from(recorded.frames) / 30.0,
        recorded.seconds
    );
    i32::from(drift > limit)
}

/// Resolve the verified app-relative ffmpeg payload and inject that one
/// absolute path into every engine seam. Production never searches PATH,
/// package managers, user installs, or the working directory.
fn init_ffmpeg() {
    match dpl_tools_deps::resolve_current(dpl_tools_deps::FFMPEG) {
        Ok(dependency) => {
            let path = dependency.path().to_owned();
            tracing::info!(
                ffmpeg = %path.display(),
                version = dependency.version(),
                sha256 = dependency.sha256(),
                "verified embedded ffmpeg resolved"
            );
            dpl_engine_capture::set_ffmpeg_path(path.clone());
            dpl_engine_media::set_ffmpeg_path(path.clone());
            dpl_video::set_ffmpeg_path(path);
        }
        Err(error) => {
            tracing::warn!(
                %error,
                "verified embedded ffmpeg is unavailable; previews, probes, and renders will fail"
            );
        }
    }
}

/// Resolve the verified app-relative poppler tree and inject pdftoppm into
/// the composer's PDF rasterizer (the ffmpeg pattern). There is no PATH
/// fallback: without the bundled tool every PDF import returns the honest
/// `PDFTOPPM_MISSING` error (the D0.2 startup check will refuse to open).
fn init_pdftoppm() {
    match dpl_tools_deps::resolve_current(dpl_tools_deps::PDFTOPPM) {
        Ok(dependency) => {
            let path = dependency.path().to_owned();
            tracing::info!(
                pdftoppm = %path.display(),
                version = dependency.version(),
                sha256 = dependency.sha256(),
                "verified embedded pdftoppm resolved"
            );
            dpl_composer::import::set_pdftoppm_path(path);
        }
        Err(error) => {
            tracing::warn!(
                %error,
                "verified embedded pdftoppm is unavailable; PDF import will refuse"
            );
        }
    }
}

/// The taskbar law, continuous (old repo's `lib.rs`, ported): whenever the
/// RESTORED window exceeds the monitor's usable area — boot on a scaled
/// display, a DPI change, a drag across monitors — shrink the inner size
/// (minus the decoration delta) and nudge the window fully on-screen, so
/// the footer is always physically visible. Maximized/fullscreen already
/// respect the work area and are left alone.
fn fit_window(ctx: &egui::Context) {
    // Decide under the input lock; SEND after releasing it.
    let (resize, reposition) = ctx.input(|i| {
        let v = i.viewport();
        let (Some(monitor), Some(outer), Some(inner)) =
            (v.monitor_size, v.outer_rect, v.inner_rect)
        else {
            return (None, None);
        };
        if v.maximized.unwrap_or(false) || v.fullscreen.unwrap_or(false) {
            return (None, None);
        }
        // egui exposes the monitor, not the work area — allow a
        // conservative 48 logical px for the taskbar/panel.
        let work = egui::vec2(monitor.x, monitor.y - 48.0);
        let decor = outer.size() - inner.size();
        let max_inner = work - decor;
        let mut size = inner.size();
        let mut resize = None;
        if size.x > max_inner.x || size.y > max_inner.y {
            size.x = size.x.min(max_inner.x).max(600.0);
            size.y = size.y.min(max_inner.y).max(400.0);
            resize = Some(size);
        }
        let fitted = resize.map_or(outer.size(), |s| s + decor);
        let mut pos = outer.min;
        pos.x = pos.x.min(work.x - fitted.x).max(0.0);
        pos.y = pos.y.min(work.y - fitted.y).max(0.0);
        let reposition = (pos != outer.min).then_some(pos);
        (resize, reposition)
    });
    if let Some(size) = resize {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    }
    if let Some(pos) = reposition {
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
    }
}

// ── the operator's ColdLight picks, remembered ──────────────────────────
//
// `dpl-coldlight` holds the live override table but never touches the
// filesystem — it has no business knowing where `.userdata` is. The app owns
// that, exactly as it owns the assist policy, so persistence costs coldlight
// no dependency and the structure audit stays flat.

/// Which preset each surface is wearing, on disk under the three-ring root.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct ChromeChoices {
    #[serde(default)]
    surfaces: std::collections::BTreeMap<String, String>,
}

const CHROME_CHOICES_FILE: &str = "coldlight.json";

impl ChromeChoices {
    /// A missing or corrupt file is not an error — it means "nothing picked
    /// yet", which is the authored look.
    fn load(userdata: &std::path::Path) -> Self {
        std::fs::read(userdata.join(CHROME_CHOICES_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save(&self, userdata: &std::path::Path) -> std::io::Result<()> {
        let userdata = &dpl_roots::writable(userdata).map_err(std::io::Error::other)?;
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        let temporary = userdata.join(format!("{CHROME_CHOICES_FILE}.tmp"));
        std::fs::write(&temporary, bytes)?;
        std::fs::rename(temporary, userdata.join(CHROME_CHOICES_FILE))
    }

    /// Advance the saved snapshot only after the disk accepted the choice.
    /// A refused save leaves the live choice dirty for the reconnect frame.
    fn save_changed(&mut self, picks: Self, userdata: &std::path::Path) -> std::io::Result<()> {
        if picks.surfaces != self.surfaces {
            picks.save(userdata)?;
            *self = picks;
        }
        Ok(())
    }

    /// What coldlight is wearing right now.
    fn snapshot() -> Self {
        Self {
            surfaces: dpl_coldlight::chrome_choices()
                .into_iter()
                .map(|(surface, id)| (surface, id.to_owned()))
                .collect(),
        }
    }

    /// Apply what was remembered. A preset that no longer exists is DROPPED
    /// with a line rather than killing the launch — a rename must not brick
    /// the app on start.
    fn apply(&self) {
        for (surface, id) in &self.surfaces {
            if !dpl_coldlight::set_chrome_preset(surface, id) {
                eprintln!(
                    "coldlight: remembered preset {id:?} for {surface:?} no longer exists — \
                     falling back to the authored look"
                );
            }
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self) {
        self.chat.flush_project_on_exit();
        if let Some(tap) = self.ledger.take() {
            tap.flush_and_join();
        }
        // Last: everything above may still write to the backend.
        if let Some(backend) = self.backend.take() {
            backend.shutdown();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The WAKER (signal doctrine law 6), installed once: background
        // publishes repaint the UI the same frame — no polling burn.
        if !self.waker_installed {
            self.waker_installed = true;
            let ctx = ui.ctx().clone();
            self.fabric
                .attach_waker(std::sync::Arc::new(move || ctx.request_repaint()));
        }
        self.chat.root_close_requested(ui.ctx());
        fit_window(ui.ctx());
        self.watch_library(ui.ctx());
        self.library_card(ui.ctx());
        if let Some(backend) = &mut self.backend {
            backend.frame(&mut self.shell);
        }
        self.index_locations(ui.ctx());
        self.shell.ui(ui);

        // The picker lives in the shell and mutates coldlight's table; the app
        // notices the change and writes it. Comparing a handful of short
        // strings once a frame is cheaper than threading an event through two
        // crates, and it cannot miss a pick.
        if !dpl_roots::is_unplugged() {
            if let Err(error) = self
                .chrome_choices
                .save_changed(ChromeChoices::snapshot(), &dpl_roots::userdata_root())
            {
                eprintln!("coldlight: could not remember the preset pick: {error}");
            }
        }
        let ctx = ui.ctx().clone();
        self.chat.frame(&ctx, self.shell.route());

        // The Steps chords (Ctrl+Shift+S/9/X) are OS-GLOBAL since C2 —
        // the rdev hook inside viziwiz sees them whether or not this app
        // has focus, so no egui input handling here (it would double-fire).
        self.viziwiz.ui(&ctx);

        // F12: egui's native inspection overlay — the UI debugger.
        if ctx.input(|i| i.key_pressed(egui::Key::F12)) {
            let open = ctx.data_mut(|d| {
                let v = d.get_temp_mut_or(egui::Id::unique("dpl-inspect"), false);
                *v = !*v;
                *v
            });
            tracing::info!(open, "inspection overlay toggled");
        }
        if ctx.data(|d| d.get_temp(egui::Id::unique("dpl-inspect")).unwrap_or(false)) {
            egui::Window::new("inspection")
                .default_size([360.0, 480.0])
                .show(&ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| ctx.inspection_ui(ui));
                });
        }

        // `--viziwiz-snap`: after a few settle frames, fire the real Img/Full
        // handler, report, exit by its own verdict.
        if self.viziwiz_snap {
            self.snap_frames += 1;
            if self.snap_frames == 30 {
                let msg = self.viziwiz.snap_full_now(&ctx).to_string();
                eprintln!("viziwiz-snap: {msg}");
                std::process::exit(if msg.starts_with("saved") { 0 } else { 1 });
            }
            ctx.request_repaint();
        }

        // `--steps-hotkey-drill`: REAL Ctrl+Shift+9 through the OS →
        // rdev hook → chord → recorder. Phase 0 settles the hook thread,
        // then each chord flips the recorder and the drill watches the
        // real state. Exit by verdict; a hung phase times out honestly.
        if self.steps_hotkey_drill {
            self.hotkey_frames += 1;
            match self.hotkey_phase {
                0 if self.hotkey_frames >= 30 => {
                    self.hotkey_phase = 1;
                    std::thread::spawn(|| {
                        if let Err(e) = dpl_engine_steps::simulate_toggle_chord() {
                            eprintln!("steps-hotkey-drill: send failed: {e}");
                        }
                    });
                }
                1 if self.viziwiz.steps_recording() => {
                    eprintln!("steps-hotkey-drill: chord STARTED the recorder");
                    // Settle before the stop chord — two overlapping
                    // simulated sequences interleave their modifier
                    // releases and break the second chord (seen live).
                    self.hotkey_phase = 2;
                    self.hotkey_mark = self.hotkey_frames;
                }
                2 if self.hotkey_frames >= self.hotkey_mark + 60 => {
                    self.hotkey_phase = 3;
                    std::thread::spawn(|| {
                        if let Err(e) = dpl_engine_steps::simulate_toggle_chord() {
                            eprintln!("steps-hotkey-drill: send failed: {e}");
                        }
                    });
                }
                3 if !self.viziwiz.steps_recording() => {
                    eprintln!(
                        "steps-hotkey-drill: chord STOPPED the recorder · status: {}",
                        self.viziwiz.status_text()
                    );
                    std::process::exit(0);
                }
                _ => {}
            }
            if self.hotkey_frames > 600 {
                eprintln!(
                    "steps-hotkey-drill: TIMEOUT in phase {} · status: {}",
                    self.hotkey_phase,
                    self.viziwiz.status_text()
                );
                std::process::exit(1);
            }
            ctx.request_repaint();
        }

        // `--steps-drill <n>` (W5.3): the AI-driven Steps proof — REAL
        // recorder start through the palette handler (self-capture
        // allowed), n real marked window captures, real stop, then the
        // Save-card save path. Exit by the recorder's own verdict.
        if let Some(n) = self.steps_drill {
            self.sd_frames += 1;
            match self.sd_phase {
                0 if self.sd_frames >= 30 => {
                    let msg = self.viziwiz.steps_start_drill_now().to_string();
                    eprintln!("steps-drill: {msg}");
                    if !msg.contains("recording") {
                        std::process::exit(1);
                    }
                    self.sd_phase = 1;
                }
                1 if self.sd_frames.is_multiple_of(45) => {
                    if self.sd_marks < n {
                        self.viziwiz.steps_mark_now();
                        self.sd_marks += 1;
                    } else if self.viziwiz.steps_count() >= n {
                        let msg = self.viziwiz.steps_stop_now().to_string();
                        eprintln!("steps-drill: {msg}");
                        self.sd_phase = 2;
                    }
                }
                2 if !self.viziwiz.steps_recording() => {
                    self.viziwiz.steps_save_now();
                    self.sd_phase = 3;
                }
                3 if !self.viziwiz.steps_saving() => {
                    let msg = self.viziwiz.status_text().to_string();
                    eprintln!("steps-drill: {msg}");
                    std::process::exit(if msg.starts_with("guide:") && msg.contains('→') {
                        0
                    } else {
                        1
                    });
                }
                _ => {}
            }
            if self.sd_frames > 1200 {
                eprintln!(
                    "steps-drill: TIMEOUT in phase {} · status: {}",
                    self.sd_phase,
                    self.viziwiz.status_text()
                );
                std::process::exit(1);
            }
            ctx.request_repaint();
        }

        // `--video-drill <secs>`: fire the REAL Record handler (C3 —
        // format pinned by `--video-format`, audio by `--video-audio`), stop
        // after the window, exit on the recorder's own reported status. Since
        // D0.1a "saved" means the engine VERIFIED the file, and the drill then
        // fails if the video timeline strays past one frame from the clock.
        if let Some(secs) = self.video_drill {
            self.video_frames += 1;
            if self.video_frames == 30 {
                let format = self.video_format.clone();
                let audio = self.video_audio.clone();
                let msg = self
                    .viziwiz
                    .video_start_now(format.as_deref(), audio.as_deref())
                    .to_string();
                eprintln!("video-drill: {msg}");
                if !msg.starts_with("recording") {
                    std::process::exit(1);
                }
                self.video_started = Some(std::time::Instant::now());
            }
            if let Some(t0) = self.video_started {
                if self.viziwiz.video_active() && t0.elapsed().as_secs() >= u64::from(secs) {
                    self.viziwiz.video_stop_now();
                }
                if !self.viziwiz.video_active() {
                    let msg = self.viziwiz.status_text().to_string();
                    eprintln!("video-drill: {msg}");
                    if !msg.starts_with("saved") {
                        std::process::exit(1);
                    }
                    std::process::exit(video_drill_sync(self.viziwiz.last_video()));
                }
                if t0.elapsed().as_secs() > u64::from(secs) + 60 {
                    eprintln!(
                        "video-drill: TIMEOUT · status: {}",
                        self.viziwiz.status_text()
                    );
                    std::process::exit(1);
                }
            }
            ctx.request_repaint();
        }

        // `--session-drill <secs>`: the S1 drill — the real session
        // handler, two real route hops (the shell PUBLISHES RouteChanged;
        // the recorder only ever observes), stop after the window, exit
        // on the recorder's own status verdict.
        if let Some(secs) = self.session_drill {
            self.drill_frames += 1;
            match self.drill_frames {
                30 => {
                    let msg = self.viziwiz.session_start_now().to_string();
                    eprintln!("session-drill: {msg}");
                    if !msg.starts_with("session recording") {
                        std::process::exit(1);
                    }
                    self.drill_started = Some(std::time::Instant::now());
                }
                60 => self.shell.navigate(Route {
                    hub: dpl_hub_workbench::HUB,
                    sub: dpl_hub_workbench::LIBRARY,
                }),
                90 => self.shell.navigate(Route {
                    hub: dpl_hub_present::HUB,
                    sub: dpl_hub_present::SHOWS,
                }),
                _ => {}
            }
            if let Some(t0) = self.drill_started {
                if self.viziwiz.session_active() && t0.elapsed().as_secs() >= u64::from(secs) {
                    self.viziwiz.session_stop_now();
                }
                if !self.viziwiz.session_active() {
                    let msg = self.viziwiz.status_text().to_string();
                    eprintln!("session-drill: {msg}");
                    std::process::exit(if msg.starts_with("session saved") {
                        0
                    } else {
                        1
                    });
                }
            }
            ctx.request_repaint();
        }

        if let Some(tap) = &mut self.ledger {
            tap.drain();
        }

        self.screenshot_harness(&ctx);

        #[cfg(feature = "eguipilotai-devtools")]
        self.publish_coach_signals();

        #[cfg(feature = "eguipilotai-devtools")]
        if let Some(runtime) = &self.pilot_runtime {
            let mut runtime = runtime
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            runtime.pump();
            let runtime_active = !runtime.is_stopped();
            drop(runtime);
            self.chat.consume_pilot_close_requests(&ctx);
            if runtime_active {
                // A private native automation session owns a root-frame
                // heartbeat. Deferred child viewports can otherwise finish a
                // one-tick action after eframe has coalesced the parent wake.
                // This path cannot exist in production builds.
                ctx.request_repaint_after(std::time::Duration::from_millis(1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{catalog_activation, catalog_registrations, with_local_history};
    use dpl_ai_core::activation::ActivationState;
    use dpl_ai_core::capability::Capability;
    use dpl_ai_core::registration::ProviderRegistration;
    use dpl_chat_store::{HistoryCatalog, HistoryLimits, JsonlHistorySource};

    #[test]
    fn chrome_choices_retry_a_failed_save_when_storage_returns() {
        use super::ChromeChoices;
        // Other app tests initialize the process-wide library handle. This
        // disk retry test needs its own process so their startup pages cannot
        // replace its storage authority halfway through the two saves.
        if super::test_isolation::chrome_retry_in_child() {
            return;
        }
        let dir = std::env::temp_dir().join(format!(
            "dpl-chrome-reconnect-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let picks = || ChromeChoices {
            surfaces: [("shell".to_owned(), "orchid-haze".to_owned())].into(),
        };
        let mut saved = ChromeChoices::default();
        assert!(saved.save_changed(picks(), &dir).is_err());
        assert!(
            saved.surfaces.is_empty(),
            "failed writes must remain pending"
        );
        assert!(!dir.exists(), "a refused save must not create a stand-in");

        std::fs::create_dir(&dir).unwrap();
        saved.save_changed(picks(), &dir).unwrap();
        assert_eq!(ChromeChoices::load(&dir).surfaces, picks().surfaces);
        assert_eq!(saved.surfaces, picks().surfaces);
    }

    /// A catalog holding a Claude source and nothing else. The root is this
    /// crate's own directory: `has_source` keys on the DECODER's provider id,
    /// never on what the root contains, so no transcript fixture is needed
    /// and the test cannot depend on the operator's real machine.
    fn claude_catalog() -> HistoryCatalog {
        let mut catalog = HistoryCatalog::default();
        let source = JsonlHistorySource::open(
            env!("CARGO_MANIFEST_DIR"),
            dpl_ai_claude::ClaudeHistoryDecoder,
            HistoryLimits::default(),
        )
        .expect("this crate's own directory is a readable root");
        catalog.register(source).expect("the catalog is empty");
        catalog
    }

    fn catalog_manifest(
        id: dpl_ai_core::provider::ProviderId,
    ) -> dpl_ai_core::provider::ProviderManifest {
        dpl_ai_core::catalog::manifest(id).expect("the catalog has DevPULSE's own AIs")
    }

    #[test]
    fn every_catalog_ai_registers_once_in_catalog_order() {
        let registrations = catalog_registrations(
            &[
                (
                    "codex",
                    dpl_ai_core::activation::ActivationState::Ready,
                    true,
                ),
                (
                    "grok",
                    dpl_ai_core::activation::ActivationState::Verifying,
                    false,
                ),
            ],
            &dpl_chat_store::HistoryCatalog::default(),
        );
        let catalog = dpl_ai_core::catalog::catalog();
        assert_eq!(registrations.len(), catalog.entries.len());
        for (registration, entry) in registrations.iter().zip(&catalog.entries) {
            assert_eq!(registration.manifest.descriptor.id, entry.id());
        }
        assert_eq!(
            registrations[0].activation,
            dpl_ai_core::activation::ActivationState::Ready,
            "Codex carries its adapter's live activation"
        );
        assert!(registrations[0].has_capability(Capability::SubscriptionAuth));
        // ChatRuntime refuses duplicate ids, so the whole catalog must load.
        dpl_chat_runtime::ChatRuntime::try_from_registrations(registrations)
            .expect("every catalog AI registers");
    }

    #[test]
    fn every_catalog_adapter_is_one_this_app_drives() {
        for entry in &dpl_ai_core::catalog::catalog().entries {
            if let Some(adapter) = entry.adapter {
                assert!(
                    ["codex", "grok"].contains(&adapter),
                    "{} names adapter {adapter}, which the app does not drive",
                    entry.id()
                );
            }
        }
    }

    #[test]
    fn an_ai_the_catalog_cannot_check_says_so_and_offers_its_page() {
        use dpl_ai_core::activation::{ActivationState, RecoveryActionKind};
        let catalog = dpl_ai_core::catalog::catalog();
        let goose = catalog
            .get(dpl_ai_core::provider::ProviderId("goose"))
            .expect("goose is in the ACP registry");
        let ActivationState::NotInstalled { reason, recovery } =
            catalog_activation(goose).expect("an AI without a sign-in check")
        else {
            panic!("an unchecked agent is not installed as far as DevPULSE knows");
        };
        assert!(reason.contains("can't check"), "{reason}");
        assert_eq!(recovery[0].kind, RecoveryActionKind::InstallInstructions);
        let claude = catalog.get(dpl_ai_claude::PROVIDER).expect("claude");
        assert!(
            catalog_activation(claude).is_none(),
            "Claude's own sign-in check answers for it"
        );
    }

    #[test]
    fn local_transcripts_activate_a_planned_provider() {
        let registration = with_local_history(
            ProviderRegistration::planned(catalog_manifest(dpl_ai_claude::PROVIDER)),
            &claude_catalog(),
        );
        assert!(
            registration.activation.is_activated(),
            "transcripts on disk are a real capability, so the provider is activated"
        );
        assert!(registration.has_capability(Capability::ReadSessions));
        assert!(registration.has_capability(Capability::PageHistory));
    }

    #[test]
    fn a_history_activated_provider_still_cannot_send() {
        let registration = with_local_history(
            ProviderRegistration::planned(catalog_manifest(dpl_ai_claude::PROVIDER)),
            &claude_catalog(),
        );
        assert!(
            !registration.can_send(),
            "reading a past transcript never implies a live turn transport"
        );
    }

    #[test]
    fn a_live_activation_is_never_downgraded_by_history() {
        let mut live = ProviderRegistration::planned(catalog_manifest(dpl_ai_claude::PROVIDER));
        live.activation = ActivationState::Ready;
        let registration = with_local_history(live, &claude_catalog());
        assert_eq!(registration.activation, ActivationState::Ready);
        assert!(registration.has_capability(Capability::ReadSessions));
    }

    #[test]
    fn a_provider_without_transcripts_is_untouched() {
        let registration = with_local_history(
            ProviderRegistration::planned(catalog_manifest(dpl_ai_gemini::PROVIDER)),
            &claude_catalog(),
        );
        assert!(!registration.activation.is_activated());
        assert!(!registration.has_capability(Capability::ReadSessions));
    }
}
