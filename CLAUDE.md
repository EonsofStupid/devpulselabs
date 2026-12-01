# DevPULSE Labs — agent operating contract

Before planning or editing: `cargo xtask baseline check` must fetch and pass.
Before a new milestone: `cargo xtask baseline start` must also pass (clean and
equal to remote main). Finish and merge current work first; preserve drafts
when reconciling. Repeat the check before delivery. See `AGENTS.md`.

All specific 

Read `docs/status.md` FIRST — where we are (now, known broken, next). Then
`docs/requirements.md` — the operator's words, verbatim; nothing else is
built. Then `docs/README.md` — the map: which ONE doc is the truth for each
subject. Default ops: Claude skill `milestone-loop` + Cursor skill
`session-os` (same loop; different surfaces).

## The one checkout

This is THE checkout (`D:\projects\devpulselabs`), on `main` — operator
ruling 2026-10-10. It holds the operator's library (`content/` at the repo
root — operator data, see below), its `.userdata/`, and the staged depot. The
clone at `D:\localdev\devpulselabs` is NOT used (empty library); never work
in it, never delete it.

**Dev practice** (operator, 2026-10-13, R278: *"I was wrong to only expect
the binary we must adopt proper dev practices running it while we dev and
focus on all incomplete first that get full testing"*):
- Develop on a **dev run** of the app, with the helpers and the depot beside
  the debug exe and the operator's library open (`cargo xtask dev`). Do not
  develop only against the release exe.
- **Incomplete work comes first**, each piece with full testing (unit tests
  plus real-run drills), before anything new.
- The operator double-clicks `target\release\devpulselabs.exe`, so a pass
  still lands with that exe rebuilt and its mtime moved.

The tool depot is staged beside it from
`dptools-deps/sources.local.toml` (gitignored) via
`cargo xtask stage-tool-deps <new root>`; the depot source is
`D:\projects\dptools-deps` (inventory row 56).

## Non-negotiable laws

- **Plan before code** (docs/plans/<pass>.md, 7 sections + §8 evidence).
  Ground-truth by reading the real files in-session; never code from memory.
- **One truth** (operator, 2026-10-12: *"STOP PARALLEL STOP LEAVING OLD STOP
  DOING LEGACY … IT IS ALL ONE"*):
  - one doc per subject, listed in `docs/README.md`;
  - an operator quote lives only in `docs/requirements.md`, and other docs
    cite its R-id;
  - a replaced doc or code path is deleted in the same PR, never left
    marked "superseded";
  - a pass plan is deleted when it lands (its evidence lives in the PR and
    `status.md`).
  - Deleted docs stay readable at `git show docs-history-2026-10-12:<path>`.
- **PRs, not direct pushes**: branch → `gh pr create` → merge. Pre-release
  means move fast, not push blind.
- **One milestone, one PR, one CI run** (R296): push the branch as often as
  needed, because CI only runs once a PR exists. Open the PR when the
  milestone is complete, with its docs, rulings and status inside it. A
  status note, a one-line fix or a single dependency bump rides with the
  milestone it belongs to, never its own PR. Keep one PR open at a time, so
  a merge never forces another PR to rebuild. The gate itself is never
  reduced to save time.
- **Merge on the local gate** (R304, until the first official release):
  `main` is unprotected. Once the full `cargo green` passes on this
  machine, merge the milestone's PR at once with
  `gh pr merge <n> --squash --delete-branch`; do not wait for the hosted
  lanes. All three hosted lanes still run on the PR and again on `main` after the
  merge. Read `main`'s run (`gh run list --branch main --limit 1`); a red
  lane is the next work, ahead of anything new. The local gate proves
  only this machine's OS: #139 broke Windows (unconditional x11rb →
  `xcb.lib`) and #142 broke Linux (clippy in a linux-only file), so take
  extra care with platform-only files. Corollary: before authoring any
  fix, `gh pr list` — parallel sessions fix the same defect (it happened
  twice in one hour); an open PR for the defect means adopt it, not
  duplicate it.
- **The product is the EXPERIENCE, not the feature list.** Layman-friendly,
  touch-first, tooltips on controls, finesse. A pass that works but looks/
  feels worse than the old app (`D:\localdev\review-archive\devpulse labs`, READ-ONLY
  reference) is a regression. The experience inventory (docs/plans/
  experience-inventory.md, once authored) gates UI passes.
- **Proof on the real exe**: `cargo green` (fmt+clippy+tests+release build),
  then drills/screenshots. Screenshots at REAL window sizes
  (`--window <w>x<h>`), never only maximized — the footer bug hid there.
- `/content` is gitignored operator data: never commit, never author into,
  never delete. Sources are never mutated (flatten/captures file NEW).
- No `#[allow]` attributes; no re-export shims on moves; ffmpeg is a
  subprocess, never a crate dep (ADR-009).
- **Structure is law**: `docs/design/architecture.md` (layer stack, dep
  ceilings, named exceptions, new-crate checklist) is enforced by the
  `structure` phase of `cargo green` — amend the doc AND the audit table
  in `crates/xtask/src/main.rs` in the SAME commit.
- Proof-shot exe runs are SEQUENTIAL (parallel runs corrupted the index).

## Commands

- Gate: `cargo green` · exe: `cargo build --release -p devpulselabs -p dpl-lottie-render`
  (the Lottie render helper ships BESIDE the exe — the façade spawns it, ADR-009)
- Dev run: `cargo xtask dev [-- <app flags>]`.
  - It builds the debug app with `dpl-lottie-render` and `dpl-coach-overlay`,
    and stages the depot into `target\debug` on the first run.
  - It launches the app detached on the operator's library and exits; the
    log is `target\debug\dev-run.log`.
  - Proof and drill runs pass a scratch `--content-root`, which always wins.
- Portable library: `cargo xtask stage-roots <program-dir> <existing-library>`
  writes `roots.toml` only when absent and the library has a valid
  `library.json`. It does not migrate the legacy operator tree. First
  launch without configuration asks where the library should live.
  - The workspace test phase of `cargo green` supplies private scratch roots
    under `target/gate-tests`. Direct consumer `cargo test` commands must
    set `CONTENT_ROOT` to a disposable absolute scratch content folder;
    clear or redirect `ASSETS_ROOT` and `USERDATA_ROOT` as well. No test
    should discover the operator's library implicitly.
- The pre-push hook (`.githooks/pre-push`; fresh clones run
  `git config core.hooksPath .githooks` once) runs formatting and clippy
  only (R295). Never bypass it with --no-verify. The full gate, `cargo
  green`, runs on both hosted lanes for every PR (see CI below).
- Never share one `CARGO_TARGET_DIR` between worktrees of this repo: cargo
  reuses another branch's compiled crates and reports false errors.
- Harness flags (ground-truthed vs `crates/app/src/main.rs` 2026-07-27):
  `--screenshot <png> --shot-frame <n> --route <hub/sub> --focus <id>
  --lib-section <slug> --author-editor --author-layout <id> --author-container <kind>
  --author-draft <n> --card-tab <slug>
  --window <w>x<h> --mood 0 --viziwiz --viziwiz-snap --present <id> --run-lesson <id>
  --presenter-drill <n> --displays <Name:WxH@X,Y[*];…> --session-drill <s> --steps-hotkey-drill
  --video-drill <s> [--video-format <f>] [--video-audio <mode>] --open-rail <hub>
  --open-episode <e> --open-session <s> --open-replay <rel>
  --clone-seed <seed> <show> <ep> --import-drill <dir> --add-location <dir>
  --save-comp <name> --export-guide <guide-rel> [<session-rel>]
  --steps-drill <n> --make-slide <asset-rel> --lottie-import <file>
  --inspector --preset <id> --preview-drill
  --fx-drill <clip-rel> <fx-rel> --l4-drill --mblur-drill
  --run-workflow <id> --dry-run-workflow <id> --brainstorm-drill <scaffold>
  --chat-open --chat-authored --chat-proof <mode>
  --seam-port <n> --no-seam --ledger --ai-backfill --bring-in --content-root <path>` (also honored as the
  `CONTENT_ROOT` env; drill scratch roots use either; `DPL_LEDGER=1` also
  enables the signal ledger)
- EguiPilotAI: `cargo build --release -p egui-pilot-ai-cli` + devtools exe
  `cargo build -p devpulselabs --features eguipilotai-devtools`; then
  `target\release\eguipilotai.exe doctor | inspect devpulse-windows pixvix`.
  Kill any orphaned `devpulselabs` process after CLI runs.

## CI (public repository — GitHub-hosted runners)

- The operator authorized public visibility on 2026-10-30. The three lanes
  in `.github/workflows/green.yml` (Windows, Linux x86_64, and Linux aarch64
  for the operator's GB10, R315) use GitHub-hosted runners. Public visibility
  does not change `LICENSE` or the policy against outside contributions.
- **Never connect a self-hosted runner to this public repository's
  `pull_request` workflows.** The public transition requires deregistering
  this repository's estate runners before changing visibility. Keep those
  registrations absent; guest files and neighboring repositories' runners
  are not removed. See `docs/runbook/ci-runners.md` for the current policy
  and historical estate recovery instructions.
- The toolchain is pinned by `rust-toolchain.toml` (1.97.1 since #177), so
  an image's preinstalled Rust cannot silently become the lane's compiler.
- `concurrency: cancel-in-progress` supersedes a stale run when a PR is
  updated; every `main` commit's run completes.
- `main`'s protection (R304) only blocks force pushes and branch deletion.
  It requires no PR, checks or review, and binds no admin rules. Work still
  lands by PR; GitHub deletes the branch on merge.
- Nightly builds are manual (R295): `gh workflow run nightly` publishes the
  rolling `nightly` release.
- Workflow tokens have read-only default permissions and cannot approve
  PRs. All external fork contributors require workflow approval. Report
  suspected vulnerabilities through the private route in `SECURITY.md`.

## Session end (every session, no exceptions)

1. Land a finished milestone on `main` via PR; push an unfinished one to its
branch and say so in `docs/status.md`. 2. Rebuild `target\release\
devpulselabs.exe` HERE and verify mtime. 3. Rewrite `docs/status.md` (now /
known broken / next — rewritten, never appended).
