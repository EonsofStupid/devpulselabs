---
updated: 2026-12-22
active_lane: component-library
dirty: false
---

# Status — where DevPULSE Labs is right now

This page is **rewritten, never appended**: now, known broken, next.
History is `git log`, the PRs, and git itself (the page as it stood before
any rewrite: `git log -p -- docs/status.md`). Read in this order: this page
→ [`requirements.md`](requirements.md) (the operator's words) →
[`README.md`](README.md) (the map of every doc).

## Now (2026-12-22)

**Columns M3 lands with this PR** (`feat/columns-m3`). Split and compare
paint their columns on every real slide (the show, the editor, thumbnails,
the Author shelf); before this, a split or compare slide showed only its
heading. Shots: `docs/proof/m3-columns/`.
- **The painters** (`components/{split,compare}/paint.rs`): the struct
  code moved onto `Body`, with the gallery look kept. Lines wrap to their
  column (`Body::wrap`); split's tag drops under its label when they can't
  share a row; the gutter scales with the stage; on a small stage a column
  shrinks together. A test proves every word stays inside its column at
  1280×720, 640×360 and 320×180.
- **The data** (`dpl-doc`): `Slide::object` and `Slide::set_object_field`
  read and change one column. Nothing is migrated: `left` and `right` keep
  their shape. `Body::axis` reads a variant axis (the slide's choice, else
  the contract's default).
- **The editor:** a column is its own tap target (`editor.column/<slot>`,
  named by its label); its tray edits words, lines (one per row), the
  strength (a slider) and the colour (swatches), one Undo per burst. A
  kittest drives it: tap "2026 says", type in Label and Lines, the file
  changes, two Undos give it back.
- **Deleted:** `SplitPanel`, `SplitSide`, `AccentSide`, `CompareVs`,
  `Contender` and their `ui()`s; both contracts are 1.1.0 with a layout.
- **Not re-run:** the LK and LS EguiPilotAI scenarios (known broken 2 and
  23).

**Landed before this** (details in each PR):
- **#392 Interactions I1:** events, actions and chains on a slide, one
  dispatcher (`dpl_slides::live`), the pop-up that plays a video, the On
  tap editor, the Interactions shelf; `design-system.md` §3. R322–R325
  recorded on the approval card with it (R322 a requirement is authored;
  R323 the component library; R324 the content graph; R325 the workflow
  graph). `main`'s run: all three lanes green.
- **#390 egui 0.38:** the whole egui family at once, with its design pass;
  text rows ~2–3 px taller; EguiPilotAI scenarios not re-run since the merge.
- **#389 Files once:** `dpl-files` — open, save and browse built once, used
  by the app, editor, Workbench, WiredFRONT and chat.
- **#385–#388:** the chat window's layout (CS1); the library in its new
  home; the docs conform to the code.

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
12. **Charts and the interactive cards paint only their words on a real
    slide** until M4 and M5.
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
24. **The Author shelf squeezes at 1100×700:** every shelf's cards shrink to
    thumbnails that overlap and cut their captions (seen on Starters and
    Interactions, 2026-12-21). The "wall of UI" the operator called far too
    basic (R324): the Library and Author get organized by the content graph.
25. **The show's toolbar always covers the bottom of the stage**
    (`crates/deck/src/lib.rs`, `toolbar`): a body that fills its room
    (agenda, features, timeline, the columns) runs under it (seen
    2026-12-22).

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
| [Charts](plans/charts.md), R311, R323 | M4 in flight on `feat/charts-m4`. |
| [Move and organize](plans/organize-code-and-data.md), R311, R316 | M1, M2, M3, M6, M7, M8 landed; the first start brought the library in (#386, 2026-12-16); M4 (charts) and M5 (interactive) next. |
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

1. **The component library** (ruled after files; "just build it all",
   2026-12-21): I1 interactions (#392) and M3 columns (built) → M4 charts → M5 the
   interactive components as state machines on the engine; the ColdLight
   control kit with a catalog wall of every control; blocks and seeds; a
   "use this" path; components rendered to pictures and video. Chains mix
   interactions with motion and effects (R323 part 5).
2. **The content graph (R324):** assets get permanent ids and
   slides point at them by id; the graph (made from, uses, fills, follows,
   pins, serves, opens) is derived into Postgres; the Library and Author are
   organized by its links and the taxonomy. Needs BE4 (item 3).
3. **Postgres configured and measured:** settings sized per machine, a
   measurements view, Postgres under the supervisor, then the library index
   onto Postgres (BE4). `design/library.md` is written with it.
4. **Instances as data:** schemas checked when files load; the AI catalog
   and workflows read from the library, with compiled-in seeds (with AH2).
5. **An extension manifest:** one kind that generalizes how experiments and
   Coach packs are found; connectors as separate programs under the
   approval card.
6. **The factory** (after files and components): the internal build, a
   generator for new kinds from the golden patterns, and its UI.
7. **The companion window and its measurement** (the operator's answers,
   2026-12-15).
8. **CS2 to CS6** (chat program §4.8.5), starting with the project axis;
   then chat before rooms (R319).
9. **The forge's speed:** on the Windows runner the app's release build
   alone took 650 s (2026-12-15), against 49 s on Linux and about 1m40s
   here. The suspect is Defender's real-time scan (path exclusions, no
   process exclusions; adding them waits for the operator's word; a Dev
   Drive is the alternative). The `forge-ci.md` amendment also covers the
   keep-up timer, `forge-status` on a commit the forge never ran, and
   `xtask`'s release rebuild at the start of every run.
10. **(b) the Run fix**, **(c) the requirements split**, and **the seeds
    beside the exe** (`find_upward` still walks up to the repo's `seeds/`).
11. **The workflow graph (R325):** WF2 of the one workflow engine
    (`crates/workflows`; WF1 is its linear case), drawn and edited as nodes
    and typed edges. Its node library lists only what is configured
    (providers by their labels, never a key's value; agents and roles;
    tools; content steps). A provider's setting is declared, typed and
    written whole; one signal updates the library live. Signals that leave
    the app carry a CloudEvents 1.0 + W3C PROV envelope. Node icons extend
    the owned Lucide set with custom and animated SVG icons, all local.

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
