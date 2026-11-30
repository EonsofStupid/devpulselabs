# R314/R315 — RS2: a clean second copy, the Providers list, ARM

## Done so far

- **RS1 landed (#337).** `main` was green on Windows and Linux; the release
  exe was rebuilt (`509d675`).
- **R315 recorded:** it must run on Windows and on the operator's GB10 (ARM
  Linux). The plan gained §4.6b.
- **RS2 built on `feat/rs2-clean-second-copy`:**
  - **The estate:** `OpenError::InUse`, then the second window's own temp
    estate and the `SecondWindow` banner.
  - **The seam:** a free port when its usual one is taken.
  - **`dpl_roots::turn`:** the index and both chat stores take turns between
    windows; a busy index is never quarantined.
  - **The chords:** owned by one window (`ShortcutClaim`).
  - **The ledger:** segments claimed with `create_new`.
  - **The Providers list:** ordered, folded and scrolling.
  - **ARM:** the `green-linux-arm` lane, and the show finding its display on
    Linux.
- **Proof:**
  - two release copies on one library, both logs clean;
  - the unit tests listed in the plan's §8;
  - `providers-modal` and the RS1 scenarios pass.

## Exact next step

- **Land RS2:** `cargo green`, PR, merge.
- **Read `main`'s run.** It is the ARM lane's first run on `main`: a red
  lane is the next work.
- **Rebuild the release exe.**
- **Then the Moments plan:** a tap plays a moment that opens into a modal;
  stage cues advanced by clicks; drag and drop on the live stage. Ask its
  questions directly.

## Landmines

- egui `Area` content gets only last frame's size. A `ScrollArea` inside
  one needs `min_scrolled_height`, or it clamps and never grows.
- eframe cannot photograph the main window while a child viewport is open.
  Give a scenario a chat-free setup when it does not need chat.
- On Linux, winit and xcap number displays differently, so never assume an
  xcap index is a `with_monitor` index there.
- A second window's estate lives in the system temp folder
  (`devpulselabs-second-window/estate-<pid>`), and is removed only at that
  window's next start under the same pid.
- Publishing the ARM nightly (`gh workflow run nightly`) is outward-facing:
  ask first.

## Verify commands

```sh
env -u ASSETS_ROOT -u USERDATA_ROOT CONTENT_ROOT=<scratch>/content \
  cargo test -p dpl-roots -p dpl-index -p dpl-estate -p dpl-seam \
  -p dpl-ledger -p dpl-engine-steps -p dpl-shell -p dpl-hub-present
cargo build --release -p devpulselabs -p dpl-lottie-render
# two copies on one scratch library: the scratchpad's second_launch.ps1
target/release/eguipilotai.exe test devpulse-windows \
  tests/eguipilotai/providers-modal.toml status-providers
cargo green
```
