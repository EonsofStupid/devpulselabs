# DevPULSE Labs — Pure Rust. The Contract.

All UI is driven by Rust. There is no webview, no JS, no second language, no
IPC boundary. Signals are Rust enums on tokio channels; rustc is the type
system, end to end.

EguiPilotAI's canonical architecture is `docs/plans/eguipilotai.md`. Its
private inherited-pipe control channel is the ratified test/devtools-only
exception to the no-IPC production law. It must remain feature-gated; normal
production builds contain no runtime endpoint or MCP server.
Implementation order is `docs/plans/eguipilotai-v1-delivery.md`; current
evidence, gaps, and the DevPULSE census are indexed at
`docs/research/eguipilotai/README.md`.

Chat's named provider adapters are the only ratified **production-process**
exception to the no-IPC law. The exact allowed boundary, launch gates, and
forbidden behavior are canonical in
`docs/plans/chat-provider-runtime-adr.md`; no generic command runner or
credential-handling path is permitted.

`dpl-coach-overlay` is the ratified **devtools-only** process exception for
foreign/whole-monitor coach chrome (`docs/plans/coach-overlay-adr.md`).
Normal production builds contain no overlay endpoint; C2b lands behind the
same discipline as EguiPilot's inherited pipe.

Chat's primary UI is an independent native peer window, never a hub route.
Chat is built natively in THIS repo from the operator's own quoted
requirements — never copied from, linked to, or run beside chatmaton,
automaton or Shippin (operator ruling 2026-10-10). The canonical program is
`docs/plans/chat-native-program.md`. The earlier chat visions were deleted
(readable at `git show docs-history-2026-10-12:<path>`): a chat item counts
only where `docs/requirements.md` carries the operator's words.
Anything reaching outside this repo must be listed in
`docs/plans/external-reach-inventory.md` for operator confirmation first.

## The milestone loop (every agent)

Before planning or editing, run `cargo xtask baseline check`. It fetches actual
remote main and refuses a stale/diverged checkout or failed fetch. Preserve and
reconcile existing work on failure; never reset it. Before a NEW milestone run
`cargo xtask baseline start`: the prior milestone must be merged, the checkout
fast-forwarded to remote main, and the working tree clean. A passing `check`
allows continuing an existing milestone, not starting another. Run `check`
again before delivery. Finish with local main equal to freshly fetched remote
main and no outstanding milestone PR. Cached remote refs are not evidence.
A checkout marked retired (`git config --local dpl.retiredCheckout "<note>"`)
is refused by both commands; work in THE checkout instead.

Read `docs/status.md` FIRST — where we are (now, known broken, next). Then
`docs/requirements.md` — the operator's words, verbatim; nothing else is
built. Then `docs/README.md` — the map: which ONE doc is the truth for each
subject.

One loop, every host: the skill `milestone-loop`. Its skills, agents, hooks
and ledgers live once in `.ai/` (`.ai/README.md`). Claude Code loads `.ai/`
as the plugin `devpulse`; Cursor reads the pointers `cargo xtask ai sync`
writes into `.cursor/`; Codex reads this file and the hooks `sync` writes
into `.codex/`.

Journal at about 75–85% context or at the end of a cut. After a compact or
clear, trust `status.md` and the newest journal over chat memory. The ops
ledger is not the product `dpl-ledger`. The loop contracts are the skills
themselves.

## The one checkout

This is THE checkout (`D:\projects\devpulselabs`), on `main` — operator
ruling 2026-10-10. It holds the operator's library and the staged depot.
The library is still the old layout (`content/`, `assets/` and `.userdata/`
at the repo root; operator data, see below) until the app's first start on
this computer brings it into `library/` by itself, a copy (M8,
`plans/organize-code-and-data.md` §4.4; since 2026-12-16 with no question).
The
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

## Laws

1. **Plan before code.** Every pass has a plan in `docs/plans/<pass>.md` (7
   sections + §8 evidence). Ground-truth by reading the real files
   in-session; never code from memory. Reality contradicting the plan stops
   the pass — amend, then continue.
2. **Test the real artifact.** The exe proves itself: `cargo run -- --screenshot
   out.png` boots the real app, captures its own window, exits. Unit tests for
   logic; the screenshot for pixels. No claim without one of the two.
3. **Hyper-modular colocation.** One concern = one crate. Hubs are crates.
   Cross-crate access is public API only.
4. **Registry over enumeration.** New hub = implement `Hub`, one line in
   `app/main.rs`. The shell never names hubs. Unknown → degrade, never crash.
5. **No bare strings for identity.** `HubId`/`SubId` newtypes, declared once as
   consts in the owning crate.
6. **ColdLight is authored once.** Tokens come from the JSON source (prior
   repo); `crates/coldlight` is the generated Rust target (hand-seeded P0).
   The paint vocabulary: crisp edges, gradient tint, black diffusion scatter —
   never backdrop blur.
7. **Never delete content; copy, never move; never clobber.** Carried verbatim.
8. **ffmpeg is a subprocess, never a crate dep** (ADR-009, still law). The
   WiredFRONT editor's truth is the doc `docs/README.md` names for it.

