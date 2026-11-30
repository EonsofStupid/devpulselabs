# R314 — the truth report, and RS1: run a show on any screen

## Done so far

- **Truth and build (#336).**
  - Every PR merged on green.
  - `main` green on both hosted lanes.
  - The release exe rebuilt from `main`.
  - 53 of 70 scenarios passed on fresh libraries, and the 17 failures were
    classified.
- **The failures, explained (R314's "why are these not working"):**
  - **A second copy:** collides on the estate (`FjallError: Locked`), on
    port 7341, on the capture-shortcut hook, and on the index, which has no
    lock between processes and is quarantined on an unexpected error.
    Reproduced with two release exes on one scratch library.
  - **The Providers list:** runs off the window (whole catalog, no scroll).
  - **EguiPilotAI cannot photograph a child viewport** (immediate or
    deferred).
  - **Lesson rows keyed by title:** the debug-build crash.
- **R314 recorded, with its rulings.** The plan `run-on-any-screen.md` was
  approved: RS1 then RS2; the teleprompter stays its own window; no Settings
  page.
- **RS1 built on `feat/present-big-screen`.** What it does is in `status.md`
  and the PR.
  - 19 of 19 scenarios in their documented chains pass on fresh libraries.
  - Unit tests pass.

## Exact next step

RS2 of `docs/plans/run-on-any-screen.md` (§4.6, §4.7):

- **The estate:** a temporary one for the second copy, plus a notice.
- **The seam:** a free port.
- **The index and the AI stores:** a lock between processes (the chat
  projects' lease style), and no quarantine while busy.
- **The capture shortcuts:** owned by one copy, through a lock file.
- **The ledger:** segments named per copy.
- **The Providers list:** signed in first, a "More AIs (N)" fold, scrolling.

Proof: two copies of the release exe on one scratch library, both logs
clean, and the second copy's notice in a screenshot.

## Landmines

- A real Run on this laptop (one display) takes the whole screen: don't, while
  the operator may be using it. Scenarios pass `--displays`, which opens the
  show as an ordinary window.
- EguiPilotAI presses only named keys (`arrow-right`, `space`…), not letters.
  WASD is proven by the deck's unit test.
- Scenario chains share libraries. Run them in the fixtures' documented order
  after moving the library aside (the scratch runner's `clear:<root>`).
- A cold first launch can sit about 25 s before the AI checks finish. The
  pilot's 30 s handshake can time out on the first run after a build; rerun.
- `env -u ASSETS_ROOT -u USERDATA_ROOT CONTENT_ROOT=<scratch>` for a direct
  `cargo test`; empty values panic in `dpl_roots`.
- Every new harness flag must be listed in CLAUDE.md, or the structure audit
  fails.

## Verify commands

```sh
env -u ASSETS_ROOT -u USERDATA_ROOT CONTENT_ROOT=<scratch>/content \
  cargo test -p dpl-hub-present -p dpl-deck -p dpl-hub-workbench
cargo build -p devpulselabs --features eguipilotai-devtools
target/release/eguipilotai.exe test devpulse-windows \
  tests/eguipilotai/rs-two-screens.toml present-two-screens
cargo green
```
