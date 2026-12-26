//! Workspace automation — the cargo-xtask pattern (no external task runner).
//!
//! `cargo green` runs THE gate, in order, stopping at the first red:
//!   1. fmt --check          (style is law, not opinion)
//!   2. clippy -D warnings   (all targets, whole workspace)
//!   3. test --workspace
//!   4. release build, then ASSERT the exe mtime advanced — a running
//!      instance silently masks a failed link; the mtime check is the
//!      stale-exe killer.
//!
//! `cargo xtask fix` = fmt + clippy --fix (the tidy loop).
//! `cargo xtask adopt-tool codex <codex.exe>` = prove the operator's official
//!   Codex (OpenAI's signature, its version, its protocol) and make it the
//!   central depot's Codex, by pointing `dptools-deps/sources.local.toml` at
//!   a copy beside the current one.
//! `cargo xtask vendor-schema codex <codex.exe>` = regenerate the Codex
//!   adapter's vendored protocol schema (and `VERSION`) from that build.
//! `cargo xtask update-tool-deps <release-root>` = bring an existing staged
//!   depot up to `sources.local.toml` in place (one tool at a time, verified,
//!   the replaced version deleted).
//! `cargo xtask dev [-- <app flags>]` = the dev run: the debug app and its
//!   helpers, the tool depot beside the debug exe, launched detached on the
//!   operator's library (R278).
//! `cargo xtask coverage` = the coverage audit alone, with the depth rules
//!   printed. It also runs inside `green`, where it REPORTS and never gates
//!   (pass 1) — the one phase that can see authored data nothing consumes.

mod ai;
mod backend;
mod baseline;
mod devtools;
mod forge;

mod drift;

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// Explicitly link an existing marked library; staging never adopts legacy data.
fn stage_roots(arguments: &[String]) -> Result<(), String> {
    let [program, library] = arguments else {
        return Err("usage: cargo xtask stage-roots <program-dir> <existing-library>".into());
    };
    // These are explicit CLI inputs, so relative paths mean the caller's
    // directory. Runtime library discovery never consults that directory.
    let program_path = std::path::absolute(program).map_err(|error| error.to_string())?;
    let library_path = std::path::absolute(library).map_err(|error| error.to_string())?;
    dpl_roots::stage_roots(&program_path, &library_path)?;
    println!("roots.toml staged beside the program in {program}; library {library}");
    Ok(())
}

/// ST1b's dry run (ruled 2026-10-26): what bringing in the old folders
/// would copy, and where, without writing anything. The copy itself happens
/// in the app, at its first start (`open-and-browse`, #386).
fn move_library(arguments: &[String]) -> Result<(), String> {
    const USAGE: &str = "usage: cargo xtask move-library --dry-run <source> [<library>]";
    let (flags, paths): (Vec<&String>, Vec<&String>) =
        arguments.iter().partition(|a| a.starts_with("--"));
    if flags.len() != 1 || flags[0] != "--dry-run" {
        return Err(format!(
            "{USAGE}\nThe copy itself happens in the app, at its first start on a computer with no library."
        ));
    }
    let absolute = |path: &String| std::path::absolute(path).map_err(|e| e.to_string());
    let (source, library) = match paths.as_slice() {
        [source] => (absolute(source)?, absolute(source)?.join("library")),
        [source, library] => (absolute(source)?, absolute(library)?),
        _ => return Err(USAGE.into()),
    };
    let plan = dpl_roots::plan_move(&source, &library)?;
    println!("move-library — dry run, nothing changes");
    println!("  from {}", plan.source.display());
    println!("  into {}", plan.library.display());
    for item in &plan.items {
        println!(
            "  {:<10} {:>7} files {:>14} bytes  →  {}",
            item.ring,
            item.files,
            item.bytes,
            item.to.display()
        );
    }
    println!(
        "{} files, {} bytes in all. The source is only read.",
        plan.files(),
        plan.bytes()
    );
    Ok(())
}

fn run(name: &str, args: &[&str]) -> Result<(), String> {
    let mut command = Command::new("cargo");
    command.args(args);
    run_command(name, &mut command)
}

fn run_command(name: &str, command: &mut Command) -> Result<(), String> {
    println!("── {name} ─────────────────────────────────");
    let status = command
        .status()
        .map_err(|e| format!("{name}: spawn failed: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name} FAILED ({status})"))
    }
}

/// The bundled `rust-lld.exe` on Windows (None elsewhere), checked to exist.
/// Which linker cargo uses is set ONCE, for every phase, by
/// `.cargo/config.toml` — this only proves the file is there.
fn bundled_lld() -> Result<Option<PathBuf>, String> {
    if !cfg!(windows) {
        return Ok(None);
    }

    let version = Command::new("rustc")
        .arg("-vV")
        .output()
        .map_err(|error| format!("test: could not inspect rustc host: {error}"))?;
    if !version.status.success() {
        return Err(format!("test: rustc -vV failed ({})", version.status));
    }
    let version = String::from_utf8(version.stdout)
        .map_err(|error| format!("test: rustc host output was not UTF-8: {error}"))?;
    let host = version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .ok_or_else(|| "test: rustc host triple was not reported".to_owned())?;

    let sysroot = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .map_err(|error| format!("test: could not inspect rustc sysroot: {error}"))?;
    if !sysroot.status.success() {
        return Err(format!(
            "test: rustc --print sysroot failed ({})",
            sysroot.status
        ));
    }
    let sysroot = String::from_utf8(sysroot.stdout)
        .map_err(|error| format!("test: rustc sysroot output was not UTF-8: {error}"))?;
    let linker = Path::new(sysroot.trim())
        .join("lib")
        .join("rustlib")
        .join(host)
        .join("bin")
        .join("rust-lld.exe");
    if !linker.is_file() {
        return Err(format!(
            "test: bundled Windows linker is missing: {}",
            linker.display()
        ));
    }
    Ok(Some(linker))
}

fn run_workspace_tests(backend: &backend::ForTests) -> Result<(), String> {
    let mut command = Command::new("cargo");
    command.args(["test", "--workspace"]);
    // The backend tests make scratch databases on this server (plan
    // `backend-postgres` §3.8). The address holds a password: it goes to the
    // child's environment, never to the screen. The carried tests run the
    // depot's own Postgres (§3.9).
    command.env("DPL_TEST_BACKEND", &backend.url);
    if let Some(bin) = &backend.postgres_bin {
        command.env("DPL_TEST_POSTGRES_BIN", bin);
    }
    command.env("CARGO_PROFILE_TEST_DEBUG", "0");
    // ST1 removes ambient repo discovery. Tests of default stores/UI need
    // an explicit private library, never an inherited operator location.
    let stamp = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| format!("test scratch timestamp: {error}"))?
        .as_nanos();
    let scratch = std::path::absolute(
        target_dir()
            .join("gate-tests")
            .join(format!("{}-{stamp}", std::process::id())),
    )
    .map_err(|error| format!("test scratch path: {error}"))?;
    command
        .env("CONTENT_ROOT", scratch.join("content"))
        .env("ASSETS_ROOT", scratch.join("assets"))
        .env("USERDATA_ROOT", scratch.join(".userdata"));

    // Windows links with the bundled rust-lld (it avoids MSVC's PDB record
    // exhaustion), set for EVERY phase by `.cargo/config.toml`. This phase
    // used to override it with the full sysroot path; cargo fingerprints the
    // linker, so wherever the dev and test profiles match (CI sets dev
    // debug=0) clippy and tests rebuilt each other's build scripts and
    // proc-macros — and everything above them — on every run (#293's
    // fingerprint log: `ConfigSettingsChanged`). Only check the file exists.
    if let Some(linker) = bundled_lld()? {
        println!(
            "test linker: rust-lld via .cargo/config.toml (bundled at {})",
            linker.display()
        );
    }

    run_command("test", &mut command)
}

fn exe_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Where cargo actually puts artifacts. NOT hardcoded `target/`: a shared
/// build cache, a CI image redirecting output to a fast volume, or a plain
/// `CARGO_TARGET_DIR` in the environment all move it — and the gate would
/// then build the exe successfully and declare it missing, which is exactly
/// what happened on a Linux clone 2026-07-30. `CARGO_TARGET_DIR` wins;
/// otherwise `cargo metadata` is authoritative (it also honours
/// `build.target-dir` from a config file, which the env var does not).
fn target_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).ok())
        .and_then(|meta| {
            meta["target_directory"]
                .as_str()
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty())
        })
        .unwrap_or_else(|| PathBuf::from("target"))
}

/// The release exe the gate asserts on, wherever cargo put it.
fn release_exe() -> PathBuf {
    target_dir()
        .join("release")
        .join(format!("devpulselabs{}", std::env::consts::EXE_SUFFIX))
}