## Non-negotiable laws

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
  reference) is a regression. The experience inventory
  (`docs/plans/experience-inventory.md`) gates UI passes.
- **Proof on the real exe**: `cargo green` (fmt+clippy+tests+release build),
  then drills/screenshots. Screenshots at REAL window sizes
  (`--window <w>x<h>`), never only maximized — the footer bug hid there.
- `/content` is gitignored operator data: never commit, never author into,
  never delete. Sources are never mutated (flatten/captures file NEW).
- No `#[allow]` attributes; no re-export shims on moves.
- **Structure is law**: `docs/design/architecture.md` (layer stack, dep
  ceilings, named exceptions, new-crate checklist) is enforced by the
  `structure` phase of `cargo green` — amend the doc AND the audit table
  in `crates/xtask/src/main.rs` in the SAME commit.
- **Where every new thing goes**: `.ai/patterns/`, the golden patterns,
  one per boundary (code defines kinds, data declares instances). A new
  domain built on a pattern ships with zero new exceptions.
- **Developer-only code never ships**: it lives in `crates/devtools/<tool>`
  as `dpl-dev-<tool>` (architecture §1, devtools). No product crate depends
  on it, except the app through its optional devtools feature, and the
  `structure` phase proves the release build links none of it.
- Proof-shot exe runs are SEQUENTIAL (parallel runs corrupted the index).

## Commands

- Gate: `cargo green` · exe: `cargo build --release -p devpulselabs -p dpl-lottie-render`
  (the Lottie render helper ships BESIDE the exe — the façade spawns it, ADR-009)
- Dev run: `cargo xtask dev [-- <app flags>]`.
  - It builds the debug app with `dpl-lottie-render` and `dpl-coach-overlay`,
    and stages the depot into `target\debug` on the first run.
  - It launches the app detached and exits; the log is
    `target\debug\dev-run.log`.
  - It names no library. The app opens the one this computer has registered
    (the program folder's `roots.toml`, else this computer's
    `libraries.json`; M8), like the release exe, and the line it prints
    says which.
  - Proof and drill runs pass a scratch `--content-root`, which always wins.
    A drill without a seam sets a relative `LOCALAPPDATA` (as the
    `st2-portable` and `st3-portable` pilot profiles do), so it never
    writes this computer's list of libraries or the backend's state.
- Portable library: `cargo xtask stage-roots <program-dir> <existing-library>`
  writes `roots.toml` only when absent and the library has a valid
  `library.json`. It does not migrate the legacy operator tree. A program
  folder with no `roots.toml` opens this computer's last library
  (`libraries.json` in the machine-local state folder, M8). A computer that
  has opened none asks nothing: it makes "My library" in the program's own
  `library\` (the project's, for a build), bringing in any old-layout
  folders beside the program first, a copy (`open-and-browse`, #386).
  - The workspace test phase of `cargo green` supplies private scratch roots
    under `target/gate-tests`. Direct consumer `cargo test` commands must
    set `CONTENT_ROOT` to a disposable absolute scratch content folder;
    clear or redirect `ASSETS_ROOT` and `USERDATA_ROOT` as well. No test
    should discover the operator's library implicitly.
- Backend (`plans/backend-postgres.md`): DevPULSE runs its own Postgres
  19 (carried mode, §3.9), the depot tool `postgres` in
  `dptools-deps/sources.local.toml`. The app starts it, shares it between
  windows, starts it again if it stops, and stops it on exit after writing
  the library's `portable.sql`. Its address, secret, data folder and log
  are machine-local (`%LOCALAPPDATA%\DevPULSE\backend\`).
  - `cargo xtask backend up` brings it up and leaves it running;
    `backend down` stops it; `backend status` says whether it answers and
    its schema number. `backend move-to-carried` was the one-time move off
    an installed server (DevPULSE's schemas only, every table counted).
  - `cargo green` runs the backend tests on a real Postgres: a CI lane's
    `DPL_TEST_BACKEND`, else this computer's own, started for the run and
    stopped after. The carried test also runs the depot's binaries
    (`DPL_TEST_POSTGRES_BIN`, taken from the depot sources on this computer).
    Each test makes its own scratch database. No reachable Postgres fails
    the gate; the tests never skip. A direct `cargo test` of `dpl-backend`
    needs `DPL_TEST_BACKEND` (`postgres://user:password@host:port/database`),
    and on Windows `DPL_TEST_POSTGRES_BIN`.
  - A drill that must not touch the operator's records sets
    `DPL_BACKEND_HOME` to a scratch folder holding its own `backend.json`.
    `cargo xtask backend scratch <dir>` makes that folder and a scratch
    database on this computer's backend; `cargo xtask backend drop <dir>`
    removes both (it refuses anything that is not a scratch database).
  - `cargo xtask backend carry-ai <ai-folder>` is the one-time move of the
    AI stores from their old Turso files (BE2). It reads a copy, adds only
    what the backend lacks, checks every moved row, and leaves the files as
    they were. A second run moves nothing.
- The pre-push hook (`.githooks/pre-push`; fresh clones run
  `git config core.hooksPath .githooks` once) runs formatting and clippy
  only (R295). Never bypass it with --no-verify. The full gate, `cargo
  green`, runs on all three hosted lanes for every PR (see CI below).
