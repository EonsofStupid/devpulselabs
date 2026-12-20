---
updated: 2026-12-19
active_lane: component-library
dirty: false
---

# Status — where DevPULSE Labs is right now

This page is **rewritten, never appended**: now, known broken, next.
History is `git log`, the PRs, and git itself (the page as it stood before
any rewrite: `git log -p -- docs/status.md`). Read in this order: this page
→ [`requirements.md`](requirements.md) (the operator's words) →
[`README.md`](README.md) (the map of every doc).

## Now (2026-12-19)

**egui 0.38 (#390): the whole egui family at once, with its design pass.**
- **One version:** `egui`, `eframe`, `egui-wgpu`, `egui_extras` and
  `egui_kittest` are at 0.38, with no deprecated call left (Clippy denies
  warnings). Dependabot still holds the family's minor versions: each one
  breaks the API, so each is its own milestone with a design pass.
- **The API:** `Id::new` became `Id::unique` (0.38 keeps `Id::new` only as
  a deprecated alias of it, so every id is the same hash); `WidgetType`
  became `Role`; `Ui::id` became `Ui::scope_id`; screenshots go through
  egui's callback, in the screenshot harness and EguiPilotAI.
- **Fonts:** 0.38's test harness refuses a missing glyph. JetBrains Mono,
  already vendored, is the last fallback; the board's ↳ ✕ ✦ buttons draw
  icons (`idea-split` is new); Away is ◑; the chat window's tests install
  the app's fonts.
- **What you see** (12 routes at 1280×800 and 1100×700; before on `main`
  at #389, after on this branch; each run on its own scratch library):
  text rows are about 2–3 px taller, so stacked cards and list rows shift
  down about 3 px each, and a list's last row sits a little lower in its
  scroll; Test Lab's tabs and the Find node field have a little more
  padding. Nothing truncates or clips on any route. The one regression
  the first pass found, the WiredFRONT editor's comp-name field cutting its
  hint, stays fixed: the field is as wide as its hint. These changes are
  left as they are, shown to the operator before the merge.
- **The gate:** `cargo green` on Windows, with a private Postgres: 1,756
  tests passed, 0 failed, 6 ignored; the drift ratchet unchanged
  (240 → 240); the release build and smoke.
- **Merged with #384–#389** on 2026-12-19, after waiting four days: the
  conflicts were code those PRs rewrote that the branch had only renamed;
  11 new calls took the same renames; and CS1's catalog-scroll test now
  waits for the catalog, which 0.38 lays out a frame after it opens.
- **Not re-run after that merge:** the EguiPilotAI scenarios (on
  2026-12-15, 51 of 88 passed on 0.36 and 51 on 0.38) and a picture of the
  chat window itself, which `--screenshot` cannot take. Its 23 UI tests
  draw it on 0.38 with the app's fonts.
- The parked 0.37 attempt (`parked/egui-0.37-migration`) is deleted.

**Files once (#389): open, save and browse, built once in `dpl-files`.**
- **`dpl-files`** (a new support crate, ruled on the card): the system's
  open, open-many, save-as and choose-folder dialogs, show in folder,
  `media_kind` (the one file-kind table), `unclaimed` (a save never writes
  over a file), and the Browse panel moved whole out of the editor, with
  `BrowseExtras` for what only the editor knows (pack ingest, template
  previews). `rfd` lives here only (inventory row 73).
- **Used by:** the app (startup pages, the Library card, show in folder);
  the editor (its Browse, and its intake's last typed path, now Open…);
  Workbench (Bring in pictures… on a card's Picture tab: the open-many
  dialog, copied into the library through the editor's import, the shelf
  re-reads); WiredFRONT's gallery (Save a copy… on every card: captures,
  renders, guides, imports); chat (Attach files opens the dialog; the
  chosen files go into the message by full path).
- **Saving:** a save stays in the library; every gallery item adds Save a
  copy… anywhere (ruled on the card).
- **Tests never open a system window:** a dependent turns on `no-dialogs`
  for its tests; the devtools build answers from `DPL_PICK_FOLDER` and
  `DPL_PICK_FILE`.
- **Not yet seen:** the system dialogs on screen (proofs don't capture
  system windows); Browse inside Workbench (it brings files in with the
  system dialog instead).

**Your library is in its new home, and the app opens without asking.**
- **The first start, on your real setup** (the dev run, 2026-12-16): your
  374 old files came into `D:\projects\devpulselabs\library` in about half
  a second, checked file by file; none of the originals changed. The
  library opened, and the backend answered (`cargo xtask backend status`:
  Postgres 19.0, schema 3).
- **#386:** no first-launch question; every typed path is the system's
  folder browser (`rfd` 0.18, app only, inventory row 73); the Library card
  (status bar) has Choose a folder… (move), Open another library… and Add a
  folder…. The browser itself is not yet seen on screen: proofs don't
  capture system windows.
- **The backend's port:** every port from 56905 to 61000 on this computer
  refuses to bind, with no program on them and no Windows reservation
  listed (the host network service and Tailscale run). The backend now lets
  the system name a port when its own range is taken (#386); today it runs
  on 31279.
- **#387:** `main`'s Linux lane failed on a race in a new test (a copy
  faster than the first frame); fixed.

**CS1 (#385): the chat window's layout.** The top bar names the open chat
(rename in place); the rail lists each activated AI and its chats, Add an
AI, People and Content; the narrow window is an icon rail. Shots:
`docs/proof/cs1-*.png`.

**`docs-conform` (#388): the docs say what the code does.**
- Deleted: 27 old journals, 11 finished plans (among them
  `retired-merges`, whose §4e "no code was dropped" table is at
  `git show 7bf12187:docs/plans/retired-merges.md`, and `docs-one-truth`,
  whose leftovers are in "Next"), and an obsolete proof folder.
- Rewritten to match the code: the library passages (first start, no
  question, the folder browser), the chat passages (CS1's rail and bar, no
  tabs or More AIs), and every "superseded" banner (kept what is current,
  deleted what was replaced).
- The map lists every doc once, with true rows; the HTML mocks are listed
  as references. AGENTS.md and the skills say three lanes, three hosts and
  the real token paths.
- Three messages in code no longer describe the old first launch.

**Ruled by the operator, 2026-12-16** (on the approval card):
- **Order:** the docs first, then the component library.
- **Records** live in Postgres, with the library's portable copy
  (`portable.sql`) and linked folders that reconnect by themselves, made
  visible and measured.
- **The site and content output:** pictures and video rendered from the
  same native components.
- **The HTML mocks** stay as read-only references.

**Asked by the operator, 2026-12-16:** a factory in the internal build to
grow the app (a base service, signal types, schemas and templates that keep
code aligned); file browse, open and save built once and used by every hub;
and a runtime engine that grows by extensions, plugins, connectors and
experiments, without rewriting source. Ruled the same day: **files first,
then the component library; the factory after both** (the 2026-11-29 "Not
yet" on the devtools family stands until then); **the devforge sidecar is
skipped for now** ("we will focus on fixing what exists first").

**What the audits found (2026-12-16, read-only):**
- **Components:** 9 of 28 slide components are on the data engine; 19 are
  hand-painted; blocks 0; seeds 4; the catalog is compiled in and
  overstates what paints. ColdLight is a token and dressing engine with few
  reusable controls; the chat window keeps seven private ones; no catalog
  shows the app's own controls. Nothing renders components to pictures,
  video or pages.
- **Postgres:** no settings beyond the port and local address; no
  measurements (startup, size, connections, query time); 8 small tables.
  The library index (Turso), editor documents (Fjall) and chats are still
  files (BE3–BE6 owed).
- **Internal build:** no code; no measurements panel.
- **Files and growth:** no open-file or save-as anywhere; the folder
  browser is the app's alone (hubs can't reach it); the editor's Browse is
  private to `dpl-composer`; every save goes to a fixed `inbox`; chat Attach
  is not connected. Loaded at runtime today: roles, rooms, looks, lessons,
  workflow runs, Coach packs, Workbench experiments. Compiled in: the AI
  catalog, built-in workflows, painters, depot ids, hubs. No extension
  manifest or loader; schemas are checked only in tests; no generator.

## Known broken

1. **A cold first launch can sit blank for about 25 seconds** before the AI
   sign-in checks finish (seen 2026-11-29; cause not confirmed).
2. **Scenarios stall on this machine, and are not hermetic.** EguiPilotAI
   runs stall (an A/B against `main` showed it predates CS1); chains share
   scratch libraries under `target/eguipilotai/`.
3. *Fixed by egui 0.38 (#390):* EguiPilotAI photographs a child window,
   and `platform-sees-providers` and `providers-control` pass. The number
   stays, because landed plans cite this list by number.
4. **Rescan sees only the top of `content/inbox`**
   (`crates/index/src/lib.rs`, `scan_inbox`).
5. **`content/artifacts.db.corrupt`** (2026-07-24). Never delete it.
6. **The library is about 15 parallel systems,** and its folder walkers
   disagree on file types, links and depth (audit 2026-12-01).
7. **`promote_asset` could delete a shipped backdrop**
   (`crates/composer/src/import.rs`; reached only from a test).
8. **The editor status bar is too short** (`crates/composer/src/lib.rs`,
   `status_h`).
9. **A failing Lottie renderer is reopened every frame.**
10. **The release zip ships without the tool depot.**
11. **Codex is not smooth:** the depot's Codex lacks `codex-resources/` and
    `codex-path/`; unmapped notifications become UNKNOWN cards; native
    resume is written but off.
12. **Columns, charts and the interactive cards paint only their words on a
    real slide** until M3–M5.
13. **No engine shows its startup** (R276); Postgres is not under
    `dpl_proc::supervised`.
14. **Analytics can write but not query** (no DataFusion).
15. **The UI still states the old split**: "Raw material, never app
    ingredients" and "ADR-010 is this hub's law"
    (`crates/hubs/wiredfront/src/lib.rs`).
16. **Orphans:** `dpl-estate`'s `Tree::Docs` and `Tree::Manifest`;
    `dpl-engine-ae` has no dependent.
17. **Chat:** Log in before a project exists reaches "choose a project
    first"; Attach passes files by path only (no provider takes the file
    itself yet); live sign-in and native session continuation need the
    operator's qualification.
18. **Green says more than the tests prove** (2026-12-01): run alone on a
    fresh library, 41 flow scenarios pass, 21 fail and 20 are skipped; a
    hand review found five defects behind passing tests.
19. **The app has no audio anywhere.**
20. **Design-system drift: 240 named bypasses** of ColdLight (stock fonts
    92, controls outside the trait system 78, hand-typed colours 28, old
    frames 24, hand alphas 18). The ratchet fails `cargo green` on any
    increase.
21. **`plans/product-vision.md` has awaited the operator since
    2026-07-30.**
22. **Ports 56905–61000 refuse to bind on this computer** (2026-12-16),
    cause not found. The backend works around it; other tools with fixed
    ports may not.
23. **A debug build dies under EguiPilotAI on this laptop** (2026-12-15),
    about a second after the pilot attaches, inside the Direct3D 12 debug
    layer that wgpu turns on in debug builds (exception `0x87d` or an
    access violation in `D3D12Core.dll`). It hit an egui 0.36 build too.
    OBS's capture hook is suspected, not proven. Runs pass with
    `WGPU_VALIDATION=0` or `WGPU_BACKEND=vulkan`.

## Waiting on the operator

- **Look at the real window:** the chat layout (CS1); the Library card's
  Open another library… and Add a folder…; Workbench's Bring in
  pictures…; the gallery's Save a copy…; chat's Attach files (the first
  look at the system's dialogs).
- **On your setup:** A1, A2 and A1b in Cursor (open Cursor once here); trust
  Codex's four hooks at the next Codex session; the platinum keep-up timer
  (script in `runbook/ci-runners.md`, "Forge CI"); delete the Forgejo
  tokens `devpulselabs-push` and `devpulselabs-setup-2026-12-03`; remove the
  old `devpulselabs-pg` Docker container when you like; a two-screen Run
  after (b); plug in a USB drive holding a linked folder and see it come
  back; give the `video` and `audio` locations Change folder… or Remove;
  Codex's four click checks (CW1); D1's live allow on the in-app card.
- **Decisions:**
  1. Whether to record the 2026-12-01 capability message as a requirement
     (R317 is reserved for it; Blender and "other tools" have no ruling).
  2. `AGENTS.md` says never delete `D:\localdev\devpulselabs`; you are
     deleting it, so that edit needs your approval.
- **Requirement cards owed** are not worked on (the operator, 2026-12-15:
  code and features, not quotes). The list is in git: `git show
  7bf12187:docs/status.md`.

## Plans in flight

| Plan | State |
|---|---|
| [Move and organize](plans/organize-code-and-data.md), R311, R316 | M1, M2, M6, M7, M8 landed; the first start brought the library in (#386, 2026-12-16); M3–M5 (components) next. |
| [Backbone (Postgres)](plans/backend-postgres.md), R312 | BE1, BE2, BE-C landed; BE3 (chats), BE4 (index), BE5–BE7 owed. |
| [Internal build](plans/internal-build.md), R312, R313 | No code. |
| [`.ai/` home](plans/ai-folder.md) | A1, A1b, A2, A3 landed; A4 (dev stats) and A5 owed. |
| [AI drives the app](plans/ai-drives-the-app.md) | D0, D1 landed; D2–D4 owed. |
| [Chat program](plans/chat-native-program.md) | CS1 landed (#385); CS2–CS6 and C4a owed; AH2 after. |
| [Portable storage](plans/portable-storage.md) | ST1–ST3, ST5, ST5c done. |
| [Recording for AI](plans/recording-for-ai.md), R294 | RA1a landed; RA1b onward open. |
| [Run on any screen](plans/run-on-any-screen.md), R314, R315 | RS1, RS2 landed. |
| [Forge lane](plans/forge-ci.md) | Both lanes landed; speed amendment owed. |

## Next, in order

1. **The component library** (ruled after files): a ColdLight control kit
   with a catalog wall of every control; the 19 hand-painted slide
   components onto the data engine (M3–M5); blocks and seeds; a "use this"
   path; components rendered to pictures and video. Absorbs the
   design-system merges (`coldlight-matrix`, `doctrine`, `visual-language`,
   `adr-016`) and design-system step 3′.
2. **Postgres configured and measured:** settings sized per machine, a
   measurements view, Postgres under the supervisor, then the library index
   onto Postgres (BE4). `design/library.md` is written with it.
3. **Instances as data:** schemas checked when files load; the AI catalog
   and workflows read from the library, with compiled-in seeds (with AH2).
4. **An extension manifest:** one kind that generalizes how experiments and
   Coach packs are found; connectors as separate programs under the
   approval card.
5. **The factory** (after files and components): the internal build, a
   generator for new kinds from the golden patterns, and its UI.
6. **The companion window and its measurement** (the operator's answers,
   2026-12-15).
7. **CS2 to CS6** (chat program §4.8.5), starting with the project axis;
   then chat before rooms (R319).
8. **The forge's speed:** on the Windows runner the app's release build
   alone took 650 s (2026-12-15), against 49 s on Linux and about 1m40s
   here. The suspect is Defender's real-time scan (path exclusions, no
   process exclusions; adding them waits for the operator's word; a Dev
   Drive is the alternative). The `forge-ci.md` amendment also covers the
   keep-up timer, `forge-status` on a commit the forge never ran, and
   `xtask`'s release rebuild at the start of every run.
9. **(b) the Run fix**, **(c) the requirements split**, and **the seeds
    beside the exe** (`find_upward` still walks up to the repo's `seeds/`).

## Hazards outside this repo

- **Claude Code trusts a folder by its exact path string.** This folder is
  trusted as `d:/projects/devpulselabs`; a session started as
  `D:\projects\devpulselabs` counts as untrusted and ignores
  `.claude/settings.json` and the `devpulse` plugin.
- **The card answers Claude's permission prompts.** Its hook and server
  start with `cargo run`, so the first prompt after a code change waits for
  a build. Close the card to fall back to Claude's own prompt.
- **Public CI uses hosted runners.** Never reconnect a self-hosted runner to
  public PR workflows. Since R304, merges do not wait for the hosted checks.
- **`D:\localdev\platform_devpulse`'s `cargo xtask run-dev`** kills every
  `xtask.exe` at startup: a `cargo green` that dies silently with exit 1 is
  that.
- **Proof shots and drills start a scratch Postgres.** Never pipe their
  output (the server inherits the pipe and the shell waits); redirect to a
  file and stop it with `pg_ctl stop -D <data> -m fast`.
- **Screenshot pixel size is the window size times the display's scale.**
- **The second clone, `D:\localdev\devpulselabs`, is retired**
  (`dpl.retiredCheckout`); never work in it (decision 2).