/// THE LOCK AUDIT — `Cargo.lock` must already satisfy `Cargo.toml`.
///
/// Cargo silently re-resolves and REWRITES the lock on any ordinary build, so
/// a manifest change committed without its lock looks perfectly fine locally
/// and in CI. It cost three separate incidents in one week (#216, #219, and
/// egui 0.36 — which merged with the manifest demanding 0.36 and the lock
/// still pinning 0.35).
///
/// Intention did not fix it; a gate does. `--locked` refuses to update the
/// lock, so a manifest/lock mismatch FAILS here instead of being papered over
/// by the next build.
fn lock_audit() -> Result<(), String> {
    println!("── lock ──────────────────────────────────────");
    let output = Command::new("cargo")
        .args(["metadata", "--locked", "--format-version", "1"])
        .stdout(Stdio::null())
        .output()
        .map_err(|error| format!("lock: spawn failed: {error}"))?;
    if output.status.success() {
        println!("  Cargo.lock satisfies Cargo.toml");
        return Ok(());
    }
    Err(format!(
        "Cargo.lock does NOT satisfy Cargo.toml — a manifest change was \
         committed without its lock. Run `cargo metadata` (or any build) and \
         COMMIT the resulting Cargo.lock.\n{}",
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

fn green() -> Result<(), String> {
    run("fmt", &["fmt", "--all", "--", "--check"])?;
    lock_audit()?;
    docs_status()?;
    spawn_audit()?;
    structure_audit()?;
    contracts_audit()?;
    // Reports; does not gate (pass 1). See its doc comment for why a phase
    // that is red on arrival is worse than one that only tells the truth.
    coverage_audit(false)?;
    drift::drift(&[])?;
    run(
        "clippy",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    // The code behind the app's devtools feature is checked as well, or it
    // rots unseen (architecture.md §6). A check, not a build: a release
    // build with the feature on would replace the exe the operator runs.
    run(
        "devtools",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--features",
            "devpulselabs/eguipilotai-devtools",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    let backend = backend::for_tests()?;
    let tested = run_workspace_tests(&backend);
    backend.done();
    tested?;

    let exe = release_exe();
    let before = exe_mtime(&exe);
    // `cargo green` itself is the release-mode `xtask.exe` on Windows. A
    // workspace release build must not try to replace that running file.
    // xtask was already compiled successfully by `cargo green`; the final
    // artifact gate covers every shipped crate and binary.
    run(
        "release build",
        &["build", "--workspace", "--release", "--exclude", "xtask"],
    )?;
    let after = exe_mtime(&exe);
    match (before, after) {
        (_, None) => Err("release exe missing after build".into()),
        // Fresh-but-unchanged is fine ONLY when cargo declared it fresh —
        // which the successful status already covers; the check exists to
        // catch a masked link failure that leaves an OLD exe behind.
        (Some(b), Some(a)) if a < b => Err("release exe went BACKWARDS — locked/stale".into()),
        _ => {
            // LAST, because it needs the release helper the build just made —
            // and because a gate that never runs the real renderers proves
            // only that they compile.
            smoke_audit()?;
            println!("green ✔ exe: {}", exe.display());
            Ok(())
        }
    }
}

/// THE SMOKE PHASE — run the real subprocess renderers and look at what they
/// actually produced.
///
/// **Why this exists.** ADR-009 makes ffmpeg, aerender, ThorVG and the AI
/// providers all subprocesses, and tests must stay hermetic to run in CI. That
/// left the entire ADR-009 surface with NO coverage: unit tests reach the pure
/// functions, drills reach the UI over authored fixtures, and nothing ever ran
/// a real helper and checked real output. Three failures shipped through that
/// gap and none of them returned a non-zero exit code:
///
/// - `dpl-lottie-render export` emitted ZERO frames — frame 0 always failed;
/// - Lottie TEXT rendered a fully blank frame, because no font was ever loaded;
/// - `CodexAppServerRuntime::from_parts` had no callers at all.
///
/// So every assertion here is on the ARTIFACT — opaque pixel counts, frame
/// counts — never on process success. An exit code is what lied all three
/// times.
///
/// Hermetic by construction: in-repo fixtures, in-repo fonts, an in-repo
/// helper, no network and no login. Provider smoke (a real Codex turn) needs
/// the operator's credentials and therefore stays a local example, not a gate.
fn smoke_audit() -> Result<(), String> {
    println!("── smoke: real renderers, real pixels ────────");
    let helper = target_dir()
        .join("release")
        .join(format!("dpl-lottie-render{}", std::env::consts::EXE_SUFFIX));
    if !helper.is_file() {
        return Err(format!(
            "smoke: {} is missing — the release build must produce it",
            helper.display()
        ));
    }
    let scratch = target_dir().join("smoke");
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).map_err(|e| format!("smoke scratch: {e}"))?;
    let fonts = Path::new("crates/coldlight/assets/fonts");

    // 1. A SHAPE at t=0. Frame 0 is the case that used to be fatal, so it is
    //    the case the gate pins.
    let shape_png = scratch.join("shape-t0.png");
    render_frame(
        &helper,
        "tests/fixtures/lottie/shape.json",
        256,
        0.0,
        &shape_png,
        None,
    )?;
    let painted = opaque_pixels(&shape_png)?;
    if painted < 1_000 {
        return Err(format!(
            "smoke: the shape fixture rendered {painted} opaque pixels at t=0 — \
             a blank or near-blank frame, which is what a broken renderer looks \
             like at exit code 0"
        ));
    }
    println!("  shape  t=0     {painted:>7} opaque px");

    // 2. TEXT, which needs a font registered. This is the regression guard for
    //    the blank-text bug: without `--fonts` this frame is EMPTY and the
    //    process still succeeds.
    let text_png = scratch.join("text.png");
    render_frame(
        &helper,
        "tests/fixtures/lottie/text.json",
        512,
        0.5,
        &text_png,
        Some(fonts),
    )?;
    let lettered = opaque_pixels(&text_png)?;
    if lettered < 1_000 {
        return Err(format!(
            "smoke: the text fixture rendered {lettered} opaque pixels — text is \
             not drawing. ThorVG renders NOTHING for a font family it was never \
             given, and it does not error."
        ));
    }
    println!("  text   t=0.5   {lettered:>7} opaque px");

    // 3. EXPORT a whole sequence. This is the path that produced no files at
    //    all, so the gate counts them.
    let seq = scratch.join("seq");
    let out = Command::new(&helper)
        .args([
            "export",
            "tests/fixtures/lottie/shape.json",
            "128",
            "128",
            "30",
        ])
        .arg(&seq)
        .output()
        .map_err(|e| format!("smoke: spawn export: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "smoke: export failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let frames = std::fs::read_dir(&seq)
        .map_err(|e| format!("smoke: read export dir: {e}"))?
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("png"))
        .count();
    // The fixture is 60 frames at 30fps; exporting at 30fps must yield 60.
    if frames != 60 {
        return Err(format!(
            "smoke: export wrote {frames} frames, expected 60 — this path once \
             wrote ZERO while exiting 0"
        ));
    }
    println!("  export         {frames:>7} frames");
    let _ = std::fs::remove_dir_all(&scratch);
    Ok(())
}

/// Render one frame through the real helper.
fn render_frame(
    helper: &Path,
    lottie: &str,
    size: u32,
    t: f32,
    out: &Path,
    fonts: Option<&Path>,
) -> Result<(), String> {
    let mut command = Command::new(helper);
    command
        .arg("frame")
        .arg(lottie)
        .arg(size.to_string())
        .arg(size.to_string())
        .arg(t.to_string())
        .arg(out);
    if let Some(dir) = fonts {
        command.arg("--fonts").arg(dir);
    }
    let output = command
        .output()
        .map_err(|e| format!("smoke: spawn {lottie}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "smoke: {lottie} at t={t} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

/// Count pixels that are not fully transparent.
///
/// The measure that matters: a renderer that draws nothing still writes a
/// valid, correctly-sized PNG and exits 0. Only the alpha channel tells the
/// truth.
fn opaque_pixels(png: &Path) -> Result<usize, String> {
    let image = image::open(png).map_err(|e| format!("smoke: decode {}: {e}", png.display()))?;
    Ok(image
        .to_rgba8()
        .pixels()
        .filter(|pixel| pixel.0[3] > 0)
        .count())
}

fn docs_status() -> Result<(), String> {
    let path = Path::new("docs/eguipilotai-playwright-review.md");
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut in_matrix = false;
    let mut checked = 0usize;
    for (index, line) in text.lines().enumerate() {
        if line == "## Capability matrix" {
            in_matrix = true;
            continue;
        }
        if in_matrix && line.starts_with("## ") {
            break;
        }
        if !in_matrix || !line.starts_with('|') || line.starts_with("|---") {
            continue;
        }
        let columns: Vec<_> = line.split('|').map(str::trim).collect();
        if columns.get(1) == Some(&"Playwright contract") {
            continue;
        }
        let status = columns.get(3).copied().unwrap_or_default();
        if status == "Core"
            || status == "Partial"
            || status == "Missing"
            || status.starts_with("Ready")
        {
            let evidence = columns.get(5).copied().unwrap_or_default();
            if !["test:`", "slice:`", "issue:`"]
                .iter()
                .any(|marker| evidence.contains(marker))
            {
                return Err(format!(
                    "{}:{} status `{status}` needs test:, slice:, or issue: evidence",
                    path.display(),
                    index + 1
                ));
            }
            checked += 1;
        }
    }
    if checked == 0 {
        return Err(format!(
            "{}: capability matrix was not found or contained no checked statuses",
            path.display()
        ));
    }
    println!("docs status: {checked} evidence-backed capability rows");
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DependencySources {
    schema: u32,
    dependency: Vec<DependencySource>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DependencySource {
    id: String,
    family: dpl_tools_deps::DependencyFamily,
    version: String,
    target: String,
    source: PathBuf,
    entrypoint: Option<PathBuf>,
}

/// This machine's tool sources for the current target, validated: one per
/// tool, absolute, a file or an entrypointed tree, and the required tools
/// present. Shared by `stage-tool-deps` (a new bundle) and
/// `update-tool-deps` (an existing one, in place).
fn read_tool_sources(sources_path: &Path) -> Result<Vec<DependencySource>, String> {
    let sources_text = fs::read_to_string(sources_path)
        .map_err(|error| format!("{}: {error}", sources_path.display()))?;
    let sources: DependencySources = toml::from_str(&sources_text)
        .map_err(|error| format!("{}: {error}", sources_path.display()))?;
    if sources.schema != 1 {
        return Err(format!(
            "{}: source schema {} is unsupported",
            sources_path.display(),
            sources.schema
        ));
    }

    let target = dpl_tools_deps::current_target();
    let selected = sources
        .dependency
        .into_iter()
        .filter(|dependency| dependency.target == target)
        .collect::<Vec<_>>();
    if selected.is_empty() {
        return Err(format!(
            "{} has no dependencies for {target}",
            sources_path.display()
        ));
    }
    let mut ids = HashSet::with_capacity(selected.len());
    for source in &selected {
        validate_source_segment("id", &source.id)?;
        validate_source_segment("version", &source.version)?;
        let expected = dependency_id(&source.id)
            .ok_or_else(|| format!("unsupported DevPULSE tool `{}`", source.id))?;
        if source.family != expected.family() {
            return Err(format!(
                "{} registers `{}` as {:?}; expected {:?}",
                sources_path.display(),
                source.id,
                source.family,
                expected.family()
            ));
        }
        if !ids.insert(source.id.as_str()) {
            return Err(format!(
                "{} registers `{}` more than once for {target}",
                sources_path.display(),
                source.id
            ));
        }
        if !source.source.is_absolute() {
            return Err(format!(
                "{} source for `{}` must be absolute",
                sources_path.display(),
                source.id
            ));
        }
        match (
            source.source.is_file(),
            source.source.is_dir(),
            source.entrypoint.as_deref(),
        ) {
            (true, false, None) => {}
            // A directory source is a TREE (chromium's whole browser,
            // poppler's exe-plus-DLLs); the entrypoint names the executable
            // within it. Any family may ship a tree — the resolver's tree
            // digest is family-agnostic.
            (false, true, Some(entrypoint)) => {
                validate_source_relative_path("entrypoint", entrypoint)?;
                if !source.source.join(entrypoint).is_file() {
                    return Err(format!(
                        "{} entrypoint for `{}` is not a file",
                        source.source.join(entrypoint).display(),
                        source.id
                    ));
                }
            }
            (false, true, None) => {
                return Err(format!(
                    "{} directory source for `{}` requires an entrypoint",
                    source.source.display(),
                    source.id
                ));
            }
            _ => {
                return Err(format!(
                    "{} source for `{}` is not a file or directory",
                    source.source.display(),
                    source.id
                ));
            }
        }
    }
    for required in ["codex", "grok", "chromium", "ffmpeg"] {
        if !ids.contains(required) {
            return Err(format!(
                "{} is missing required `{required}` for {target}",
                sources_path.display()
            ));
        }
    }

    Ok(selected)
}

/// `cargo xtask vendor-schema codex <codex.exe>`: move the adapter's pinned
/// schema to that build. Bump `MINIMUM_VERSION` and `PINNED_CLI_VERSION` to
/// match; the census tests say what else moved.
fn vendor_schema(arguments: &[String]) -> Result<(), String> {
    let [tool, executable] = arguments else {
        return Err(
            "vendor-schema requires a tool and its executable: vendor-schema codex <codex.exe>"
                .to_owned(),
        );
    };
    if tool != "codex" {
        return Err(format!("`{tool}` has no vendored schema"));
    }
    let schema_dir = workspace_root().join("crates/ai/providers/codex/schema");
    let version = dpl_ai_codex::adoption::vendor_schema(Path::new(executable), &schema_dir)?;
    println!(
        "vendored the Codex {version} schema into {}; update MINIMUM_VERSION and PINNED_CLI_VERSION to {version}, then run the codex tests",
        schema_dir.display()
    );
    Ok(())
}

/// `cargo xtask adopt-tool <codex|grok> <executable>`.
///
/// The candidate is proven by its adapter, with the same checks the app runs
/// before an in-app "Update" (the vendor's signature, a qualified version,
/// the protocol this adapter speaks), and copied into the central artifacts
/// store beside the build `sources.local.toml` names today. Codex ships its
/// whole signed folder; Grok is one executable. The old artifact stays: that
/// store is outside the repo and is the operator's. Staged depots follow
/// with `update-tool-deps`.
fn adopt_tool(arguments: &[String]) -> Result<(), String> {
    let [tool, executable] = arguments else {
        return Err(
            "adopt-tool requires a tool and its executable: adopt-tool <codex|grok> <executable>"
                .to_owned(),
        );
    };
    let executable = Path::new(executable);
    let signature = dpl_ai_host::signature::authenticode;
    // (version, the files to copy, the executable's name, whether the
    // sources entry names a folder with an entrypoint or the file itself)
    let (version, files, entrypoint, folder_entry) = match tool.as_str() {
        "codex" => {
            let verified = dpl_ai_codex::adoption::verify(
                executable,
                &dpl_ai_codex::adoption::SystemInspector { signature },
            )
            .map_err(|error| error.to_string())?;
            println!(
                "verified Codex {}: every file signed by OpenAI, the protocol intact",
                verified.version
            );
            let files = fs::read_dir(&verified.folder)
                .map_err(|error| format!("{}: {error}", verified.folder.display()))?
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.is_file())
                .collect::<Vec<_>>();
            (
                verified.version.to_string(),
                files,
                verified.entrypoint,
                true,
            )
        }
        "grok" => {
            let verified = dpl_ai_grok::adoption::verify(
                executable,
                &dpl_ai_grok::adoption::SystemInspector { signature },
            )
            .map_err(|error| error.to_string())?;
            println!(
                "verified Grok Build {}: signed by xAI, ACP protocol 1",
                verified.version
            );
            (
                verified.version.to_string(),
                vec![verified.executable],
                PathBuf::from(format!("grok{}", std::env::consts::EXE_SUFFIX)),
                false,
            )
        }
        other => return Err(format!("`{other}` cannot be adopted; codex and grok can")),
    };

    let sources_path = Path::new("dptools-deps/sources.local.toml");
    let current = read_tool_sources(sources_path)?
        .into_iter()
        .find(|source| source.id == *tool)
        .ok_or_else(|| format!("{} names no {tool}", sources_path.display()))?;
    let current_version_folder = if current.source.is_dir() {
        current.source.clone()
    } else {
        current
            .source
            .parent()
            .ok_or_else(|| format!("{} has no folder", current.source.display()))?
            .to_path_buf()
    };
    let store = current_version_folder.parent().ok_or_else(|| {
        format!(
            "{} has no artifacts folder above it",
            current_version_folder.display()
        )
    })?;
    let destination = store.join(&version);
    fs::create_dir_all(&destination)
        .map_err(|error| format!("{}: {error}", destination.display()))?;
    for file in &files {
        // A single executable keeps the name the depot gives it.
        let name = if folder_entry {
            file.file_name()
                .map(PathBuf::from)
                .ok_or_else(|| format!("{} has no name", file.display()))?
        } else {
            entrypoint.clone()
        };
        let target = destination.join(name);
        fs::copy(file, &target)
            .map_err(|error| format!("copy {} -> {}: {error}", file.display(), target.display()))?;
    }
    let source = if folder_entry {
        destination.clone()
    } else {
        destination.join(&entrypoint)
    };
    let text = fs::read_to_string(sources_path)
        .map_err(|error| format!("{}: {error}", sources_path.display()))?;
    let rewritten = rewrite_source_entry(
        &text,
        &SourceEntry {
            id: tool,
            target: dpl_tools_deps::current_target(),
            version: &version,
            source: &source,
            entrypoint: folder_entry.then_some(entrypoint.as_path()),
        },
    )?;
    fs::write(sources_path, rewritten)
        .map_err(|error| format!("{}: {error}", sources_path.display()))?;
    println!(
        "{} now names {tool} {version} at {}",
        sources_path.display(),
        source.display()
    );
    println!("next: cargo xtask update-tool-deps target/debug (and target/release)");
    Ok(())
}

/// The values one `[[dependency]]` block is rewritten to.
struct SourceEntry<'a> {
    id: &'a str,
    target: &'a str,
    version: &'a str,
    source: &'a Path,
    /// `None` when the source is the executable itself.
    entrypoint: Option<&'a Path>,
}

/// Rewrite one `[[dependency]]` block of a sources TOML in place, keeping
/// every comment and every other block exactly as written.
fn rewrite_source_entry(text: &str, entry: &SourceEntry<'_>) -> Result<String, String> {
    let quoted = |key: &str, value: &str| format!("{key} = \"{value}\"");
    let mut blocks: Vec<String> = text.split("[[dependency]]").map(str::to_owned).collect();
    let position = blocks
        .iter()
        .skip(1)
        .position(|block| {
            block
                .lines()
                .any(|line| line.trim() == quoted("id", entry.id))
                && block
                    .lines()
                    .any(|line| line.trim() == quoted("target", entry.target))
        })
        .map(|index| index + 1)
        .ok_or_else(|| format!("no [[dependency]] for {} on {}", entry.id, entry.target))?;
    let source_text = entry.source.to_string_lossy().replace('\\', "/");
    let block = &blocks[position];
    let mut lines: Vec<String> = Vec::new();
    for line in block.lines() {
        match line.split('=').next().unwrap_or_default().trim() {
            "version" => lines.push(quoted("version", entry.version)),
            "source" => lines.push(quoted("source", &source_text)),
            "entrypoint" => {}
            _ => lines.push(line.to_owned()),
        }
    }
    let at = lines
        .iter()
        .rposition(|line| line.trim_start().starts_with("source ="))
        .ok_or_else(|| format!("the {} entry has no source line", entry.id))?;
    if let Some(entrypoint) = entry.entrypoint {
        let entrypoint_text = entrypoint.to_string_lossy().replace('\\', "/");
        lines.insert(at + 1, quoted("entrypoint", &entrypoint_text));
    }
    let mut rebuilt = lines.join("\n");
    if block.ends_with('\n') {
        rebuilt.push('\n');
    }
    blocks[position] = rebuilt;
    Ok(blocks.join("[[dependency]]"))
}

/// `cargo xtask update-tool-deps <release-root>`: bring an EXISTING staged
/// depot up to `sources.local.toml`, one tool at a time, through the same
/// verified in-place install the app uses for "Update".
fn update_tool_dependencies(arguments: &[String]) -> Result<(), String> {
    let release_root = arguments
        .first()
        .ok_or_else(|| "update-tool-deps requires an existing release root".to_owned())?;
    let tools_root = Path::new(release_root).join(dpl_tools_deps::TOOLS_DIRECTORY);
    let staged = dpl_tools_deps::Resolver::from_tools_root(&tools_root)
        .map_err(|error| {
            format!(
                "{} is not a staged depot ({error}); stage it with stage-tool-deps",
                tools_root.display()
            )
        })?
        .manifest()
        .clone();
    let sources = read_tool_sources(Path::new("dptools-deps/sources.local.toml"))?;
    for source in &sources {
        let current = staged
            .dependencies
            .iter()
            .find(|dependency| dependency.id == source.id)
            .map(|dependency| dependency.version.clone());
        if current.as_deref() == Some(source.version.as_str()) {
            println!("{} {} is current", source.id, source.version);
            continue;
        }
        let id = dependency_id(&source.id)
            .ok_or_else(|| format!("unsupported DevPULSE tool `{}`", source.id))?;
        let installed = dpl_tools_deps::install_tool(
            &tools_root,
            &dpl_tools_deps::ToolSource {
                id,
                version: &source.version,
                path: &source.source,
                entrypoint: source.entrypoint.as_deref(),
            },
        )?;
        verify_staged_version(
            &source.id,
            &source.version,
            &tools_root.join(&installed.entry.path),
        )?;
        println!(
            "updated {} {} -> {}",
            source.id,
            installed.replaced.as_deref().unwrap_or("(none)"),
            source.version
        );
        if let Some(folder) = installed.left_behind {
            println!(
                "note: {} is still in use and stays until the next update",
                folder.display()
            );
        }
    }
    let resolver = dpl_tools_deps::Resolver::from_tools_root(&tools_root)
        .map_err(|error| format!("updated depot rejected: {error}"))?;
    for dependency in &resolver.manifest().dependencies {
        let id = dependency_id(&dependency.id)
            .ok_or_else(|| format!("staged unknown tool `{}`", dependency.id))?;
        resolver
            .resolve(id)
            .map_err(|error| format!("`{id}` rejected: {error}"))?;
    }
    println!(
        "DevPULSE tool depot verified - root: {}",
        tools_root.display()
    );
    Ok(())
}

fn stage_tool_dependencies(arguments: &[String]) -> Result<(), String> {
    let release_root = arguments.first().ok_or_else(|| {
        "stage-tool-deps requires a new release root; optional second argument is the source TOML"
            .to_owned()
    })?;
    let release_root = Path::new(release_root);
    let sources_path = arguments
        .get(1)
        .map_or_else(|| Path::new("dptools-deps/sources.local.toml"), Path::new);
    if release_root.join(dpl_tools_deps::TOOLS_DIRECTORY).exists() {
        return Err(format!(
            "{} already contains dptools-deps; choose a new release root",
            release_root.display()
        ));
    }

    let selected = read_tool_sources(sources_path)?;
    let target = dpl_tools_deps::current_target();

    let tools_root = release_root.join(dpl_tools_deps::TOOLS_DIRECTORY);
    fs::create_dir_all(&tools_root)
        .map_err(|error| format!("{}: {error}", tools_root.display()))?;
    let mut dependencies = Vec::with_capacity(selected.len());
    for source in selected {
        let id = dependency_id(&source.id)
            .ok_or_else(|| format!("unsupported DevPULSE tool `{}`", source.id))?;
        // The same placement an in-place update uses (`install_tool`), so a
        // staged bundle and an updated one cannot be built two ways.
        let entry = dpl_tools_deps::place_tool(
            &tools_root,
            &dpl_tools_deps::ToolSource {
                id,
                version: &source.version,
                path: &source.source,
                entrypoint: source.entrypoint.as_deref(),
            },
        )?;
        let destination = tools_root.join(&entry.path);
        verify_staged_version(&source.id, &source.version, &destination)?;
        println!(
            "staged {} {} -> {}",
            source.id,
            source.version,
            destination.display()
        );
        dependencies.push(entry);
    }
    dependencies.sort_by(|left, right| left.id.cmp(&right.id));
    let manifest = dpl_tools_deps::Manifest {
        schema: dpl_tools_deps::MANIFEST_SCHEMA,
        target: target.to_owned(),
        dependencies,
    };
    dpl_tools_deps::write_manifest(&tools_root, &manifest)?;

    let resolver = dpl_tools_deps::Resolver::from_release_root(release_root)
        .map_err(|error| format!("staged bundle rejected: {error}"))?;
    // Re-resolve EVERY staged id through the production resolver — the
    // bundle is verified as it will actually be consumed, optional tools
    // (pdftoppm) included when present.
    let staged: Vec<dpl_tools_deps::DependencyId> = resolver
        .manifest()
        .dependencies
        .iter()
        .map(|dependency| {
            dependency_id(&dependency.id)
                .ok_or_else(|| format!("staged unknown tool `{}`", dependency.id))
        })
        .collect::<Result<_, _>>()?;
    for id in staged {
        resolver
            .resolve(id)
            .map_err(|error| format!("staged `{id}` rejected: {error}"))?;
    }
    println!(
        "DevPULSE tool depot verified - target: {target} root: {}",
        tools_root.display()
    );
    Ok(())
}

/// THE DEV RUN — `cargo xtask dev [-- <app flags>]` (R278:
/// "proper dev practices running it while we dev").
///
/// Builds the debug app with the helpers it spawns, makes sure the tool depot
/// sits beside the debug exe (D0.1b: every helper resolves beside the exe),
/// then launches the app DETACHED and exits. Detached, and this process gone
/// at once, because another project's `xtask run-dev` reaper runs
/// `taskkill /F /T` on every `xtask.exe`: an app held as a live child of this
/// one would die with it.
///
/// It names no library (M8): the app opens the one this computer has
/// registered, like the release exe. A drill's `--content-root` still wins.
fn dev(arguments: &[String]) -> Result<(), String> {
    let app_args = dev_app_args(arguments);
    run(
        "dev build",
        &[
            "build",
            "-p",
            "devpulselabs",
            "-p",
            "dpl-lottie-render",
            "-p",
            "dpl-coach-overlay",
            "--features",
            "devpulselabs/eguipilotai-devtools",
        ],
    )?;

    let debug = target_dir().join("debug");
    if debug.join(dpl_tools_deps::TOOLS_DIRECTORY).exists() {
        println!(
            "depot: {} is staged (the app SHA-verifies each tool when it resolves it)",
            debug.join(dpl_tools_deps::TOOLS_DIRECTORY).display()
        );
    } else {
        println!("depot: staging into {} (first dev run)", debug.display());
        stage_tool_dependencies(&[debug.to_string_lossy().into_owned()])?;
    }

    let exe = debug.join(format!("devpulselabs{}", std::env::consts::EXE_SUFFIX));
    let log_path = debug.join("dev-run.log");
    let log = fs::File::create(&log_path)
        .map_err(|error| format!("dev: {}: {error}", log_path.display()))?;
    let log_err = log
        .try_clone()
        .map_err(|error| format!("dev: {}: {error}", log_path.display()))?;
    let mut command = Command::new(&exe);
    command
        .args(&app_args)
        .current_dir(workspace_root())
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(log_err);
    // spawn-audit: exempt(dev run — DETACHED_PROCESS gives the debug console
    // app no console window at all, and outlives this xtask.exe)
    detach(&mut command);
    let child = command
        .spawn()
        .map_err(|error| format!("dev: could not start {}: {error}", exe.display()))?;
    // The library the debug exe opens, read the way the app reads it.
    let program = dpl_roots::project_of_build(&debug).unwrap_or(debug);
    let registered = dpl_roots::library_for(&program).map(|layout| layout.library);
    println!(
        "dev run: pid {} · log {} · {}",
        child.id(),
        log_path.display(),
        dev_library_note(
            &app_args,
            std::env::var_os("CONTENT_ROOT").is_some(),
            &registered
        )
    );
    Ok(())
}

/// The app's arguments for a dev run: whatever followed `--`, as given.
fn dev_app_args(arguments: &[String]) -> Vec<String> {
    arguments
        .iter()
        .skip_while(|a| a.as_str() == "--")
        .cloned()
        .collect()
}

/// Plain words for which library the dev run opens: a drill's scratch root
/// when one is named, else the library this computer has registered.
fn dev_library_note(
    app_args: &[String],
    env_names_root: bool,
    registered: &Result<PathBuf, String>,
) -> String {
    let mut iter = app_args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--content-root" {
            if let Some(path) = iter.next() {
                return format!("scratch library {path}");
            }
        }
        if let Some(path) = arg.strip_prefix("--content-root=") {
            return format!("scratch library {path}");
        }
    }
    if env_names_root {
        return "scratch library from CONTENT_ROOT".to_owned();
    }
    match registered {
        Ok(library) => format!("library {}", library.display()),
        Err(reason) => {
            format!("no library open yet ({reason}): the app opens one itself, or says why")
        }
    }
}

/// The repo root: xtask lives at `crates/xtask`.
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Start the child in its own process group with no console, so it survives
/// this process and any reaper that kills `xtask.exe` trees.
#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

fn validate_source_segment(field: &str, value: &str) -> Result<(), String> {
    let valid = !value.is_empty()
        && value != "."
        && value != ".."
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-._+".contains(character));
    if valid {
        Ok(())
    } else {
        Err(format!(
            "DevPULSE tool {field} `{value}` is not a safe path segment"
        ))
    }
}

fn validate_source_relative_path(field: &str, value: &Path) -> Result<(), String> {
    let valid = !value.as_os_str().is_empty()
        && !value.is_absolute()
        && value
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)));
    if valid {
        Ok(())
    } else {
        Err(format!(
            "DevPULSE tool {field} `{}` is not a safe relative path",
            value.display()
        ))
    }
}

fn dependency_id(id: &str) -> Option<dpl_tools_deps::DependencyId> {
    match id {
        "codex" => Some(dpl_tools_deps::CODEX),
        "grok" => Some(dpl_tools_deps::GROK),
        "ffmpeg" => Some(dpl_tools_deps::FFMPEG),
        "chromium" => Some(dpl_tools_deps::CHROMIUM),
        "pdftoppm" => Some(dpl_tools_deps::PDFTOPPM),
        "postgres" => Some(dpl_tools_deps::POSTGRES),
        _ => None,
    }
}

fn verify_staged_version(id: &str, expected: &str, executable: &Path) -> Result<(), String> {
    #[cfg(windows)]
    if id == "chromium" {
        let actual = windows_file_version(executable)?;
        return (actual == expected).then_some(()).ok_or_else(|| {
            format!(
                "{} reports file version {actual}; expected {expected}",
                executable.display()
            )
        });
    }

    let version_argument = match id {
        "ffmpeg" => "-version",
        // Poppler's arg parser treats `--version` as an input file; `-v`
        // prints `pdftoppm version <x>` to stderr and exits 0.
        "pdftoppm" => "-v",
        _ => "--version",
    };
    let output = Command::new(executable)
        .arg(version_argument)
        .output()
        .map_err(|error| format!("{} version probe failed: {error}", executable.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} version probe failed ({})",
            executable.display(),
            output.status
        ));
    }
    let mut bounded = output.stdout;
    bounded.extend(output.stderr);
    bounded.truncate(4 * 1024);
    let bounded = String::from_utf8_lossy(&bounded);
    if !bounded.contains(expected) {
        return Err(format!(
            "{} did not report expected version {expected}",
            executable.display()
        ));
    }
    Ok(())
}

/// The QUIET-SPAWN audit (W8, docs/design/signal-doctrine.md sibling
/// law): any source file under crates/ that constructs a Command must
/// either import `dpl_proc::quiet` or carry an explicit
/// `// spawn-audit: exempt(<reason>)` marker — an unflagged subprocess
/// can pop a console window over the GUI app and CANNOT land silently.
fn spawn_audit() -> Result<(), String> {
    println!("── spawn audit ───────────────────────────────");
    let mut offenders = Vec::new();
    let mut stack = vec![PathBuf::from("crates")];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "target" {
                    stack.push(path);
                }
                continue;
            }
            if path.extension().and_then(|x| x.to_str()) != Some("rs") {
                continue;
            }
            let Ok(src) = fs::read_to_string(&path) else {
                continue;
            };
            if !src.contains("Command::new") {
                continue;
            }
            // `supervised::spawn`, `supervised::run` and `bounded_output`
            // apply `quiet` themselves (retired merge 11).
            // Inside `dpl-proc`, which defines `quiet`, it is `crate::quiet`.
            let in_proc = path.starts_with(Path::new("crates").join("proc"));
            let quiet = src.contains("dpl_proc::quiet")
                || src.contains("dpl_proc::supervised")
                || src.contains("dpl_proc::bounded_output")
                || src.contains("pub fn quiet")
                || (in_proc && src.contains("crate::quiet"));
            let exempt = src.contains("spawn-audit: exempt");
            if !quiet && !exempt {
                offenders.push(path.display().to_string());
            }
        }
    }
    if offenders.is_empty() {
        println!("spawn audit: every Command::new file is quiet or exempt");
        Ok(())
    } else {
        Err(format!(
            "spawn audit FAILED — files spawning without dpl_proc::quiet or an              explicit `// spawn-audit: exempt(<reason>)` marker:
  {}",
            offenders.join("
  ")
        ))
    }
}