- Never share one `CARGO_TARGET_DIR` between worktrees of this repo: cargo
  reuses another branch's compiled crates and reports false errors.
- Harness flags (ground-truthed vs `crates/app/src/main.rs` 2026-12-21):
  `--screenshot <png> --shot-frame <n> --route <hub/sub> --focus <id>
  --lib-section <slug> --author-editor --author-layout <id> --author-container <kind>
  --author-draft <n> --author-interaction <id> --author-shelf <slug> --card-tab <slug>
  --window <w>x<h> --mood 0 --viziwiz --viziwiz-snap --present <id> --run-lesson <id>
  --presenter-drill <n> --tap <block-id> (repeatable) --displays <Name:WxH@X,Y[*];…> --session-drill <s> --steps-hotkey-drill
  --video-drill <s> [--video-format <f>] [--video-audio <mode>] --open-rail <hub>
  --open-episode <e> --open-session <s> --open-replay <rel>
  --clone-seed <seed> <show> <ep> --import-drill <dir> --add-location <dir>
  --save-comp <name> --export-guide <guide-rel> [<session-rel>]
  --steps-drill <n> --make-slide <asset-rel> --lottie-import <file>
  --inspector --preset <id> --preview-drill
  --fx-drill <clip-rel> <fx-rel> --l4-drill --mblur-drill
  --run-workflow <id> --dry-run-workflow <id> --brainstorm-drill <scaffold>
  --open-production-bible <path>
  --chat-open --chat-authored --chat-proof <mode>
  --seam-port <n> --no-seam --ledger --ai-backfill --content-root <path>` (also honored as the
  `CONTENT_ROOT` env; drill scratch roots use either; `DPL_LEDGER=1` also
  enables the signal ledger)
- EguiPilotAI: `cargo build --release -p egui-pilot-ai-cli` + devtools exe
  `cargo build -p devpulselabs --features eguipilotai-devtools`; then
  `target\release\eguipilotai.exe doctor | inspect devpulse-windows pixvix`.
  Kill any orphaned `devpulselabs` process after CLI runs.
- The coding AIs: `cargo xtask ai hook|emit|sync` runs their hooks, writes
  their ledgers and generates Cursor's pointers (`.ai/README.md`). Its
  `pre-tool-use` hook is the requirements guard: an edit adding lines to
  `docs/requirements.md` needs an approved requirement card carrying them.
- The approval card: when a coding AI needs the operator's approval, it asks
  through `fold_ask` and `fold_final` (MCP server `fold`), and Claude Code's
  permission prompts open the same card. One round's card by hand:
  `cargo run -p dpl-dev-fold -- card <round.json> [--window <w>x<h>]
  [--screenshot <png>]` (`.ai/README.md`, "The approval card"). A round
  can show pictures with pinned notes (R326): show the operator a design
  reference or proof shot through `fold_ask` `pictures`, not a path to
  open by hand; `dpl-dev-fold view <image>…` shows pictures alone.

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
- **The private forge lane** (since 2026-12-03, `docs/runbook/ci-runners.md`,
  "Forge CI"): every branch pushed from THE checkout also runs `cargo green`
  on Linux and Windows on the platinum server, through the pre-push hook and
  the checkout's `forge` remote. The forge is push-only and never mirrors
  GitHub, so no public PR reaches it. `cargo xtask forge-status` reads its
  verdict. It is a signal, not a merge gate (R304).
- Nightly builds are manual (R295): `gh workflow run nightly` publishes the
  rolling `nightly` release.
- Workflow tokens have read-only default permissions and cannot approve
  PRs. All external fork contributors require workflow approval. Report
  suspected vulnerabilities through the private route in `SECURITY.md`.

## The migration pipeline (skills — `.ai/skills/`)

Porting the prior app runs through three skills, in order, each planning then
executing only its own part:

1. **`/port-capture <subsystem>`** — senior-dev audit of the prior repo: full
   capability inventory, disposition table (port-verbatim / reauthor / retire —
   no silent drops), produces the approved plan in `docs/plans/`.
2. **`/egui-build <plan>`** — executes the approved plan; Rust drives (typed ids,
   registry, pool colors, `Fluid::of`, paint vocabulary); mandatory self-review
   pass on the draft before commit.
3. **`/true-verify [routes]`** — the real-artifact gate: tests green, exe
   screenshots per route vs committed baselines in `docs/proof/`, gallery gate,
   and slides-are-blocks/templates enforcement.

## Session end (every session, no exceptions)

1. Land a finished milestone on `main` via PR; push an unfinished one to its
branch and say so in `docs/status.md`. 2. Rebuild `target\release\
devpulselabs.exe` HERE and verify mtime. 3. Rewrite `docs/status.md` (now /
known broken / next — rewritten, never appended).

## Reference

- `docs/README.md` — the map of every doc, and the one truth for each subject.
- The prior app (`D:\localdev\review-archive\devpulse labs`) is the salvage source: engine
  Rust, token JSON, ADRs, research. Read from it; never build on it.
