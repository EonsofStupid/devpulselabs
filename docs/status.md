---
updated: 2026-11-30
active_lane: m2-list-bodies
dirty: false
---

# Status — where DevPULSE Labs is right now

This page is **rewritten, never appended**. History is `git log`, the PRs,
and the tag `docs-history-2026-10-12`. Read in this order: this page →
[`requirements.md`](requirements.md) (the operator's words) →
[`README.md`](README.md) (the map of every doc).

## Now (2026-11-30)

**R316 (2026-11-30):** no nightly for now; organize the existing code before
more drift. The component library is to be authored on clear, boring,
predictable patterns, with variants kept with the lesson or slide. The old
public `nightly` release and its tag were deleted on the operator's word.
R316 answered the organize plan's open question: the components come first.

**RS1 and RS2 landed** (#337, #338; `main` green on Windows, Linux and the
new Linux ARM lane):
- the show runs on any screen;
- a second copy runs cleanly;
- the Providers list fits the window.
The release exe was rebuilt from `b8ed766`.

**M2 is built** on `feat/m2-list-bodies`, landing as one PR
([move and organize](plans/organize-code-and-data.md)):
- **Lists paint on real slides.** Agenda, feature grid and timeline used to
  show only their heading outside the gallery. Now their rows draw in the
  editor, on the deck and in every thumbnail.
- **One pattern for every moved component.** The contract's layout names
  the words the renderer paints, and the `body` its `paint.rs` draws. The
  library holds only the component; variants stay on the slide and the
  lesson. Nine Rust structs are gone: the three lists, plus title, media,
  quote, section, big number and callout, which the renderer already drew.
- **A list item is tappable in the editor**, with a tray for its words that
  saves as you type.
- **Fixed on the way:** the timeline's first and last labels ran off the
  stage, the gallery included.
- **Stats and code wait for M5,** because both keep state: a stats card
  flips, and code's Copy button holds "Copied".
- **New harness flag:** `--author-layout <id>` opens a real slide of any
  component, for proof shots.

**Evidence:**
- **Before and after shots** of 11 components, as gallery card and real
  slide, at 1440×900 and 1100×700 (`target/drills/m2/`). The six
  already-moved components are unchanged. The lists now paint on the real
  slide and fit their rows at both sizes.
- **Unit tests:**
  - `every_body_paints_one_target_per_item`;
  - `every_body_survives_a_tiny_stage` (it caught a crash on the Layouts
    shelf's small live cards before landing);
  - `every_body_has_a_painter_and_every_painter_a_body`;
  - `a_body_names_what_the_component_paints`;
  - `a_list_items_words_change_in_place`.
- **Scenarios:**
  - `list-items` and `list-items-1100` pass: tap row 2, change its title,
    and the slide says it;
  - 20 slide and editor scenarios pass: the LS2a and LK chain, the
    Library and Studio, LS4a, LS3a and RL. `look-spread` and `own-looks`
    need their folders cleared first, as their notes say.
- **The full gate:** `cargo green` passes on Windows (1,514 tests passed,
  0 failed; 28 contracts compared, every one only grew). The hosted lanes
  run on the PR.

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
12. **Columns, charts and the interactive cards paint only their words on a
    real slide** until R311 M3–M5 (lists fixed in M2).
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
| [Run on any screen](plans/run-on-any-screen.md), R314, R315 | RS1 (#337) and RS2 (#338) landed. A real two-screen run is owed on the operator's setup. |
| Moments, R314 | Not written yet: a tap plays a moment that opens into a modal to drill into; cues on the stage, advanced by left and right clicks; drag and drop on the live stage (LS4c's interactive components running in the show). Keys assigned to events come later, with an OBS module (ruled). |
| [Backbone (Postgres)](plans/backend-postgres.md), R312 | Ruled first; BE0 waits on the operator. No code. |
| [Internal build](plans/internal-build.md), R312, R313 | Order ruled 2026-11-27: IB1, then code context. The devtools family is "Not yet". No code. |
| [AH2: add any AI](plans/chat-ah2-any-ai.md), R305–R307 | Approved 2026-11-19. No code. |
| [Move and organize](plans/organize-code-and-data.md), R311, R316 | M1, M6, M7 landed. M2 built (this PR). M3–M5, then M8. |
| [Recording for AI](plans/recording-for-ai.md), R294 | RA1a landed. RA1b onward open. |
| [Portable storage](plans/portable-storage.md) | ST1–ST3 and ST5 done. |

**Owed on the operator's own setup:**
- Run on the 75" with the laptop beside it: the ask, Remember, Swap,
  unplugging mid-show, the keys from the laptop, both clicks — on Windows,
  and on the GB10 (ARM Linux), where the show finds its display by looking;
- the library move (**Bring in my existing library…**, then **Move it**);
- Codex's four click checks (CW1).

## Next, in order

1. **Land M2,** then read `main`'s run on all three lanes; a red lane is the
   next work.
2. **M3 to M5** ([move and organize](plans/organize-code-and-data.md)):
   - M3: columns (split, compare);
   - M4: the eight charts;
   - M5: the interactive cards, stats and code included, with their state in
     `state.rs`.
   Each goes through the same seven steps, with before and after shots.
3. **M8:** the operator's library move.
4. **Moments** (R314), once the components are on one pattern:
   - a tap plays a moment that opens into a modal;
   - stage cues advanced by clicks;
   - drag and drop on the live stage.
5. **Scenarios that tell the truth:** hermetic libraries, and the chat
   captures.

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