/// LS3b2's episode move over a content root (ruled 2026-10-24, "Two PRs,
/// dry run first"): every show still in the template shape, its plan in
/// plain words. `--dry-run` only reads; without it, each show whose plan
/// has no refusals moves into the library (the app's own "Move it" does the
/// same, one show at a time).
fn upgrade_episodes(arguments: &[String]) -> Result<(), String> {
    let dry = arguments.iter().any(|a| a == "--dry-run");
    let root = arguments
        .iter()
        .find(|a| !a.starts_with("--"))
        .ok_or("usage: cargo xtask upgrade-episodes [--dry-run] <content-root>")?;
    let root = Path::new(root);
    let shows = dpl_doc::legacy::old_shape_episodes(root);
    println!(
        "{} show(s) still in the old shape under {}{}",
        shows.len(),
        root.display(),
        if dry {
            " — dry run, nothing changes"
        } else {
            ""
        }
    );
    let mut refused = 0;
    for (show, episode, dir) in &shows {
        let plan = dpl_doc::legacy::plan_move(dir, root)?;
        println!();
        println!("{show}/{episode} — “{}”", plan.title);
        for lesson in &plan.lessons {
            println!(
                "  lesson “{}” — {} card(s)",
                lesson.title,
                lesson.cards.len()
            );
        }
        for slide in plan.slides.iter().chain(&plan.orphans) {
            let mut notes = Vec::new();
            if slide.forked {
                notes.push("its id is taken, so it moves as a copy".to_owned());
            }
            if slide.script {
                notes.push("its script names the card".to_owned());
            }
            if !slide.media.is_empty() {
                notes.push(format!("{} picture path(s) follow it", slide.media.len()));
            }
            let orphan = if plan.orphans.contains(slide) {
                " (in no chapter)"
            } else {
                ""
            };
            println!(
                "  {}{orphan} → library/slides/{}{}",
                slide.name,
                slide.id,
                if notes.is_empty() {
                    String::new()
                } else {
                    format!(" — {}", notes.join("; "))
                }
            );
        }
        for why in &plan.refused {
            println!("  WILL NOT MOVE: {why}");
        }
        if !plan.refused.is_empty() {
            refused += 1;
        } else if !dry {
            dpl_doc::legacy::move_episode(dir, root)?;
            println!("  moved (the old episode.json is kept as episode.v1.json)");
        }
    }
    if refused > 0 {
        println!();
        println!("{refused} show(s) would not move as they are — see above.");
    }
    Ok(())
}

