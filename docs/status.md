---
updated: 2026-11-30
active_lane: rs2-clean-second-copy
dirty: false
---

# Status — where DevPULSE Labs is right now

This page is **rewritten, never appended**. History is `git log`, the PRs,
and the tag `docs-history-2026-10-12`. Read in this order: this page →
[`requirements.md`](requirements.md) (the operator's words) →
[`README.md`](README.md) (the map of every doc).

## Now (2026-11-30)

R314 (2026-11-29) asked why things were not working, ruled that a second
launch may run a second copy if it runs cleanly, and described the show.
R315 (same day): it must run on Windows and on the operator's GB10, which
is ARM Linux. The plan [run on any screen](plans/run-on-any-screen.md) was
approved: RS1, then RS2.

**RS1 landed (#337, `main` green on both lanes).** The show has its own
window, full screen on a display the system reports.
- With one display it runs there.
- With two, the app asks "Show it on the other screen?", with "Remember my
  answer".
- With three or more, the operator picks.
- The app's window stays usable, and the Present page shows what is
  showing.
- W A S D are the arrows; ink is on P; a right click goes back; the keys
  work from the teleprompter's window too.
- Lesson rows are keyed by id.

**RS2 is built** on `feat/rs2-clean-second-copy`, landing as one PR:

- **A second window on the same library runs cleanly, and says so.**
  - A banner under the top bar: "Another DevPULSE window has this library
    open. This one works fully, but won't remember where you were, and the
    Snip shortcuts stay with the other window."
  - It keeps its own estate (not saved), and its seam takes a free port.
  - The index and the two chat stores take turns between windows through a
    lock file (`dpl_roots::turn`). A busy index is never set aside as
    `.corrupt`.
  - The Snip chords belong to one window at a time.
  - Ledger segments are never shared.
- **The Providers list fits the window.**
  - This computer's AIs come first, signed in at the top.
  - The rest of the catalog folds under "More AIs (N)".
  - The list scrolls inside the room above the status bar.
- **ARM (R315):**
  - **A `green-linux-arm` lane:** the full `cargo green` runs on aarch64 for
    every PR and `main` commit.
  - **The show finds its display on Linux.** There winit and xcap number
    displays differently, so the show looks where it landed and tries the
    next number until it is right.

**Evidence:**
- **Two release exes on one scratch library:** the second logged no
  warning or error, and showed the banner.
- **Unit tests** for each piece: estate, seam, turns, index, chords, ledger,
  roster, and display finding.
- **Scenarios:** `providers-modal` passes, failing since #329;
  `rs-two-screens`, `rs-three-screens`, `rl-make` and `rl-run` (+1100)
  still pass.
- **The full gate and the first ARM run:** in the PR.

## Known broken (rechecked 2026-11-29 unless marked)

1. **A cold first launch can sit blank for about 25 seconds** before the AI
   sign-in checks finish. Seen in the release exe's log on 2026-11-29
   (seam up at :44, AI checks logged at :09). A first-run scenario timed out
   waiting for it. New; the cause is not confirmed.
2. **Scenarios are not hermetic.** Chains share scratch libraries under
   `target/eguipilotai/`. They pass in their documented order on fresh
   libraries, and fail when run alphabetically over old state.
3. **EguiPilotAI cannot photograph a child window.** eframe delivers no
   screenshot for an immediate or a deferred viewport. So the chat provider
   scenarios that capture the main window while the chat window is open
   fail (`platform-sees-providers`, `providers-control`). The show's and the
   script's windows are proven through their nodes.
4. **Rescan sees only the top of `content/inbox`** (`scan_inbox`,
   `crates/index/src/lib.rs:465`).
5. **`content/artifacts.db.corrupt`** (2026-07-24). Never delete it. A
   second copy writing the index at the same time may have caused it; since
   RS2 windows take turns, and a busy index is never set aside. Not proven.
6. **The library is about 15 parallel systems**, and four folder walkers
   disagree. Not rechecked.
7. **`promote_asset` could delete a shipped backdrop**
   (`crates/composer/src/import.rs:282`; reached only from a test).
8. **The editor status bar is too short** (`status_h = 58.0`,
   `crates/composer/src/lib.rs:3577`).
9. **A failing Lottie renderer is reopened every frame.**
10. **The release zip ships without the tool depot.**
11. **Codex is not smooth** (verified 2026-10-20): the depot's Codex lacks
    `codex-resources/` and `codex-path/`; unmapped notifications become
    UNKNOWN cards; native resume is written but off.
12. **Lists and data cards paint only their words** until R311 M2–M5.
13. **No engine shows its startup** (R276).
14. **Analytics can write but not query** (no DataFusion).
15. **The UI still states the old split**: "Raw material, never app
    ingredients" and "ADR-010 is this hub's law"
    (`crates/hubs/wiredfront/src/lib.rs:42`, `:1518`).
16. **`cargo green` never builds the devtools feature.**
17. **Orphans:** `dpl-estate`'s `Tree::Docs` and `Tree::Manifest`;
    `dpl-engine-ae` has no dependent.
18. **Chat** (not rechecked): Log in before a project exists reaches "choose
    a project first"; Attach says it is not connected; Grok's crate
    re-exports its runtime from its root; the staged Grok sign-in card does
    not draw (`chat-grok-device-authorization`).

**Fixed:**
- a second copy colliding silently on the estate, the seam's port, the
  index and the capture chords (RS2);
- the Providers list running off the window (RS2);
- the debug app crashing on two lessons with one title (RS1);
- right click opening the navigator instead of going back (RS1);
- the arrow keys doing nothing while the teleprompter's window had focus
  (RS1).

## Plans waiting on the operator

| Plan | State |
|---|---|
| [Run on any screen](plans/run-on-any-screen.md), R314, R315 | Approved 2026-11-29. RS1 landed (#337). RS2 built (this PR). |
| Moments, R314 | Not written yet: a tap plays a moment that opens into a modal to drill into; cues on the stage, advanced by left and right clicks; drag and drop on the live stage (LS4c's interactive components running in the show). Keys assigned to events come later, with an OBS module (ruled). |
| [Backbone (Postgres)](plans/backend-postgres.md), R312 | Ruled first; BE0 waits on the operator. No code. |
| [Internal build](plans/internal-build.md), R312, R313 | Order ruled 2026-11-27: IB1, then code context. The devtools family is "Not yet". No code. |
| [AH2: add any AI](plans/chat-ah2-any-ai.md), R305–R307 | Approved 2026-11-19. No code. |
| [Move and organize](plans/organize-code-and-data.md), R311 | M1, M6, M7 landed. M2–M5 and M8 open. |
| [Recording for AI](plans/recording-for-ai.md), R294 | RA1a landed. RA1b onward open. |
| [Portable storage](plans/portable-storage.md) | ST1–ST3 and ST5 done. |

**Owed on the operator's own setup:**
- Run on the 75" with the laptop beside it: the ask, Remember, Swap,
  unplugging mid-show, the keys from the laptop, both clicks — on Windows,
  and on the GB10 (ARM Linux), where the show finds its display by looking;
- the library move (**Bring in my existing library…**, then **Move it**);
- Codex's four click checks (CW1).

## Next, in order

1. **Read `main`'s run after RS2 merges**, the ARM lane included; a red lane
   is the next work.
2. **Moments:** the plan, for the operator's approval:
   - a tap plays a moment, which opens into a modal to drill into;
   - stage cues, advanced by clicks;
   - drag and drop on the live stage.
3. **Scenarios that tell the truth:** hermetic libraries, and the chat
   captures.
4. **A fresh ARM build** for the GB10: the manual nightly
   (`gh workflow run nightly`) publishes `devpulselabs-linux-aarch64.zip`.
   It last ran on 2026-11-09, and publishing waits on the operator's word.

## Hazards outside this repo

- **Public CI uses hosted runners.** Never reconnect a self-hosted runner to
  public PR workflows. Since R304 merges do not wait for the hosted checks;
  when the operator says "on green", wait for them.
- **`D:\localdev\platform_devpulse`'s `cargo xtask run-dev`** kills every
  `xtask.exe` at startup. A `cargo green` that dies silently with exit 1 was
  killed by it: check its `run-dev.log`, then re-run.
- **Screenshot pixel size is the window times the display's scale.** Compare
  runs by the footer's `dpr`.
- **The second clone, `D:\localdev\devpulselabs`, is retired**
  (`dpl.retiredCheckout`). Never work in it, and never delete it.
