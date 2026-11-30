---
updated: 2026-11-29
active_lane: truth-and-build
dirty: false
---

# Status — where DevPULSE Labs is right now

This page is **rewritten, never appended**. History is `git log`, the PRs,
and the tag `docs-history-2026-10-12`. Read in this order: this page →
[`requirements.md`](requirements.md) (the operator's words) →
[`README.md`](README.md) (the map of every doc).

## Now (verified 2026-11-29 on `main`'s code, `a26f96e`)

The operator asked (2026-11-29) for what is truly done and what truly works,
every PR merged on green, and a build to run. This page answers from
evidence collected today, not from earlier notes.

- **Nothing is waiting to merge.** No PR is open. The only branch with work
  not on `main` was `feat/internal-build`, and it holds documents only (the
  R312 backbone and internal-build plans, R313, and the AI context-files
  research). It lands with this page.
- **`main` is green on both hosted lanes** (Windows and Linux) for its last
  six commits, through `a26f96e`.
- **The full local gate passes:** `cargo green` (fmt, clippy, every test,
  the structure audit, the release build, the smoke test).
  - **Tests:** 1,490 passed, 0 failed.
  - **Not run by the gate:** 6 tests that need live staging (pdftoppm, a
    real browser, a live display, staged scratch roots). They are skipped by
    design and are not counted as passing.
- **The build to run:** `target\release\devpulselabs.exe`, rebuilt from
  `main` once this lands. It is the customer build: none of the test hooks
  are compiled in.
- **On screen, with EguiPilotAI** (the debug build with test hooks, on
  scratch libraries, one run at a time): **53 of 70 scenarios pass**.
  - The 9 portable-library drills (`st2-*`, `st3-*`, `st5-*`) were **not
    run**. They mount drive letters with `subst` and run exe copies staged on
    2026-10-27 and 11-03, so they need their own staged run.
  - The first run, on the scratch libraries kept since October, passed only
    46. Leftover state (two lessons with one title, extra looks, changed
    counts) broke 7 scenarios that pass on fresh libraries. The old folder
    is kept at `target/eguipilotai-before-2026-11-29`.

### What works today (each passed on screen today)

| Area | Passing scenarios |
|---|---|
| **Workbench: authoring and looks** | `author-start-from-layout`, `layout-make` (+1100), `line-looks` (+1100), `linked-looks` (+1100), `own-looks`, `picture-looks` (+1100), `editor-look-by-reference`, `workbench-component-contract` (+1100), `workbench-library`, `workbench-studio`, `workbench-experiments`, `jobs-board` |
| **Lessons and Run** | `lessons-author`, `lessons-edit`, `lessons-page` (+1100), `lessons-update`, `rl-make` (+1100) |
| **Episodes** | `episodes-clone` (+1100), `episodes-edit`, `episodes-lessons` |
| **Chat** | `chat-general-tabs-composer`, `chat-more-ais-catalog`, `chat-provider-catalog`, `chat-provider-rows`, `chat-provider-tab`, `chat-providers-carousel`, `chat-local-histories`, `chat-new`, `chat-peer-window`, `chat-enter-sends`, `chat-command-strip`, `chat-brainstorm`, `chat-rooms-library`, `chat-imagine-panel`, `chat-content-spine`, `chat-steam-social`, `chat-assist-toggle`, `chat-assist-enables`, `chat-assist-persists`, `chat-grok-signed-out-readiness` |
| **Coach, ViziWiz, WiredFRONT, seam** | `coach-dynamic-triggers`, `coach-touchpoint`, `viziwiz-multi-viewport`, `wiredfront-workflows`, `estate-seam-wire` |

**What only Codex can do:** hold a conversation. Every other AI is
detected, shown and signed-in-checked, but cannot chat yet (A2b, CW2, AH2).

### What does not pass today, and why

| Scenario | Why it fails | Kind |
|---|---|---|
| `lessons-layout` (+1100), `rl-run` (+1100) | **The debug app crashes on the Lessons page when two lessons share a title.** Each lesson row is identified by its title (`crates/hubs/workbench/src/lessons.rs:586`), and two "New lesson" rows collide: `duplicate EguiPilotAI id root/workbench.lessons.lesson/New lesson`. A scenario pair (`rl-make` and `rl-make-1100`) shares one scratch library and makes two of them. The release build does not crash, because the check is not compiled in, but the dev run (`cargo xtask dev`) is a debug build. | **product defect** |
| `own-looks-1100`, `look-spread` (+1100) | A scenario and its 1100 twin share one scratch library, so the second sees the first's look (`locator matched 2 nodes`), and the "changes 1 other slide" count depends on run order. | test setup |
| `episodes-move` (+1100) | Expects an old episode `ep1` to be staged in its scratch library; a fresh library has none. | test setup |
| `shell-navigation` | Hovers the Workbench rail expecting the old flyout; the rail now unfolds a house's pages when it is opened. | stale scenario |
| `chat-grok-persisted-ready`, `chat-codex-persisted-ready`, `providers-popup` | Expect Grok to be signed in. On this computer it is not (`grok models`: "You are not authenticated"). | this computer's sign-in |
| `providers-modal` | Expects Claude in the status-bar providers list; it is not shown there. Not yet determined whether the scenario predates AH1a's roster or the list lost it. | undetermined |
| `chat-grok-device-authorization` | The staged sign-in card's code (`chat.provider.authorization-code/grok`) is not found. Not yet determined whether the card changed in KB/C2b. | undetermined |
| `platform-sees-providers`, `providers-control` | The screenshot step never returns (`capture-response-timeout`), twice in a row. | undetermined |

## Known broken (rechecked in code 2026-11-29 unless marked)

1. **The debug app crashes on two lessons with one title** (above). New
   2026-11-29.
2. **Scenarios are not hermetic.** Scratch libraries under
   `target/eguipilotai/` live forever, twins share one, and two fixtures
   need hand-staged files (`ls2a`'s old drafts, `episodes-move`'s `ep1`).
   New 2026-11-29.
3. **Rescan sees only the top of `content/inbox`** (`scan_inbox`,
   `crates/index/src/lib.rs:465`): captures, renders and imports elsewhere
   are hidden. Still true.
4. **The library is about 15 parallel systems**, and four folder walkers
   disagree. Not rechecked; no L pass has landed.
5. **`promote_asset` could delete a shipped backdrop**
   (`crates/composer/src/import.rs:282`; reached only from a test). Still
   true.
6. **The editor status bar is too short** (`status_h = 58.0`,
   `crates/composer/src/lib.rs:3577`). Still true.
7. **A failing Lottie renderer is reopened every frame.** No code addresses
   it. Still true.
8. **`content/artifacts.db.corrupt`** (2026-07-24) is unexplained. Never
   delete it.
9. **The release zip ships without the tool depot** (the nightly only says
   to stage it). Still true.
10. **Codex is not smooth** (verified 2026-10-20): the depot's Codex lacks
    `codex-resources/` and `codex-path/`, unmapped notifications become
    UNKNOWN cards, and native resume (`thread/list`, `thread/resume`) is
    written but switched off.
11. **Lists and data cards paint only their words** (agenda, features,
    timeline, split, compare, stats, code, infographics) until R311 M2–M5.
12. **A second launch opens a second, half-broken window.** There is no
    single-instance code. Still true.
13. **No engine shows its startup** (R276). Still true.
14. **Analytics can write but not query** (no DataFusion). Still true.
15. **The UI still states the old split**: "Raw material, never app
    ingredients" and "ADR-010 is this hub's law"
    (`crates/hubs/wiredfront/src/lib.rs:42`, `:1518`). Still true.
16. **`cargo green` never builds the devtools feature.** It compiled today
    when built by hand, but the gate does not prove it.
17. **Orphans:** `dpl-estate`'s `Tree::Docs` and `Tree::Manifest` have no
    reader or writer, and `dpl-engine-ae` has no dependent. Still true.
18. **Chat:**
    - pressing Log in before a project exists reaches "choose a project
      first";
    - Attach in the + menu says it is not connected yet;
    - Grok's crate still re-exports its runtime from its root.

    Not rechecked today.

**Fixed since it was listed:** "Link in place silently copies" (old #2).
Since ST5b an outside file is linked through a Location, never copied or
symlinked (`crates/composer/src/import.rs:198-206`).

## Plans waiting on the operator

| Plan | State |
|---|---|
| [Backbone (Postgres)](plans/backend-postgres.md), R312 | Ruled first; BE0 waits on the operator (unpacking Postgres was stopped by a permission check). No code. |
| [Internal build](plans/internal-build.md), R312, R313 | Order ruled 2026-11-27: IB1, then code context. The devtools family (§3.7) is "Not yet" (2026-11-29); grouping the flat crate families comes after code context. No code. |
| [AH2: add any AI](plans/chat-ah2-any-ai.md), R305–R307 | Approved 2026-11-19. No code. |
| [Move and organize](plans/organize-code-and-data.md), R311 | M1, M6, M7 landed. M2–M5 (components on the one renderer) and M8 (the operator's library move) are open. |
| [Recording for AI](plans/recording-for-ai.md), R294 | RA1a landed (#313). RA1b onward open. |
| [Portable storage](plans/portable-storage.md) | ST1–ST3 and ST5 done; ST4's folders exist (M6, M7). |

**Owed on the operator's own setup:**
- the library move: open the exe, choose **Bring in my existing library…**,
  then **Move it**;
- Run a lesson on the big screen;
- Codex's four click checks (CW1).

## Next, in order (proposed)

1. **Make the scenarios tell the truth**, one PR:
   - lesson rows keyed by the lesson's id, not its title, so two lessons
     with one name never crash the dev run;
   - every scenario on its own fresh scratch library, with its seed files
     created by the scenario;
   - the stale and undetermined scenarios above fixed or retired, each with
     its reason;
   - `cargo green` builds the devtools feature.

   Then all 70 should pass, and the 9 portable drills get a staged run.
2. The operator's next ruling among the plans above.

## Hazards outside this repo

- **Public CI uses hosted runners.** Never reconnect a self-hosted runner to
  public PR workflows. Since R304, merges do not wait for the hosted checks,
  and `main`'s run is read afterwards.
- **`D:\localdev\platform_devpulse`'s `cargo xtask run-dev`** kills every
  `xtask.exe` at startup. A `cargo green` that dies silently with exit 1 was
  killed by it: check its `run-dev.log`, then re-run.
- **Screenshot pixel size is the window times the display's scale.** Compare
  runs by the footer's `dpr`.
- **The second clone, `D:\localdev\devpulselabs`, is retired**
  (`dpl.retiredCheckout`). Never work in it, and never delete it.