/// LS2's one-time slide upgrade (v1/v2 → `dpl.slide/3`) over a folder tree —
/// the same `dpl_doc::legacy::upgrade_content` the app runs on the
/// operator's content at first launch. Used once for the repo's seeds; it
/// goes with the legacy module.
fn upgrade_slides(root: Option<&str>) -> Result<(), String> {
    let root = root.ok_or("usage: cargo xtask upgrade-slides <dir>")?;
    let (done, failed) = dpl_doc::legacy::upgrade_content(Path::new(root));
    for upgraded in &done {
        println!(
            "upgraded {} → {} ({})",
            upgraded.from.display(),
            upgraded.to.display(),
            upgraded.id
        );
    }
    for (dir, error) in &failed {
        println!("NOT upgraded {}: {error}", dir.display());
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("{} slide(s) not upgraded", failed.len()))
    }
}

/// Where component contracts live: one `component.json` beside each slide
/// template's code (`dpl.component/1`).
const CONTRACT_ROOT: &str = "crates/slides/src";

/// THE CONTRACTS PHASE (LS1) — a component's contract only grows, so a slide
/// made with it keeps rendering. Every `component.json` is compared with the
/// contract of the same `id` on `main`, wherever its folder is on either
/// side: the same version must mean the same contract, and a
/// raised version must keep every slot, prop, axis and option
/// (`dpl_doc::component::evolution_problems`, the ONE rule the slides tests
/// share). A contract new on this branch has nothing to compare and passes
/// here; the slides census tests validate it.
fn contracts_audit() -> Result<(), String> {
    println!("── contracts ─────────────────────────────────");
    let base = contracts_base()?;
    let before_by_id = contracts_at(&base)?;
    let mut seen = BTreeSet::new();
    let mut files = Vec::new();
    collect_contracts(Path::new(CONTRACT_ROOT), &mut files);
    files.sort();
    let mut problems = Vec::new();
    let mut compared = 0;
    for file in &files {
        let rel = file
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let text = fs::read_to_string(file).map_err(|e| format!("{rel}: {e}"))?;
        let after = match dpl_doc::component::parse(&text) {
            Ok(contract) => contract,
            Err(error) => {
                problems.push(format!("{rel}: {error}"));
                continue;
            }
        };
        seen.insert(after.id.clone());
        let Some(before) = before_by_id.get(&after.id) else {
            continue;
        };
        compared += 1;
        for problem in dpl_doc::component::evolution_problems(before, &after) {
            problems.push(format!("{rel} ({}): {problem}", after.id));
        }
    }
    // A contract only grows, so one that was on `main` cannot disappear.
    for id in before_by_id.keys().filter(|id| !seen.contains(*id)) {
        problems.push(format!(
            "{id}: on {base} but no component.json declares it now"
        ));
    }
    if problems.is_empty() {
        println!(
            "contracts: {} found, {compared} compared with {base} — every one only grew",
            files.len()
        );
        Ok(())
    } else {
        Err(format!(
            "contracts FAILED — a contract must only grow (raise its version, keep every slot, prop, axis and option):\n  {}",
            problems.join("\n  ")
        ))
    }
}

fn collect_contracts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_contracts(&path, out);
        } else if path
            .file_name()
            .is_some_and(|name| name == "component.json")
        {
            out.push(path);
        }
    }
}

/// The ref to compare with: `origin/main`, fetched when this clone does not
/// have it (CI checks out one commit). No base is a failure, never a skip —
/// a gate that silently compares nothing proves nothing.
fn contracts_base() -> Result<String, String> {
    const BASE: &str = "origin/main";
    let has = |reference: &str| {
        Command::new("git")
            .args(["rev-parse", "--verify", "--quiet", reference])
            .output()
            .is_ok_and(|output| output.status.success())
    };
    if has(BASE) {
        return Ok(BASE.to_owned());
    }
    let fetch = Command::new("git")
        .args([
            "fetch",
            "--depth=1",
            "origin",
            "+refs/heads/main:refs/remotes/origin/main",
        ])
        .output()
        .map_err(|e| format!("contracts: cannot run git: {e}"))?;
    if fetch.status.success() && has(BASE) {
        Ok(BASE.to_owned())
    } else {
        Err(format!(
            "contracts: no {BASE} to compare with, and fetching it failed: {}",
            String::from_utf8_lossy(&fetch.stderr).trim()
        ))
    }
}

