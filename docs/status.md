---
updated: 2026-11-29
active_lane: rs1-run-on-any-screen
dirty: false
---

# Status — where DevPULSE Labs is right now

This page is **rewritten, never appended**. History is `git log`, the PRs,
and the tag `docs-history-2026-10-12`. Read in this order: this page →
[`requirements.md`](requirements.md) (the operator's words) →
[`README.md`](README.md) (the map of every doc).

## Now (2026-11-29)

R314 (2026-11-29) asked why things were not working, ruled that a second
launch may run a second copy if it runs cleanly, and described the show:
displays from the system, an ask with two, a picker with more, WASD with
the arrows, a left click forward and a right click back. The plan
[run on any screen](plans/run-on-any-screen.md) was approved the same day:
RS1, then RS2.

**RS1 is built** on `feat/present-big-screen`, landing as one PR:

- **The show has its own window.** It opens full screen on a display the
  system reports (`list_monitors()` now carries each display's position and
  name, in the system's order).
  - With one display it runs there, and the script waits for Cue.
  - With two, the app asks "Show it on the other screen?", with "Remember my
    answer" (kept per machine and per pair, in `.userdata/present.json`).
  - With three or more, the operator picks from the displays as they are
    arranged.
  - The app's window stays where it is and usable. A new optional
    `Hub::windows` draws a hub's own windows every frame, whatever the route.
- **The Present page** says what is showing and where, with Show or Hide the
  script, Swap screens and Stop the show. It also holds the remembered
  answer, with "Ask each time" to forget it (no Settings page, as ruled).
- **Keys and clicks:**
  - W, A, S and D are the arrows;
  - ink moved from A to P;
  - Esc leaves ink, then the navigator;
  - a right click goes back, and a left click goes forward (except on the left
    edge's "‹", which goes back, as a tap does);
  - the keys work from the teleprompter's window too.
- **If the show's display goes away** mid-show, the show comes home to the
  app's display, and the script says so.
- **The lesson crash is fixed:** lesson rows are keyed by the lesson's id,
  not its title.

**Evidence (RS1):**
- **Unit tests:**
  - the key map, with WASD matching the arrows;
  - one, two and three displays;
  - a remembered answer belonging to its pair and machine;
  - a show following its display or coming home;
  - two lessons with one title.
- **On screen** (EguiPilotAI, fresh scratch libraries, each chain in its
  documented order): 19 of 19 pass, including the two that crashed on
  2026-11-29.
  - **New:** `rs-two-screens` (the ask, Remember, the show on the other
    screen, an arrow pressed on the script's window moving the show, a right
    click going back, Stop, Ask each time) and `rs-three-screens` (the
    picker).
  - **Run a lesson:** `rl-make`, `rl-run` (+1100).
  - **Lessons:** `lessons-author`, `-page` (+1100), `-edit`, `-update`,
    `-layout` (+1100), `layout-make`.
  - **Episodes:** `episodes-clone`, `-edit`, `-lessons`.
- **The full gate:** `cargo green` (see the PR).
- **Not proven here:** this laptop has one display, and a real Run would
  take its whole screen. The real-display check is owed on the operator's
  setup.

## Known broken (rechecked 2026-11-29 unless marked)

1. **A second copy collides silently** (R314 allows a second copy if clean;
   RS2 is next). Reproduced with two release exes on one scratch library:
   - the estate is locked (`FjallError: Locked`), so the second copy opens
     on the default page and remembers nothing;
   - port 7341 is taken, so the seam is off;
   - both copies hook the capture shortcuts;
   - nothing coordinates the index between processes, and an unexpected
     error renames the live index to `.db.corrupt`
     (`crates/index/src/lib.rs:96-101`). That may explain
     `content/artifacts.db.corrupt` (#7); not proven.
2. **The Providers list runs off the window** (RS2). Since #329 it lists the
   whole catalog, about 40 rows. It grows upward with no scroll, so the AIs
   this computer has are off screen. This also fails `providers-modal`.
3. **A cold first launch can sit blank for about 25 seconds** before the AI
   sign-in checks finish. Seen in the release exe's log on 2026-11-29
   (seam up at :44, AI checks logged at :09). A first-run scenario timed out
   waiting for it. New; the cause is not confirmed.
4. **Scenarios are not hermetic.** Chains share scratch libraries under
   `target/eguipilotai/`. They pass in their documented order on fresh
   libraries, and fail when run alphabetically over old state.
5. **EguiPilotAI cannot photograph a child window.** eframe delivers no
   screenshot for an immediate or a deferred viewport. So the chat provider
   scenarios that capture the main window while the chat window is open
   fail (`platform-sees-providers`, `providers-control`). The show's and the
   script's windows are proven through their nodes.
6. **Rescan sees only the top of `content/inbox`** (`scan_inbox`,
   `crates/index/src/lib.rs:465`).
7. **`content/artifacts.db.corrupt`** (2026-07-24). Never delete it; see #1.
8. **The library is about 15 parallel systems**, and four folder walkers
   disagree. Not rechecked.
9. **`promote_asset` could delete a shipped backdrop**
   (`crates/composer/src/import.rs:282`; reached only from a test).
10. **The editor status bar is too short** (`status_h = 58.0`,
    `crates/composer/src/lib.rs:3577`).
11. **A failing Lottie renderer is reopened every frame.**
12. **The release zip ships without the tool depot.**
13. **Codex is not smooth** (verified 2026-10-20): the depot's Codex lacks
    `codex-resources/` and `codex-path/`; unmapped notifications become
    UNKNOWN cards; native resume is written but off.
14. **Lists and data cards paint only their words** until R311 M2–M5.
15. **No engine shows its startup** (R276).
16. **Analytics can write but not query** (no DataFusion).
17. **The UI still states the old split**: "Raw material, never app
    ingredients" and "ADR-010 is this hub's law"
    (`crates/hubs/wiredfront/src/lib.rs:42`, `:1518`).
18. **`cargo green` never builds the devtools feature.**
19. **Orphans:** `dpl-estate`'s `Tree::Docs` and `Tree::Manifest`;
    `dpl-engine-ae` has no dependent.
20. **Chat** (not rechecked): Log in before a project exists reaches "choose
    a project first"; Attach says it is not connected; Grok's crate
    re-exports its runtime from its root; the staged Grok sign-in card does
    not draw (`chat-grok-device-authorization`).

**Fixed:**
- the debug app crashing on two lessons with one title (RS1);
- right click opening the navigator instead of going back (RS1);
- the arrow keys doing nothing while the teleprompter's window had focus
  (RS1).

## Plans waiting on the operator

| Plan | State |
|---|---|
| [Run on any screen](plans/run-on-any-screen.md), R314 | Approved 2026-11-29. RS1 built (this PR). RS2 next. |
| Moments, R314 | Not written yet: a tap plays a moment that opens into a modal to drill into; cues on the stage, advanced by left and right clicks; drag and drop on the live stage (LS4c's interactive components running in the show). Keys assigned to events come later, with an OBS module (ruled). |
| [Backbone (Postgres)](plans/backend-postgres.md), R312 | Ruled first; BE0 waits on the operator. No code. |
| [Internal build](plans/internal-build.md), R312, R313 | Order ruled 2026-11-27: IB1, then code context. The devtools family is "Not yet". No code. |
| [AH2: add any AI](plans/chat-ah2-any-ai.md), R305–R307 | Approved 2026-11-19. No code. |
| [Move and organize](plans/organize-code-and-data.md), R311 | M1, M6, M7 landed. M2–M5 and M8 open. |
| [Recording for AI](plans/recording-for-ai.md), R294 | RA1a landed. RA1b onward open. |
| [Portable storage](plans/portable-storage.md) | ST1–ST3 and ST5 done. |

**Owed on the operator's own setup:**
- Run on the 75" with the laptop beside it: the ask, Remember, Swap,
  unplugging mid-show, the keys from the laptop, both clicks;
- the library move (**Bring in my existing library…**, then **Move it**);
- Codex's four click checks (CW1).

## Next, in order

1. **RS2:** a clean second copy (its own estate and port, a safely shared
   index, the shortcuts left to the first copy, a plain notice) and the
   Providers list that fits the window.
2. **Moments:** the plan, for the operator's approval.
3. **Scenarios that tell the truth:** hermetic libraries, and the chat
   captures (#4, #5).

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