/// Every contract at `base`, by its `id` — found by listing the tree, so a
/// folder moved since then still has its contract compared.
fn contracts_at(
    base: &str,
) -> Result<BTreeMap<String, dpl_doc::component::ComponentContract>, String> {
    let listed = Command::new("git")
        .args(["ls-tree", "-r", "--name-only", base, "--", CONTRACT_ROOT])
        .output()
        .map_err(|e| format!("contracts: cannot run git: {e}"))?;
    if !listed.status.success() {
        return Err(format!(
            "contracts: git ls-tree {base} failed: {}",
            String::from_utf8_lossy(&listed.stderr).trim()
        ));
    }
    let mut by_id = BTreeMap::new();
    for rel in String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter(|rel| rel.ends_with("/component.json"))
    {
        let contract = dpl_doc::component::parse(&git_show(base, rel)?)
            .map_err(|e| format!("{rel} on {base} does not parse: {e}"))?;
        if let Some(twice) = by_id.insert(contract.id.clone(), contract) {
            return Err(format!(
                "contracts: {} is declared twice on {base}",
                twice.id
            ));
        }
    }
    Ok(by_id)
}

/// A file's text at `base`.
fn git_show(base: &str, rel: &str) -> Result<String, String> {
    let shown = Command::new("git")
        .args(["show", &format!("{base}:{rel}")])
        .output()
        .map_err(|e| format!("contracts: cannot run git: {e}"))?;
    if shown.status.success() {
        String::from_utf8(shown.stdout).map_err(|e| format!("{rel} on {base} is not UTF-8: {e}"))
    } else {
        Err(format!(
            "contracts: git show {base}:{rel} failed: {}",
            String::from_utf8_lossy(&shown.stderr).trim()
        ))
    }
}

/// The STRUCTURE audit — the layer law of `docs/design/architecture.md`,
/// enforced as fitness functions (amending a table there means amending
/// the matching table HERE in the same commit). Graph shape only: exact
/// dep ceilings, the egui-free census, no lateral hub deps, the FFI
/// crates, manifest hygiene, orphan crate folders, the harness-flag census,
/// and the devtools boundary. Cheap: two `cargo metadata` runs + text scans.
fn structure_audit() -> Result<(), String> {
    println!("── structure audit ───────────────────────────");

    // Ceilings: these crates' NORMAL direct deps are EXACTLY these sets
    // (architecture.md §2). A new edge is a decision, not a drive-by.
    const CEILINGS: &[(&str, &[&str])] = &[
        ("dpl-proc", &[]),
        ("dpl-comp", &["serde", "serde_json"]),
        (
            "dpl-workflows",
            &["dpl-comp", "dpl-doc", "serde", "serde_json"],
        ),
        ("dpl-doc", &["dpl-coldlight", "serde", "serde_json"]),
        ("dpl-tools-deps", &["serde", "serde_json", "sha2"]),
        ("dpl-roots", &["dpl-volume", "serde", "serde_json", "toml"]),
        ("dpl-volume", &["windows-sys"]),
        ("dpl-chat-projects", &["serde", "serde_json"]),
        ("dpl-ai-core", &["serde", "serde_json"]),
        ("dpl-landing", &["serde", "serde_json"]),
        ("dpl-estate", &["fjall", "moka", "serde", "serde_json"]),
        ("dpl-intent", &[]),
        ("dpl-svg", &[]),
        ("dpl-grant", &["serde", "serde_json"]),
        (
            "dpl-backend",
            &[
                "dpl-ai-accounts",
                "dpl-ai-core",
                "dpl-ai-profiles",
                "dpl-proc",
                "dpl-workflows",
                "postgres",
                "serde",
                "serde_json",
                "sha2",
                "uuid",
            ],
        ),
    ];
    // The egui-free census (architecture.md §1): document/engine/service
    // crates never link egui/eframe directly. Adding UI to one is a
    // conscious one-line amendment, like registering a slide.
    const EGUI_FREE: &[&str] = &[
        "dpl-proc",
        "dpl-comp",
        "dpl-doc",
        "dpl-workflows",
        "dpl-estate",
        "dpl-landing",
        "dpl-index",
        "dpl-intent",
        "dpl-ledger",
        "dpl-tools-deps",
        "dpl-roots",
        "dpl-volume",
        "dpl-backend",
        "dpl-engine-capture",
        "dpl-engine-media",
        "dpl-engine-steps",
        "dpl-engine-ae",
        "dpl-engine-browser",
        "dpl-lottie",
        "dpl-lottie-render",
        "dpl-svg",
        "dpl-grant",
        "dpl-guide",
        "dpl-ai-core",
        "dpl-ai-host",
        "dpl-chat-core",
        "dpl-chat-store",
        "dpl-ai-accounts",
        "dpl-ai-browser-auth",
        "dpl-chat-interactions",
        "dpl-ai-profiles",
        "dpl-chat-runtime",
        "dpl-chat-projects",
        "dpl-chat-social",
        "dpl-chat-testkit",
        "dpl-ai-codex",
        "dpl-ai-claude",
        "dpl-ai-gemini",
        "dpl-ai-grok",
        "dpl-ai-imagine",
        "dpl-coach-pack",
        "egui-pilot-ai-protocol",
        "egui-pilot-ai-transport",
        "egui-pilot-ai-runner",
        "egui-pilot-ai-cli",
        "xtask",
    ];
    // The AI boundary (architecture.md §1): no `crates/ai/*` crate depends on
    // a `crates/chat/*` crate. The one named exception carries the leased
    // candidate profile into every owned Codex child.
    const AI_CHAT_ALLOWED: &[(&str, &str)] = &[("dpl-ai-codex", "dpl-chat-projects")];
    // The FFI crates (architecture.md §3): `-sys` links live here and
    // nowhere else — the spawned C++ leaf (ADR-009) and the read-only
    // drive and folder identity calls (ST5c).
    const SYS_ALLOWED: &[&str] = &["dpl-lottie-render", "dpl-volume"];
    // Orphan crate folders outside the workspace, named and tolerated
    // (architecture.md §3); anything NEW fails.
    const ORPHAN_ALLOWED: &[&str] = &[
        "desktop-spike",
        "coach-overlay",
        // coach-inventory/fabric/runtime/daemon are workspace members —
        // daemon + overlay are never deps of app (control-plane ADR).
    ];

    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("structure: cargo metadata spawn failed: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "structure: cargo metadata failed ({})",
            output.status
        ));
    }
    let meta: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("structure: metadata parse: {e}"))?;
    let packages = meta["packages"]
        .as_array()
        .ok_or("structure: metadata has no packages")?;

    let mut failures: Vec<String> = Vec::new();
    let mut manifests: Vec<PathBuf> = Vec::new();
    let normal_deps = |package: &serde_json::Value| -> Vec<String> {
        package["dependencies"]
            .as_array()
            .map(|deps| {
                deps.iter()
                    .filter(|d| d["kind"].is_null())
                    .filter_map(|d| d["name"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };

    for package in packages {
        let name = package["name"].as_str().unwrap_or_default();
        let deps = normal_deps(package);
        if let Some(path) = package["manifest_path"].as_str() {
            manifests.push(PathBuf::from(path));
        }

        if let Some((_, ceiling)) = CEILINGS.iter().find(|(c, _)| *c == name) {
            let mut actual: Vec<&str> = deps.iter().map(String::as_str).collect();
            actual.sort_unstable();
            let mut expected = ceiling.to_vec();
            expected.sort_unstable();
            if actual != expected {
                failures.push(format!(
                    "{name}: deps {actual:?} != ceiling {expected:?} (amend architecture.md §2 + this table together)"
                ));
            }
        }
        if EGUI_FREE.contains(&name) {
            // Precise UI-lib match: our own `egui-pilot-ai-*` harness
            // crates are NOT egui links.
            if let Some(ui) = deps.iter().find(|d| {
                *d == "egui" || *d == "eframe" || *d == "egui-wgpu" || d.starts_with("egui_")
            }) {
                failures.push(format!(
                    "{name}: egui-free crate links `{ui}` (census: architecture.md §1)"
                ));
            }
        }
        if name.starts_with("dpl-hub-") {
            if let Some(lateral) = deps.iter().find(|d| d.starts_with("dpl-hub-")) {
                failures.push(format!(
                    "{name}: hub depends on hub `{lateral}` — hubs never touch laterally"
                ));
            }
        }
        if !SYS_ALLOWED.contains(&name) {
            if let Some(ffi) = deps.iter().find(|d| d.ends_with("-sys")) {
                failures.push(format!(
                    "{name}: FFI link `{ffi}` outside the one leaf (ADR-009; allowed: {SYS_ALLOWED:?})"
                ));
            }
        }
    }

    // AI ↛ chat: every dependency kind counts, so a test-only edge cannot
    // carry chat vocabulary back into an AI crate.
    let under = |package: &serde_json::Value, group: &str| {
        package["manifest_path"]
            .as_str()
            .is_some_and(|path| path.replace('\\', "/").contains(group))
    };
    let chat_crates: HashSet<&str> = packages
        .iter()
        .filter(|package| under(package, "/crates/chat/"))
        .filter_map(|package| package["name"].as_str())
        .collect();
    let mut ai_crates = 0usize;
    for package in packages
        .iter()
        .filter(|package| under(package, "/crates/ai/"))
    {
        ai_crates += 1;
        let name = package["name"].as_str().unwrap_or_default();
        for dep in package["dependencies"].as_array().into_iter().flatten() {
            let dep = dep["name"].as_str().unwrap_or_default();
            if chat_crates.contains(dep) && !AI_CHAT_ALLOWED.contains(&(name, dep)) {
                failures.push(format!(
                    "{name}: AI crate depends on chat crate `{dep}` (architecture.md §1; \
                     allowed: {AI_CHAT_ALLOWED:?})"
                ));
            }
        }
    }

    // Manifest hygiene: workspace lints + never-publish, every member.
    // The FFI crates carry a RATIFIED per-crate lint override (unsafe is
    // quarantined there — architecture.md §3); everyone else inherits.
    const LINTS_OVERRIDE_ALLOWED: &[&str] = &["dpl-lottie-render", "dpl-volume"];
    for package in packages {
        let name = package["name"].as_str().unwrap_or_default();
        let Some(manifest) = package["manifest_path"].as_str() else {
            continue;
        };
        let text =
            fs::read_to_string(manifest).map_err(|e| format!("structure: {manifest}: {e}"))?;
        let lints_ok = text.contains("[lints]")
            || text.contains("lints.workspace")
            || LINTS_OVERRIDE_ALLOWED.contains(&name);
        let publish_ok = text.contains("publish = false") || text.contains("publish.workspace");
        if !lints_ok {
            failures.push(format!("{name}: missing `[lints] workspace = true`"));
        }
        if !publish_ok {
            failures.push(format!("{name}: publish is not pinned false"));
        }
    }

    // Orphans: every crates/**/Cargo.toml is a member or named.
    let member_set: HashSet<PathBuf> = manifests
        .iter()
        .filter_map(|m| m.canonicalize().ok())
        .collect();
    let mut stack = vec![PathBuf::from("crates")];
    while let Some(dir) = stack.pop() {
        let Ok(read) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().and_then(|n| n.to_str()) == Some("Cargo.toml") {
                let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
                let named = ORPHAN_ALLOWED.iter().any(|allow| {
                    path.components()
                        .any(|c| c.as_os_str().to_string_lossy() == *allow)
                });
                if !member_set.contains(&canonical) && !named {
                    failures.push(format!(
                        "{}: crate folder outside the workspace (add to members or the named orphan list)",
                        path.display()
                    ));
                }
            }
        }
    }

    // Naming law (architecture.md §4): a crate is `dpl-` + its folder, a
    // BINARY is kebab-case, and a `src/bin/*.rs` file is snake_case with its
    // binary name DECLARED. The declaration matters — cargo auto-discovers an
    // undeclared file and the FILENAME becomes the shipped binary name, which
    // is exactly how `browser_cli` shipped underscored while every sibling CLI
    // was kebab. The exceptions are RATIFIED, not drift: the exe, cargo's own
    // `xtask` convention, and the `egui-pilot-ai*` family, which stays
    // unprefixed as its own product surface (operator ruling 2026-07-30).
    let mut binaries = 0usize;
    const NAME_EXCEPT: &[&str] = &["devpulselabs", "xtask"];
    const NAME_EXCEPT_PREFIX: &[&str] = &["egui-pilot-ai"];
    for package in packages {
        let name = package["name"].as_str().unwrap_or_default();
        let Some(manifest) = package["manifest_path"].as_str() else {
            continue;
        };
        let excepted =
            NAME_EXCEPT.contains(&name) || NAME_EXCEPT_PREFIX.iter().any(|p| name.starts_with(p));
        if !excepted {
            let folder = Path::new(manifest)
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if !name.starts_with("dpl-") || !name.ends_with(folder) {
                failures.push(format!(
                    "{name}: crate name is not `dpl-…{folder}` (naming law: architecture.md §4 — \
                     ratify an exception in the doc AND this table together if deliberate)"
                ));
            }
        }
        for target in package["targets"].as_array().into_iter().flatten() {
            let is_bin = target["kind"]
                .as_array()
                .is_some_and(|kinds| kinds.iter().any(|k| k == "bin"));
            if !is_bin {
                continue;
            }
            binaries += 1;
            let bin = target["name"].as_str().unwrap_or_default();
            if bin.contains('_') {
                failures.push(format!(
                    "{name}: binary `{bin}` is not kebab-case — declare `[[bin]] name = \"{}\"` \
                     with an explicit path (naming law: architecture.md §4)",
                    bin.replace('_', "-")
                ));
            }
            let src = target["src_path"].as_str().unwrap_or_default();
            if src.replace('\\', "/").contains("/src/bin/") {
                if let Some(stem) = Path::new(src).file_stem().and_then(|s| s.to_str()) {
                    if stem.contains('-') {
                        failures.push(format!(
                            "{name}: bin source `{stem}.rs` is kebab — snake the file and declare \
                             the binary name (naming law: architecture.md §4)"
                        ));
                    }
                }
            }
        }
    }

    // Harness-flag census: the flags the app parses ⇔ the flags AGENTS.md
    // documents, both directions. `--content-root` is parsed inside
    // dpl-roots (the library resolver), hence the one addition.
    let flag_set = |text: &str| -> HashSet<String> {
        let bytes = text.as_bytes();
        let mut flags = HashSet::new();
        let mut i = 0;
        while let Some(offset) = text[i..].find("--") {
            let start = i + offset;
            let rest = &text[start + 2..];
            let end = rest
                .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
                .unwrap_or(rest.len());
            if end > 0 && rest.as_bytes()[0].is_ascii_lowercase() && bytes[start] == b'-' {
                flags.insert(format!("--{}", &rest[..end]));
            }
            i = start + 2;
        }
        flags
    };
    let main_src = fs::read_to_string("crates/app/src/main.rs")
        .map_err(|e| format!("structure: crates/app/src/main.rs: {e}"))?;
    let mut parsed: HashSet<String> = main_src
        .lines()
        .filter(|l| l.contains("\"--"))
        .flat_map(&flag_set)
        .collect();
    parsed.insert("--content-root".into());
    let contract =
        fs::read_to_string("AGENTS.md").map_err(|e| format!("structure: AGENTS.md: {e}"))?;
    let mut documented = HashSet::new();
    let mut in_block = false;
    for line in contract.lines() {
        if line.starts_with("- Harness flags") {
            in_block = true;
        } else if in_block && line.starts_with("- ") {
            break;
        }
        if in_block {
            documented.extend(flag_set(line));
        }
    }
    for flag in parsed.difference(&documented) {
        failures.push(format!(
            "{flag}: parsed by the app but missing from AGENTS.md's harness list"
        ));
    }
    for flag in documented.difference(&parsed) {
        failures.push(format!(
            "{flag}: documented in AGENTS.md but no app code parses it (phantom flag)"
        ));
    }

    // Cursor's pointers into `.ai/` are generated; a hand edit, a missing
    // pointer or a stray file fails here (`cargo xtask ai sync` repairs).
    let pointer_problems = ai::sync::problems(Path::new("."))?;
    if !pointer_problems.is_empty() {
        failures.push(ai::sync::report(&pointer_problems));
    }

    // The devtools boundary: nothing developer-only in the release build,
    // no product crate depending on it, and the folder's naming.
    let (devtools_crates, devtools_problems) = devtools::audit()?;
    failures.extend(devtools_problems);

    if failures.is_empty() {
        println!(
            "structure: {} ceilings · {} egui-free · {} ai crates ↛ chat · {} members hygienic \
             · {} flags in census · {} crates + {} binaries named \
             · {} devtools crates kept out of the release build",
            CEILINGS.len(),
            EGUI_FREE.len(),
            ai_crates,
            manifests.len(),
            parsed.len(),
            manifests.len(),
            binaries,
            devtools_crates
        );
        Ok(())
    } else {
        failures.sort();
        Err(format!(
            "structure audit FAILED:
  {}",
            failures.join(
                "
  "
            )
        ))
    }
}

/// THE COVERAGE AUDIT — what is authored, versus what actually reaches a pixel.
///
/// **Why this exists.** `smoke_audit` was built because the gate asserted on
/// process success instead of on the artifact, and three failures shipped
/// behind an exit code of 0. This is the same lesson one layer up: a gate that
/// only proves things *compile* cannot see **authored data that nothing
/// consumes**. Four such defects were found by hand-reading 3,342 lines of
/// `coldlight/src/lib.rs` on 2026-08-09, and not one of them failed fmt,
/// clippy, a test, or a build:
///
/// - `ResolvedStyle.anim` is resolved on every call and has ZERO readers;
/// - three of `Motion`'s five channels never reach a pixel from a slide;
/// - the matrix paints exactly ONE role in the whole app;
/// - 1 of 19 effects has a keyframe `track`.
///
/// **Two axes, never conflated** (`docs-history-2026-10-12:docs/plans/coverage-audit.md` §4.1). REACH
/// asks "does anything reference this id at all"; DEPTH asks "does it use the
/// capability the system offers". Effects are the proof that one number lies:
/// reach is 17/19 and depth is 1/19, so a reach-only audit would print a tick
/// over the actual defect.
///
/// **Three verdicts** (§4.2). `REACHED` is a proven reference. `DEAD` is zero
/// references of any kind. `UNPROVABLE` is the honest third one: a pool whose
/// lookup is called with a computed id cannot be statically resolved, and
/// calling those items dead would make this instrument lie — which is worse
/// than having no instrument, because it would be trusted.
///
/// **Pass 1 reports and never fails on dead items** (§4.4). The numbers are
/// already bad; a phase that is red the day it lands teaches the operator to
/// skip it. The ratchet against a checked-in baseline is pass 2. An I/O
/// failure IS still an error — a coverage audit that cannot read the tokens
/// has proven nothing.
///
/// **Never reads `/content`** — gitignored operator data, absent in CI. Only
/// `crates/` and the in-repo `seeds/` tree are scanned.
///
/// Caveat, stated because an unstated one is a lie: references are counted
/// across `crates/**/*.rs` INCLUDING `#[cfg(test)]` blocks, so a token reached
/// only by a test counts as REACHED. Tightening that is pass 2.
fn coverage_audit(detail: bool) -> Result<(), String> {
    println!("── coverage: authored vs reached ─────────────");

    let tokens_dir = Path::new("crates/coldlight/tokens");
    let mut files: Vec<(String, serde_json::Value, String)> = Vec::new();
    let read = fs::read_dir(tokens_dir)
        .map_err(|e| format!("coverage: cannot read {}: {e}", tokens_dir.display()))?;
    for entry in read.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("coverage: cannot read {}: {e}", path.display()))?;
        let value: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|e| format!("coverage: {} is not valid JSON: {e}", path.display()))?;
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        files.push((stem, value, raw));
    }
    if files.is_empty() {
        return Err(format!(
            "coverage: no token files under {}",
            tokens_dir.display()
        ));
    }

    let rust_src = collect_text(Path::new("crates"), "rs", &["xtask"]);
    let seed_src = collect_text(Path::new("seeds"), "json", &[]);

    let token = |stem: &str| -> Option<&serde_json::Value> {
        files.iter().find(|(s, _, _)| s == stem).map(|(_, v, _)| v)
    };
    // Token-to-token references EXCLUDE the file that defines the pool —
    // otherwise every id trivially "references" itself.
    let others = |stem: &str| -> String {
        files
            .iter()
            .filter(|(s, _, _)| s != stem)
            .map(|(_, _, raw)| raw.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    };

    // Every authored coordinate in the repo, so a facet value can be asked
    // whether anything actually stands on it.
    let mut coord_text = String::new();
    for stem in ["presets", "roles"] {
        if let Some(v) = token(stem) {
            coord_text.push_str(&v.to_string());
        }
    }

    let mut rows: Vec<CoverageRow> = Vec::new();
    let mut push = |row: CoverageRow| rows.push(row);

    // ── motion ────────────────────────────────────────────────────────────
    if let Some(motion) = token("motion") {
        let effects = object_keys(motion, &["effects"]);
        let mut row = measure(
            "effects",
            &effects,
            "",
            &rust_src,
            &others("motion"),
            &seed_src,
            &["effect("],
        );
        let with_track = effects
            .iter()
            .filter(|id| {
                motion["effects"][id.as_str()]
                    .get("track")
                    .is_some_and(|t| !t.is_null())
            })
            .count();
        row.depth = Some((with_track, "has a keyframe track"));
        push(row);

        for (label, key, prefix) in [
            ("eases", "eases", "EASE_"),
            ("durations", "durations", "DUR_"),
        ] {
            let ids = object_keys(motion, &[key]);
            push(measure(
                label,
                &ids,
                prefix,
                &rust_src,
                &others("motion"),
                &seed_src,
                &[],
            ));
        }
    }

    // ── hues ──────────────────────────────────────────────────────────────
    if let Some(hues) = token("hues") {
        let mut ids = Vec::new();
        if let Some(groups) = hues["groups"].as_object() {
            for (_, group) in groups {
                ids.extend(object_keys(group, &["hues"]));
            }
        }
        let mut row = measure(
            "hues",
            &ids,
            "R_",
            &rust_src,
            &others("hues"),
            &seed_src,
            &["step_on(", "resolve_on("],
        );
        // DEPTH: reached by an authored COORDINATE or a token ref — not merely
        // by the six-variant enum in front of the pool.
        let deep = ids
            .iter()
            .filter(|id| {
                let q = format!("\"{id}\"");
                coord_text.contains(&q) || seed_src.contains(&q) || others("hues").contains(&q)
            })
            .count();
        row.depth = Some((deep, "reached beyond the six-variant enum"));
        push(row);
    }

    // ── the matrix facets ─────────────────────────────────────────────────
    if let Some(matrix) = token("matrix") {
        for key in ["ancestors", "structures", "materials", "atmospheres"] {
            let ids = object_keys(matrix, &[key]);
            let mut row = measure(key, &ids, "", &rust_src, &others("matrix"), &seed_src, &[]);
            let used = ids
                .iter()
                .filter(|id| coord_text.contains(&format!("\"{id}\"")))
                .count();
            row.depth = Some((used, "stands in >=1 authored coordinate"));
            push(row);
        }
    }

    // ── presets ───────────────────────────────────────────────────────────
    if let Some(presets) = token("presets") {
        for (label, key) in [
            ("presets (ancestral)", "ancestral"),
            ("presets (theme)", "theme"),
            ("presets (motion)", "motion"),
            ("presets (bleed)", "bleed"),
        ] {
            let ids = object_keys(presets, &[key]);
            if ids.is_empty() {
                continue;
            }
            let mut row = measure(
                label,
                &ids,
                "",
                &rust_src,
                &others("presets"),
                &seed_src,
                &[
                    "preset(",
                    "theme_preset(",
                    "motion_preset(",
                    "bleed_preset(",
                ],
            );
            if key == "ancestral" {
                let bound = token("roles")
                    .map(|r| {
                        let text = r.to_string();
                        ids.iter()
                            .filter(|id| text.contains(&format!("\"{id}\"")))
                            .count()
                    })
                    .unwrap_or(0);
                row.depth = Some((bound, "bound by a roles.json entry"));
            }
            push(row);
        }
    }

    // ── the remaining flat pools ──────────────────────────────────────────
    for (label, stem, key, prefix, dynamic) in [
        ("traits", "traits", "traits", "", &["trait_def("][..]),
        ("moods", "moods", "moods", "", &["mood("][..]),
        ("fonts", "fonts", "fonts", "", &["font_family("][..]),
        (
            "icons",
            "icons",
            "icons",
            "",
            &["draw_icon(", "icon_label("][..],
        ),
    ] {
        let Some(v) = token(stem) else { continue };
        let ids = object_keys(v, &[key]);
        if ids.is_empty() {
            continue;
        }
        push(measure(
            label,
            &ids,
            prefix,
            &rust_src,
            &others(stem),
            &seed_src,
            dynamic,
        ));
    }

    // ── report ────────────────────────────────────────────────────────────
    let mut dead_total = 0usize;
    for row in &rows {
        dead_total += row.dead.len();
        let depth = match row.depth {
            Some((n, _)) => format!("depth {n:>3}/{:<3}", row.total),
            None => "depth   n/a  ".to_string(),
        };
        let mut line = format!(
            "  {:<20} reach {:>3}/{:<3}  {depth}",
            row.name, row.reached, row.total
        );
        if !row.unprovable.is_empty() {
            line.push_str(&format!("  unprovable {}", row.unprovable.len()));
        }
        if !row.dead.is_empty() {
            line.push_str(&format!("  dead: {}", row.dead.join(", ")));
        }
        println!("{line}");
        if detail {
            if let Some((_, rule)) = row.depth {
                println!("      depth rule: {rule}");
            }
            if !row.unprovable.is_empty() {
                // Named, not just counted: an unprovable item is WORK — either
                // the lookup gets a literal or the token gets deleted. A bare
                // count cannot be acted on.
                println!("      unprovable: {}", row.unprovable.join(", "));
            }
        }
    }

    // The false-positive guard: anything SHAPED like a generated motion const
    // but absent from the pool. `cl::motion::M` is a module alias and was the
    // first thing a naive grep reported as an effect.
    let motion_ids: Vec<String> = token("motion")
        .map(|m| {
            let mut v = object_keys(m, &["effects"]);
            v.extend(
                object_keys(m, &["eases"])
                    .iter()
                    .map(|e| format!("EASE_{e}")),
            );
            v.extend(
                object_keys(m, &["durations"])
                    .iter()
                    .map(|d| format!("DUR_{d}")),
            );
            v
        })
        .unwrap_or_default()
        .iter()
        .map(|s| const_name(s, ""))
        .collect();
    let unknown = unknown_motion_refs(&rust_src, &motion_ids);
    if unknown.is_empty() {
        println!("  unknown refs        none");
    } else {
        println!("  unknown refs        {}", unknown.join(", "));
    }

    println!(
        "coverage: {} pools, {dead_total} dead (reporting only — the ratchet is pass 2)",
        rows.len()
    );
    Ok(())
}

/// One pool's verdict counts.
struct CoverageRow {
    name: &'static str,
    total: usize,
    reached: usize,
    unprovable: Vec<String>,
    dead: Vec<String>,
    depth: Option<(usize, &'static str)>,
}

/// The generated const name for an authored id: `ident(name).to_uppercase()`,
/// mirroring `coldlight/build.rs:84`, with the pool's prefix.
fn const_name(id: &str, prefix: &str) -> String {
    format!("{prefix}{}", id.replace('-', "_").to_uppercase())
}

/// Concatenate every file with `ext` under `root`, skipping `target` and any
/// directory named in `skip`.
///
/// `xtask` skips ITSELF: its own doc comments quote `cl::motion::NAME` while
/// explaining the scanner, and the first run duly reported `NAME` as an
/// unknown effect. An instrument that reads its own documentation as evidence
/// is measuring the wrong thing.
fn collect_text(root: &Path, ext: &str, skip: &[&str]) -> String {
    let mut out = String::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name();
                if name != "target" && !skip.iter().any(|s| name == *s) {
                    stack.push(path);
                }
                continue;
            }
            if path.extension().and_then(|x| x.to_str()) == Some(ext) {
                if let Ok(text) = fs::read_to_string(&path) {
                    out.push_str(&text);
                    out.push('\n');
                }
            }
        }
    }
    out
}

/// The authored ids of the pool at `value[path…]`, in authored order.
///
/// The token files use BOTH shapes and both are legitimate: `motion.json`
/// keys its effects/eases/durations by id, while every other pool is an array
/// of objects carrying an `id` (or, for moods, a `name`). Handling only the
/// first shape is what made the first run report `0/0` for six pools while
/// printing a confident tick — the audit's own version of the defect it
/// exists to catch.
fn object_keys(value: &serde_json::Value, path: &[&str]) -> Vec<String> {
    let mut cursor = value;
    for step in path {
        cursor = &cursor[*step];
    }
    if let Some(map) = cursor.as_object() {
        return map.keys().cloned().collect();
    }
    cursor
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    row.get("id")
                        .or_else(|| row.get("name"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// True when any of `fns` is called with something other than a string
/// literal — i.e. the pool has a lookup a static scan cannot follow.
fn has_dynamic_call(src: &str, fns: &[&str]) -> bool {
    fns.iter().any(|f| {
        src.match_indices(f)
            .any(|(i, _)| src[i + f.len()..].chars().next().is_some_and(|c| c != '"'))
    })
}

/// Reach + verdicts for one pool.
fn measure(
    name: &'static str,
    ids: &[String],
    prefix: &str,
    rust_src: &str,
    other_tokens: &str,
    seed_src: &str,
    dynamic: &[&str],
) -> CoverageRow {
    let dynamic_reach = has_dynamic_call(rust_src, dynamic);
    let mut reached = 0;
    let mut unprovable = Vec::new();
    let mut dead = Vec::new();
    for id in ids {
        let quoted = format!("\"{id}\"");
        let hit = rust_src.contains(&const_name(id, prefix))
            || rust_src.contains(&quoted)
            || other_tokens.contains(&quoted)
            || seed_src.contains(&quoted);
        if hit {
            reached += 1;
        } else if dynamic_reach {
            unprovable.push(id.clone());
        } else {
            dead.push(id.clone());
        }
    }
    CoverageRow {
        name,
        total: ids.len(),
        reached,
        unprovable,
        dead,
        depth: None,
    }
}

/// Every `cl::motion::NAME` in the source whose NAME is not a generated const.
fn unknown_motion_refs(src: &str, known: &[String]) -> Vec<String> {
    const PREFIX: &str = "cl::motion::";
    let mut found: Vec<String> = Vec::new();
    for (i, _) in src.match_indices(PREFIX) {
        let rest = &src[i + PREFIX.len()..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || *c == '_' || c.is_ascii_digit())
            .collect();
        if name.is_empty() || known.iter().any(|k| k == &name) || found.contains(&name) {
            continue;
        }
        found.push(name);
    }
    found.sort();
    found
}

#[cfg(windows)]
fn windows_file_version(executable: &Path) -> Result<String, String> {
    let file = pelite::FileMap::open(executable)
        .map_err(|error| format!("{} could not be mapped: {error}", executable.display()))?;
    let image = pelite::PeFile::from_bytes(file.as_ref())
        .map_err(|error| format!("{} is not a PE image: {error}", executable.display()))?;
    let resources = image
        .resources()
        .map_err(|error| format!("{} has no resources: {error}", executable.display()))?;
    let version = resources
        .version_info()
        .map_err(|error| format!("{} has no version info: {error}", executable.display()))?;
    version
        .fixed()
        .map(|fixed| fixed.dwFileVersion.to_string())
        .ok_or_else(|| format!("{} has no fixed Windows file version", executable.display()))
}

/// RR1 — the resolution sweep. Renders every route at every size in ISOLATED
/// subprocesses (one panicking cell fails only itself, never the sweep),
/// writes the cramp-map table + a PNG per cell, and exits non-zero if any cell
/// panics or times out. `cargo xtask sweep [outdir]` (default `target/sweep`).
fn sweep(args: &[String]) -> Result<(), String> {
    const SIZES: &[&str] = &[
        "1024x640",
        "1280x720",
        "1280x800",
        "1366x768",
        "1600x900",
        "1920x1080",
        "860x1200",
    ];
    const ROUTES: &[&str] = &[
        "home/shows",
        "wiredfront/editor",
        "wiredfront/library",
        "workbench/library",
        "workbench/episodes",
        "workbench/test-lab",
    ];
    const CELL_TIMEOUT: Duration = Duration::from_secs(120);

    let outdir = args
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| target_dir().join("sweep"));
    fs::create_dir_all(&outdir).map_err(|e| format!("create {}: {e}", outdir.display()))?;

    let exe = release_exe();
    if !exe.exists() {
        return Err(format!(
            "release exe missing: {} — run `cargo build --release -p devpulselabs` first",
            exe.display()
        ));
    }

    println!(
        "── resolution sweep · {} routes × {} sizes ──",
        ROUTES.len(),
        SIZES.len()
    );
    let mut table = String::from("| route | size | verdict |\n|---|---|---|\n");
    let (mut panics, mut timeouts, mut fails) = (0usize, 0usize, 0usize);
    for route in ROUTES {
        for size in SIZES {
            let cell = format!("{}__{}", route.replace('/', "-"), size);
            let png = outdir.join(format!("{cell}.png"));
            let log = outdir.join(format!("{cell}.log"));
            let logfile = fs::File::create(&log).map_err(|e| format!("log {cell}: {e}"))?;
            let started = Instant::now();
            let mut child = Command::new(&exe)
                .args([
                    "--screenshot",
                    png.to_str().ok_or("non-utf8 output path")?,
                    "--window",
                    size,
                    "--route",
                    route,
                ])
                // software rendering: the sweep needs no real GPU (the ARM
                // driver is incompatible; lavapipe carries it).
                .env("LIBGL_ALWAYS_SOFTWARE", "1")
                .stdout(Stdio::null())
                .stderr(logfile)
                .spawn()
                .map_err(|e| format!("spawn {cell}: {e}"))?;
            let status = loop {
                match child.try_wait().map_err(|e| format!("wait {cell}: {e}"))? {
                    Some(s) => break Some(s),
                    None if started.elapsed() > CELL_TIMEOUT => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                    None => std::thread::sleep(Duration::from_millis(150)),
                }
            };
            let panicked = fs::read_to_string(&log)
                .map(|s| s.contains("panicked"))
                .unwrap_or(false);
            let verdict = match status {
                None => {
                    timeouts += 1;
                    "TIMEOUT"
                }
                Some(_) if panicked => {
                    panics += 1;
                    "PANIC"
                }
                Some(s) if s.success() && png.exists() => "ok",
                Some(_) => {
                    fails += 1;
                    "fail"
                }
            };
            println!("  {verdict:>7}  {route} @ {size}");
            table.push_str(&format!("| {route} | {size} | {verdict} |\n"));
        }
    }
    let report = outdir.join("sweep.md");
    fs::write(&report, &table).map_err(|e| format!("write {}: {e}", report.display()))?;
    println!("── report: {} ──", report.display());
    if panics + timeouts + fails > 0 {
        Err(format!(
            "{panics} PANIC · {timeouts} TIMEOUT · {fails} fail — see {}",
            report.display()
        ))
    } else {
        Ok(())
    }
}

/// `cargo xtask ai-catalog refresh` — replace the vendored ACP registry with
/// the live one (AH1a, chat plan §4.8.2 rule 1).
///
/// The app never fetches the registry; it reads only the copy compiled into
/// `dpl-ai-core`. This task downloads the live index once, proves the AI
/// catalog still parses with it, then writes the bytes and their sha256 into
/// the repo. The PR that carries the diff is the review.
fn ai_catalog(arguments: &[String]) -> Result<(), String> {
    const SOURCE: &str = "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json";
    if arguments.first().map(String::as_str) != Some("refresh") {
        return Err("usage: cargo xtask ai-catalog refresh".into());
    }
    let dir = workspace_root().join("crates/ai/core/catalog");
    let vendored = dir.join("acp-registry.json");
    let overlay_path = dir.join("devpulse.json");
    let download = dir.join("acp-registry.json.download");
    // curl, with arguments as a list (never a shell). It ships with Windows
    // 10+ and every Linux the lanes run.
    let status = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--max-time", "60", "--proto", "=https", "--output"])
        .arg(&download)
        .arg(SOURCE)
        .status()
        .map_err(|error| format!("curl could not start: {error}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&download);
        return Err(format!("downloading {SOURCE} failed ({status})"));
    }
    let fresh = std::fs::read_to_string(&download)
        .map_err(|error| format!("reading the download: {error}"))?;
    let overlay = std::fs::read_to_string(&overlay_path)
        .map_err(|error| format!("reading {}: {error}", overlay_path.display()))?;
    let old = dpl_ai_core::catalog::parse(dpl_ai_core::catalog::ACP_REGISTRY, &overlay)?;
    let new = match dpl_ai_core::catalog::parse(&fresh, &overlay) {
        Ok(new) => new,
        Err(error) => {
            let _ = std::fs::remove_file(&download);
            return Err(format!(
                "the live registry no longer fits the AI catalog: {error}"
            ));
        }
    };
    let sha256 = dpl_tools_deps::sha256_file(&download)
        .map_err(|error| format!("hashing the download: {error}"))?;
    let fetched = today_utc();
    let updated = overlay
        .replacen(
            &format!("\"sha256\": \"{}\"", old.pin.sha256),
            &format!("\"sha256\": \"{sha256}\""),
            1,
        )
        .replacen(
            &format!("\"fetched\": \"{}\"", old.pin.fetched),
            &format!("\"fetched\": \"{fetched}\""),
            1,
        );
    std::fs::rename(&download, &vendored)
        .map_err(|error| format!("replacing {}: {error}", vendored.display()))?;
    std::fs::write(&overlay_path, updated)
        .map_err(|error| format!("writing {}: {error}", overlay_path.display()))?;

    let ids = |catalog: &dpl_ai_core::catalog::Catalog| -> std::collections::BTreeSet<String> {
        catalog
            .entries
            .iter()
            .map(|entry| entry.id().0.to_owned())
            .collect()
    };
    let (before, after) = (ids(&old), ids(&new));
    println!("ai-catalog: {} AIs, was {}", after.len(), before.len());
    for added in after.difference(&before) {
        println!("  + {added}");
    }
    for removed in before.difference(&after) {
        println!("  - {removed}");
    }
    println!("ai-catalog: pinned sha256 {sha256}, fetched {fetched}. Review the diff in a PR.");
    Ok(())
}

/// Today's date (UTC) as `YYYY-MM-DD`, from the system clock alone.
fn today_utc() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() / 86_400);
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The calendar date `days` after 1970-01-01: Howard Hinnant's
/// civil-from-days, for the proleptic Gregorian calendar.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let task = arguments.next().unwrap_or_else(|| "green".into());
    let arguments = arguments.collect::<Vec<_>>();
    let result = match task.as_str() {
        "green" => green(),
        "sweep" => sweep(&arguments),
        "docs-status" => docs_status(),
        "structure" => structure_audit(),
        "contracts" => contracts_audit(),
        "upgrade-slides" => upgrade_slides(arguments.first().map(String::as_str)),
        "upgrade-episodes" => upgrade_episodes(&arguments),
        // Standalone prints the depth RULE beside each pool — `green` prints
        // only the counts, so the gate stays one screen.
        "coverage" => coverage_audit(true),
        // Runnable alone so the check can be PROVEN to fail — a gate nobody
        // has watched fail is a gate nobody should trust.
        "smoke" => smoke_audit(),
        // Runnable alone so the check can be PROVEN to fail — the whole point
        // is that it catches what three commits already got wrong.
        "lock" => lock_audit(),
        // Runnable alone, and `--bless` rewrites the baseline: counts may only
        // go down (docs/design/drift-baseline.tsv).
        "drift" => drift::drift(&arguments),
        "stage-tool-deps" => stage_tool_dependencies(&arguments),
        "stage-roots" => stage_roots(&arguments),
        "move-library" => move_library(&arguments),
        "adopt-tool" => adopt_tool(&arguments),
        "vendor-schema" => vendor_schema(&arguments),
        "ai-catalog" => ai_catalog(&arguments),
        "update-tool-deps" => update_tool_dependencies(&arguments),
        // The dev run (R278): develop on a running
        // debug app, not only the release exe.
        "dev" => dev(&arguments),
        "baseline" => baseline::run(&arguments),
        // The coding AIs' hooks, ledgers, saved chats and Cursor pointers
        // (`.ai/README.md`).
        "ai" => ai::run(&arguments),
        // The private forge lane's verdict on a commit
        // (docs/runbook/ci-runners.md, "Forge CI").
        "forge-status" => forge::run(&arguments),
        // DevPULSE's own backend on this computer (plan `backend-postgres`).
        "backend" => backend::run(&arguments),
        "fix" => run("fmt", &["fmt", "--all"]).and_then(|()| {
            run(
                "clippy --fix",
                &[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--fix",
                    "--allow-dirty",
                ],
            )
        }),
        other => Err(format!(
            "unknown task \"{other}\" — tasks: green, sweep, docs-status, structure, coverage, smoke, lock, stage-tool-deps, stage-roots, move-library, adopt-tool, update-tool-deps, vendor-schema, ai-catalog, dev, baseline, ai, forge-status, backend, fix"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod ai_catalog_tests {
    use super::today_utc;

    #[test]
    fn today_is_a_real_iso_date() {
        let today = today_utc();
        let parts: Vec<u32> = today.split('-').map(|p| p.parse().unwrap()).collect();
        assert_eq!(today.len(), 10, "{today}");
        assert!(parts[0] >= 2026 && (1..=12).contains(&parts[1]) && (1..=31).contains(&parts[2]));
    }
}

#[cfg(test)]
mod source_entry_tests {
    use super::{rewrite_source_entry, SourceEntry};
    use std::path::Path;

    const SOURCES: &str = "schema = 1\n\n# the operator's note\n\n[[dependency]]\nid = \"codex\"\nfamily = \"provider\"\nversion = \"0.145.0-alpha.18\"\ntarget = \"x86_64-pc-windows-msvc\"\nsource = \"D:/depot/codex/0.145.0-alpha.18/codex.exe\"\n\n[[dependency]]\nid = \"grok\"\nfamily = \"provider\"\nversion = \"0.2.112\"\ntarget = \"x86_64-pc-windows-msvc\"\nsource = \"D:/depot/grok/0.2.112/grok.exe\"\n";

    #[test]
    fn adopting_rewrites_only_its_own_entry_and_keeps_comments() {
        let rewritten = rewrite_source_entry(
            SOURCES,
            &SourceEntry {
                id: "codex",
                target: "x86_64-pc-windows-msvc",
                version: "0.163.0",
                source: Path::new("D:/depot/codex/0.163.0"),
                entrypoint: Some(Path::new("codex.exe")),
            },
        )
        .expect("rewritten");
        assert!(rewritten.contains("# the operator's note"));
        assert!(rewritten.contains("version = \"0.163.0\"\ntarget = \"x86_64-pc-windows-msvc\"\nsource = \"D:/depot/codex/0.163.0\"\nentrypoint = \"codex.exe\""));
        assert!(
            rewritten.contains("source = \"D:/depot/grok/0.2.112/grok.exe\""),
            "grok is untouched"
        );
        assert!(!rewritten.contains("0.145.0-alpha.18"));
    }

    #[test]
    fn a_single_executable_is_named_by_its_source_alone() {
        let rewritten = rewrite_source_entry(
            SOURCES,
            &SourceEntry {
                id: "grok",
                target: "x86_64-pc-windows-msvc",
                version: "1.0.116",
                source: Path::new("D:/depot/grok/1.0.116/grok.exe"),
                entrypoint: None,
            },
        )
        .expect("rewritten");
        assert!(rewritten.ends_with("version = \"1.0.116\"\ntarget = \"x86_64-pc-windows-msvc\"\nsource = \"D:/depot/grok/1.0.116/grok.exe\"\n"));
        assert!(!rewritten.contains("entrypoint"));
        assert!(rewritten.contains("0.145.0-alpha.18"), "codex is untouched");
    }

    #[test]
    fn a_tool_that_is_not_listed_is_an_error() {
        assert!(rewrite_source_entry(
            SOURCES,
            &SourceEntry {
                id: "claude",
                target: "x86_64-pc-windows-msvc",
                version: "2.1.296",
                source: Path::new("D:/depot/claude"),
                entrypoint: Some(Path::new("claude.exe")),
            },
        )
        .is_err());
    }
}

#[cfg(test)]
mod dev_tests {
    use super::{dev_app_args, dev_library_note};
    use std::path::PathBuf;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_bare_dev_run_names_no_library_and_opens_the_registered_one() {
        let args = dev_app_args(&[]);
        assert!(args.is_empty(), "no --content-root is added");
        let registered = Ok(PathBuf::from("D:/lib/library"));
        assert_eq!(
            dev_library_note(&args, false, &registered),
            format!("library {}", PathBuf::from("D:/lib/library").display())
        );
        let none = Err("No library is set up on this computer yet".to_owned());
        assert_eq!(
            dev_library_note(&args, false, &none),
            "no library open yet (No library is set up on this computer yet): the app opens one itself, or says why"
        );
    }

    #[test]
    fn flags_after_the_separator_pass_through_as_given() {
        let args = dev_app_args(&strings(&["--", "--window", "1600x900"]));
        assert_eq!(args, strings(&["--window", "1600x900"]));
    }

    #[test]
    fn a_drill_scratch_root_always_wins() {
        let registered = Ok(PathBuf::from("D:/lib/library"));
        let named = dev_app_args(&strings(&["--", "--content-root", "S:/scratch"]));
        assert_eq!(named, strings(&["--content-root", "S:/scratch"]));
        assert_eq!(
            dev_library_note(&named, false, &registered),
            "scratch library S:/scratch"
        );
        let joined = dev_app_args(&strings(&["--content-root=S:/scratch"]));
        assert_eq!(
            dev_library_note(&joined, false, &registered),
            "scratch library S:/scratch"
        );
        let from_env = dev_app_args(&strings(&["--", "--ledger"]));
        assert_eq!(
            dev_library_note(&from_env, true, &registered),
            "scratch library from CONTENT_ROOT"
        );
    }
}

#[cfg(test)]
mod coverage_tests {
    use super::{const_name, has_dynamic_call, unknown_motion_refs};

    /// The const derivation must mirror `coldlight/build.rs:84` exactly —
    /// `ident(name) = name.replace('-', "_")`, then uppercased. If build.rs
    /// ever changes it, every reach number here silently goes to zero.
    #[test]
    fn const_names_mirror_the_design_build() {
        assert_eq!(const_name("enter-rise", ""), "ENTER_RISE");
        assert_eq!(const_name("spring-soft", "EASE_"), "EASE_SPRING_SOFT");
        assert_eq!(const_name("teal-accent", "R_"), "R_TEAL_ACCENT");
    }

    /// THE FALSE-POSITIVE GUARD. A grep for `cl::motion::[A-Z_]*` reports
    /// `cl::motion::M` — a module alias, not an effect. Matches are only
    /// trusted after intersecting with the authored id set; whatever is left
    /// is an UNKNOWN REF, which is its own signal rather than a fake effect.
    #[test]
    fn a_module_alias_is_never_mistaken_for_an_effect() {
        let known = vec!["ENTER_RISE".to_string()];
        let src = "let fx = cl::motion::ENTER_RISE; use cl::motion::M;";
        assert_eq!(unknown_motion_refs(src, &known), vec!["M".to_string()]);
    }

    /// THE UNPROVABLE GUARD. A pool reached only through a computed id must
    /// never be reported DEAD — an instrument that is confidently wrong is
    /// worse than none, because it gets trusted.
    #[test]
    fn a_computed_lookup_is_unprovable_not_dead() {
        assert!(has_dynamic_call("let p = preset(id);", &["preset("]));
        assert!(has_dynamic_call("preset(&chosen)", &["preset("]));
        // Every call site a literal => the scan CAN follow it; nothing is
        // excused as unprovable.
        assert!(!has_dynamic_call(
            "let p = preset(\"neon-intro\");",
            &["preset("]
        ));
    }
}
