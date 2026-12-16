---
updated: 2026-12-15
active_lane: companion-window
dirty: false
---

# Status — where DevPULSE Labs is right now

This page is **rewritten, never appended**. History is `git log`, the PRs,
and the tag `docs-history-2026-10-12`. Read in this order: this page →
[`requirements.md`](requirements.md) (the operator's words) →
[`README.md`](README.md) (the map of every doc).

## Now (2026-12-16)

**The app opens without asking, and browses like any app (#386).** The
operator, 2026-12-16: a normal app opens and lets you browse to folders; it
doesn't ask a question first or make you type paths.
- **A first start asks nothing.** A computer with no library gets "My
  library" in the program's own `library\` (the project's, for a build),
  and the app opens. Old-layout folders beside the program are copied in
  first, with progress; the originals stay as they are. On the release exe
  from a scratch folder holding old folders, the copy and the open took
  about 0.1 s, and every file arrived
  ([shot](proof/open-and-browse-first-start.png)).
- **No typed paths.** Locate…, the Disconnected page's other library and
  the Library card's move open the system's own folder browser (`rfd` 0.18,
  inventory row 73; Linux uses the desktop portal).
- **The Library card** (status bar) gains Open another library… (DevPULSE
  restarts on it; the open one stays as it is) and Add a folder… (joined to
  the library where it is, nothing copied).
- **Gone:** the first-launch question, its name field, Bring in's fields and
  `--bring-in`. In the devtools build `DPL_PICK_FOLDER` answers for the
  browser, so `st3-ask` picks; unit tests never open a system window.
- **Not yet seen:** the folder browser on screen. It is the system's own
  window, which the proofs don't capture; the operator sees it at first
  use.
- **Found on the way, fixed in the same PR: the backend couldn't start.**
  On 2026-12-16 every port from 56905 to 61000 on this computer refused to
  bind, with no program on them and no Windows reservation listed (the host
  network service, which WSL and containers use, and Tailscale were
  running). The backend looked for a port only in 57400–57599, so neither
  the gate nor the app could start Postgres. It now lets the system name a
  free port when that range is taken (`carried.rs`, `free_port_in`, with a
  test).

**CS1 landed (#385; chat program §4.8.5): the chat window's layout.** The
pass plan is deleted; its evidence is in the PR and below.
- **The top bar is the open chat:** its title, its AI, its project (the
  folder's name) and its state. Click a live chat's title to rename it:
  Enter keeps the name, Esc leaves it. The runtime refuses an empty or
  overlong name, and the project archive keeps it. General's header is one
  "powered by" picker in the bar.
- **The rail:** Find a chat, New chat, General pinned, each activated AI
  unfolding its chats (General first, then by project, the latest five
  until Show all; several open at once), Add an AI, and People and Content
  as icons with counts on hover. People and Content open over the chat,
  with a Close.
- **The narrow rail** (under 840 px): icons with tooltips, and an AI's
  chats open beside its mark.
- **Gone:** the tab strip, the More AIs page and the full-page Content and
  Social views. Nothing they said was dropped: the catalog's tiles carry
  More AIs' next step, scan words and reason, AIs you can act on first;
  the People overlay carries Social's disabled Send and its reason.
- **Proof:** window tests 96, core 29, ColdLight 73, runtime 17; real-window
  shots at 1100×700, 1440×900 and 720×560 and of People
  (`docs/proof/cs1-*.png`). The eight scenarios that drove the tabs are
  rewritten (`chat-two-ais`, `chat-catalog-setup` and
  `chat-general-composer` replace the old ones), every target id checked
  against the code; they are not run here (known broken #18).
- **Owed:** the operator's look at the real window on the rebuilt exe.

**A1b landed (#367; [plan](plans/ai-folder.md) §4.2c):** every hook runs
the built program directly, and Codex is the third host. It holds from each
host's next session.
- **Speed, measured as each host runs it:**
  - Claude Code (Git Bash): about 50 ms a hook, against about 670 ms through
    cargo;
  - Codex (Windows PowerShell): about 575 ms, almost all of it PowerShell
    starting, which is Codex's own cost.
- **Each host has its own hook file,** written by `cargo xtask ai sync` from
  one table: `.ai/hooks/hooks.json` (Claude Code, terminal and VS Code),
  `.cursor/hooks.json`, and the new `.codex/hooks.json`.
- **A stale program rebuilds itself through cargo once** (5.7 s), then is
  fast again.
- **A live `codex exec` in this repo:**
  - quoted the session-start feed;
  - had its `apply_patch` to the requirements blocked by the guard;
  - wrote its ledger rows and saved its chat.
- **Codex trusts this checkout** (the operator's yes, 2026-12-14). Before
  that it trusted only the retired `d:\localdev\devpulselabs`.

**The retired merges (R300), [plan](plans/retired-merges.md).** Work that
never reached `main` is being merged, one PR each, on green.
- **Checked 2026-12-14** against `main` with `git cherry` and `git merge-tree`:
  - not on `main`: all fourteen `retired/*` tags (twelve of them only on
    this disk) and PR #209;
  - on `main`, or carried by a later PR: every other closed PR.
- **Twelve merges.** Each lands as a real merge commit (operator,
  2026-12-14), so `git merge-base --is-ancestor` proves it.
- **Merge 1, `rail-at-size`, landed (#366).** Git proves it: the tag is an
  ancestor of `main`.
  - It brings the chat-rail experiment, with its two arms.
  - Its finding on today's app: at 1440×900 and 1024×768 alike, Recent
    chats sits below the rail's fold, and scrolling reaches it (known broken
    #21).
- **No retired code was dropped (checked 2026-12-15, retired-merges §4e).**
  Every Rust item the retired branches added is on `main`, under its own
  name or a new one, or was left out by a named ruling.
- **The approval card shows multiple choice (#384, plan `ai-folder`
  §4.5c).**
  - **What it does now:** Claude Code's `AskUserQuestion` opens the card as
    real choices: a ring for one pick, a box for several, a description
    under each label, an "Other" field and a preview pane. The picks return
    to Claude as its answers.
  - **The buttons:** they stay inside even the 640×420 minimum, for every
    kind of round.
  - **Other AIs:** `fold_ask` takes the same choices, so any AI that reaches
    the card can ask this way.
  - **Proven live:** the operator answered through it on 2026-12-15.
- **The retired merges are done (R300):** all 16 `retired/*` tags and PR
  #209 are ancestors of `main` (#366–#383). One unmerged branch remains:
  `feat/egui-038`, another session's active egui 0.38 upgrade in
  `D:\projects\devpulselabs-egui`, which is not a retired branch.
- **Merge 11, `codex-subprocess-lifecycle`, landed (#383):** the last
  retired tag.
  - **The supervisor:** `dpl_proc::supervised`. An owned helper process is
    stopped when its owner goes, a one-shot has a deadline, and `running()`
    lists what runs (the internal build's Processes tab can read it).
  - **The ffmpeg leak:** every video ever shown used to keep an endless
    ffmpeg until the app closed, because egui's cache never let go of the
    player. That was known broken #19, now fixed: players nothing painted
    for 2 s are evicted, and their ffmpeg stops.
  - **The other helpers:** the Lottie player no longer waits forever; the
    renders, the recorder's finish, pdftoppm and the Lottie export are
    bounded; the coach overlay is owned (plan §4d).
- **Merge 14, `old-clone-main`, landed (#382):** a record merge; A1 and A1b
  superseded the old clone's first `.ai/`.
- **Merge 13, `stale-chat-draft`, landed (#381):** a record merge; #332
  reconciled it file by file.
- **Merge 12, PR #209, landed (#380):** recorded with `main`'s
  tree; its carousel is already C2a, its N1 rename was withdrawn, and
  "Looks → Themes" contradicts R286. Taken: the names that called a theme a
  "look" (`theme_enter`). Two more tags were found (16, not 14): merges 13
  (`stale-chat-draft`) and 14 (`old-clone-main`), then 11 (plan §3, §4c).
- **Merge 10d, the record merge of `providers-carousel`, landed (#379):**
  the tag's history with `main`'s tree,
  and its six plan docs checked one by one (plan §4b). The cowork plan's
  owed work is now chat-program passes CS1–CS6 beside C4a.
- **Merge 10c, brainstorm, landed (#378):** every AI that
  can propose is asked (Imagine, and Codex in a session the board owns),
  each idea names its proposer ("Codex" on the board), a wave is one undo
  step, and a wave that never answers ends at 120 s. The board's host code
  moved into `crates/app/src/chat/brainstorm.rs` (plan §4b).
- **Merge 10b, MCP connectors, landed (#377):** the `+`
  menu's Connectors entry shows Codex's MCP servers, what needs you first,
  and a sign-in page held behind a button. Web search can stand on a
  usable web-search connector ("available": the AI decides). Codex now
  earns Modes, so 10a's Thinking chip can be switched on. A refused list or
  sign-in no longer marks Codex failed (plan §1).
- **Merge 10a, Codex models and modes, landed (#376):** the composer's
  Thinking mode reaches Codex as `effort: "high"`, gated by what the model
  advertises (`model/list`); other modes are refused by name. Merge 10 is
  four parts (plan §4b).
- **Merge 9, `lucide-m2-migration`, landed (#375):** real code.
  - ColdLight's surfaces and ink are generated from `tokens/slots.json`.
    The surfaces are near-identical; muted text is lighter (+22) and subtle
    text darker (−30). Each is retuned by one step in that file.
  - Font roles (`cl::type_id`) and `cl::alpha` are in 23 slide files.
  - Every Phosphor glyph is now a Lucide icon.
  - The drift ratchet is in the gate (known broken #22).
- **Merge 8, `guided-workflow-snapshot`, landed (#374):**
  R300's "fold it all in" is met (the interop crate lives in
  `dpl-workflows`). Not taken: the delivery bot (R300), and two unwired
  drafts that would have taken the Coach out of the customer build.
- **Merge 7, `old-clone-uncommitted` with both `wip-c1` tags, landed
  (#373):** no code is taken (an HTML chat mock, out by R271;
  old journals and docs; `CLAUDE.md`, replaced by A1). It found two things
  `main` lost: two operator quotes (cards, below) and C4a, shared
  conversation context between providers, owed as a chat-program
  amendment beside R321.
- **Merge 6, `estate-fjall-moka`, landed (#372):** no
  code is taken. The estate crate landed in July and has grown since, and
  the workspace has Fjall (newer) and Moka.
- **Merge 5, `coach-seam-s3b-foundry`, landed (#371):**
  no code is taken, because #321 landed the Foundry inside `dpl-coach-pack`
  on 2026-11-11.
  - Checked file by file: the crate's files differ only by #321's import
    and path updates.
  - Of the lines the tag added to the shared files, `main` holds all but
    the crate rename and one alias.
  - Its pass plan, landed but never deleted, is deleted now.
- **Merge 4, `stash-crate-consolidation-review`, landed (#370):** no code is
  taken, because #213 squash-merged its four commits on 2026-08-07 (all
  nine files byte-identical).
- **The rest, checked 2026-12-15** (plan §1): they hold work `main` never
  had, from 0 of 52 changed files (Lucide M2) to 37 of 73 (guided
  workflow).
- **Merge 3, `authoring-c-editor` with `authoring-b-gallery`, landed
  (#369):** both tags are in `main`'s history, and no code was taken.
  - Passes B and C built the four-bucket gallery the operator red-penned
    (R131).
  - #136 replaced it with the shelf picker and the carousel; #141 salvaged
    the overlay editor.
  - Still open from #136's salvage map: the filmstrip, with its `DraftCard`.
- **Merge 2, `coach-teacher-dev-t0`, landed (#368):**
  - Teacher-dev T0: the runtime-event vocabulary on the seam, the fabric
    and the ledger;
  - its five tests pass, alongside `main`'s in those crates;
  - its Linux lane caught a race in the composer intake tests from #365,
    fixed in the same PR;
  - its program plan, `plans/coach-teacher-dev.md`, is kept with its links
    fixed.
- **#365 merged** (video project handoff) on three green lanes, first, so
  only one PR is open.
- **Requirement cards owed** (the guard accepts only the approval card; its
  server timed out at this session's start, because its first build took
  1m27s against a 30 s limit; it is built now):
  - R321, approved by the operator: their 2026-08-03 cowork words and their
    2026-12-14 sentence;
  - to ask: the operator's 2026-08-14 words in the Teacher-dev plan's old
    status, asking for the work to be planned and built in passes without
    rushing.
  - to ask, from the old-clone snapshot (merge 7): the operator's 2026-07-21
    words on every provider in one chat with route awareness and tabs, and
    their 2026-10-18 words on signing in to subscriptions and sharing state
    between frontier AIs.
  - to ask, from merge 8 (2026-12-15): the operator's words that the Coach is
    built into the customer version, so the AI can demonstrate, work as the
    user and teach.
  - to ask, from merge 9: the operator's 2026-08-04 words on
    After-Effects-class editing, every font available everywhere, and fonts
    from outside folders (the resource-matrix plan's §0).
  - approved by the operator (2026-12-15), authored rather than verbatim
    (their ruling that day: a requirement is written up as a senior
    developer would, and every assumption is asked): the chat window's
    layout, with its four answers (CS1, chat program §4.8.5);
  - to ask, from merge 14 (`retired/old-clone-main`, `CLAUDE.md`,
    2026-12-01): the operator's words on golden patterns per boundary;
  - to ask, from merge 10d (`retired/providers-carousel`): the 2026-08-02
    providers-carousel words (four), the 2026-08-03 pattern-library words,
    the 2026-08-04 kernel-boundary words, and the crate-merge words (one
    dated 2026-08-03, one undated). R321 covers the 2026-08-03 cowork
    words;
  - approved by the operator (2026-12-15), word for word: their message
    that the multiple-choice window be available for any AI they work with
    to trigger, captured as a pattern, with question workflows linked A to
    Z that always end in a developer plan with milestones and sprints. It
    extends R320. Ruled the same day: the card serves the coding AIs and
    DevPULSE's own AIs, so it becomes a chat Interaction Library component.
    Planned after the retired merges.

**Chat reconciliation.** All 206 working-tree entries in the retired checkout were compared with `709deff1` and its history. Of these, 145 match the same path on main, 22 match another path, 28 match earlier revisions, and 10 are absent on both sides. `CLAUDE.md` consists entirely of the two recorded conflict stages. All 18 chat-related entries match current files byte for byte. #332 already integrated the useful draft changes. The retired checkout remains available for inspection.

**Video project handoff.** WiredFRONT → Editor → Workflows → Start explainer opens the production bible. Start blank, open a saved bible, or promote a converged brainstorm from Chat. Create storyboard writes a new run containing the bible, tailored workflow, storyboard and slide drafts. Local style references in the source folder travel with the run. The original input stays available for another edit. The panel reports skipped generation and render stages. The final native fixture passed 14 steps at 1100×700 and 1280×778.4. The wider request fit the available monitor height. [Native form](proof/video-project-handoff/production-bible-1100x700.png) · [Native result](proof/video-project-handoff/storyboard-result-1100x700.png). [Guided explainer](plans/explainer-guided-workflow.md)

**Chat qualification.** The earlier native run at `b635da11` passed seven of eight authored scenarios. Assist and Imagine needed retries after transport disconnects. The reproducible Grok failure occurred when a saved read-only conversation hid a pending device prompt. The archive now keeps the transcript visible throughout authorization. The window regression checks the displayed code, Copy intent and return to read-only history. A real native run passed all 13 checks in the clipboard-preserving Grok scenario. It checked that Copy was enabled and left the click to the window test. Live subscription turns, mixed-provider room execution and per-participant native resume still need qualification. [Chat program](plans/chat-native-program.md)

**T1.** The approved [gate pattern](../.ai/patterns/gate.md) now describes how to prove an observable outcome, preserve a failed drill, test real Postgres persistence, and qualify native subscription resume. The original draft is available at `449bd60`. R318–R320 record the visual asset, shared-room and project organization requirements.

**ST5c landed (#358): a location follows its folder**
([`plans/portable-storage.md`](plans/portable-storage.md) §4h, approved
2026-12-10). Asked 2026-12-08 and 2026-12-10: nothing about a linked folder
is hardcoded; it follows its folder, and you can point it somewhere new in
the app.
- **Each location knows which drive and which folder it is** (the new crate
  `dpl-volume`): on Windows the drive's serial and the folder's file ID, on
  Linux the filesystem's UUID and the folder's inode. Nothing is written
  onto the drive.
- **An offline location comes back by itself:**
  - opened by its identity wherever it went on its drive, under any letter
    or name (Windows);
  - at the same path on another letter (as before);
  - or found by a search near where it was, by its files. The search runs
    only on the watch thread, never before the first paint.
- **Change folder…** is on every location row, online or offline, in place
  of the offline-only Locate…. It opens Browse beside the folder.
- **A folder in the Recycle Bin is never taken back,** though it keeps its
  identity there.
- **Proven:**
  - tests: `dpl-volume` 4, `dpl-roots` 64 (4 new), Composer 1 new;
  - a scratch real-exe drill, where a folder renamed and moved while the app
    was closed, and one on a removed `subst` letter, were both found at
    launch, and one moved into a bin stayed offline;
  - shots at 1280×800 and 1100×700;
  - the full `cargo green` on Windows passed: 1,651 tests passed, 0 failed, 6 ignored, with the structure audit, Clippy, the release build and smoke.
- **`main`'s hosted run after #358:** Windows green; both Linux lanes failed
  one test, which fed Windows `\` paths that Linux reads as one folder name.
  Every other ST5c test passed on both. #360 fixed the path fixture.
- **Also fixed:** a `--screenshot` run left the app's Postgres running when
  it exited; it now runs the app's exit path first.
- **Your two linked folders,** `video` and `audio`, joined in ST5b while
  their folders were already gone, so nothing knows them. Tap **Change
  folder…** on each (Composer → LOCATIONS) when you know where they are, or
  **Remove**.

**M8 landed** (#356): this computer remembers its libraries
(`libraries.json`); a DevPULSE without a `roots.toml` opens the last one
without asking; the bring-in re-points locations. **Waiting on your tap:**
the library at the checkout is still the old layout, so the release exe
shows **Bring in my existing library…**; **Move it** brings it into
`D:\projects\devpulselabs\library` (374 files, 175.8 MB) and registers it.

**Dependencies and portable build.** #362 integrated 18 of Dependabot #359's 23 updates. These include `process-wrap` 11, `windows-sys`
  0.101, `jsonschema` 0.61, `agent-client-protocol` 5.7 and `toml` 1.2.
  #363 subsequently updated `serde` and `process-wrap`. Its local and three hosted gates passed. The merged `main` run passed on all three platforms.
- **egui stays at 0.36.** #359 moved `egui` to 0.38 but `eframe` and
  `egui-wgpu` only to 0.37, so it failed on all three lanes. The whole
  family at 0.38 is a migration in its own right:
  - `egui::Event::Screenshot` is gone, and the screenshot harness and
    EguiPilotAI use it;
  - `Id::new` is deprecated at 623 call sites in 50 files;
  - `WidgetType` became `Role`.

  Dependabot now holds the egui family's minors for that milestone.
- **The forge's merged branches are deleted.** All nine were the exact
  heads of merged PRs (#350–#361), and the forge's `main` is now GitHub's.
- The portable copy at `C:\DevPULSE Test` was verified at #362. Its two executables matched the checkout release, all six depot tools verified, and the native bring-in page opened against scratch state.

**The forge is green again** (run 38: Linux 3m54s, Windows 13m10s), merged
as #361. It had been red since BE1 (run 24,
2026-12-06), because its runners had no Postgres 19.
- **Postgres 19 is on both runners:** the bootstraps were re-run on
  platinum on 2026-12-10, at your word.
- **Three bootstrap bugs were fixed:** a silent SIGPIPE exit on Linux, an
  uncaught execution-policy error on Windows, and a Windows verify that
  could never pass.
- **One ST5c test assumed an identity** that a ZFS container doesn't have;
  it now names its own.
- **Details** are in [`plans/forge-ci.md`](plans/forge-ci.md) §8.

**D: filled to 0 bytes on 2026-12-10.** With your yes, `cargo clean
--profile dev` freed THE checkout's `target\debug` (219.6 GiB of build
cache), and D: had 726 GB free after.

**BE-C landed** (#355): DevPULSE runs its own Postgres 19.0, pinned in the
tool depot. It starts with the app, comes back if it stops, is shared
between windows, and writes the library's `portable.sql` when the last
window closes. The release exe's depot has it.

**BE2 landed** (#353): saved bots in New chat, the work taxonomy, and the AI
stores off Turso. **BE1** (#351, #352): the one backend adapter.

**D1 landed** (#350):
- Claude Code (and Cursor) can see and act on the running app through
  `dpl-dev-drive`.
- Every action waits on the approval card inside the app.
- A card closes itself when its asker stops waiting.

**Owed:** the operator's live allow on that card. Three asks expired
unanswered; the allow and deny paths are proven by tests.

**D0 landed** (#348):
- the app's one AI home is `.userdata/.ai`, never mixed with the repo's
  `.ai/`;
- `dpl-grant`, the one approval primitive, with "Approve with my changes";
- the seam locked by a token for each launch.

**Asked 2026-12-06,** on the test card: a toggle to collect dev stats
(time, tokens and other measurements), shown visually. It is A4, the
ledger view grown into dev stats.

**A3 landed** (#347): the golden patterns (`.ai/patterns/`), the
architecture law following them, and the requirements guard. **A2** (#344
and #346): the devtools gate and the approval card.

**The forge landed** (#342 Linux, #343 Windows). Every branch pushed from THE
checkout runs `cargo green` on the platinum server before the PR merges.
`main`'s run after #343 was green on both forge lanes (Linux 2m20s, Windows
14m08s) and on all three hosted lanes.

**A1 landed** (#341): one home in `.ai/`, loaded by Claude Code as the plugin
`devpulse`; hooks that are code; the ledgers; chats saved by code; `AGENTS.md`
as the one contract.

**M2 landed** (#339, `b9370fe`). `main` is green on Windows, Linux and
Linux ARM.

**How to run it today:**
- `target\release\devpulselabs.exe` is rebuilt from `main` with each
  landing (A2: 2026-12-04), with the tool depot staged beside it.
- There is no published release; the nightly was deleted under R316.
- No `roots.toml` sits at the project, and the project still holds the
  legacy `content/` tree, so the release exe offers to bring in the existing
  library (shot 2026-12-08).
- The dev run (R278) has not run since 2026-10-20: that is the last line
  of `target\debug\dev-run.log`.

**Decided 2026-12-01, in this order** (decisions for work, not
requirements; recorded in
`D:\projects\devpulselabs-salvage\HANDOFF-2026-12-01.txt`):

a. **The `.ai/` plugin.** Everything AI-related lives and loads under
   `.ai/`:
   - the Claude and Cursor setup;
   - the golden patterns, one per major boundary;
   - the saved chats, which code names and saves automatically, using no
     tokens and ignored by git.

   The work also includes:
   - **An edit-and-fold dialog,** built as a Claude Code plugin. The
     question sits on the left and an editable example on the right. The
     AI folds the operator's edits into one version, then executes. Every
     round is kept as data.
   - **A deterministic hook** that refuses a requirements edit unless a
     confirmed "Record this as a requirement?" prompt carries the exact
     text. The hook never ships before the dialog.

   Verified constraint: Claude Code loads project setup only from
   `.claude/`.

   **Throwaway proof (2026-12-02).** It ran in the session scratchpad, and
   the user's plugin config was restored to its backup afterwards.
   - **Claude Code: `.ai/` works as the plugin root.** One folder held the
     plugin and its marketplace (`.ai/.claude-plugin/`), one skill and one
     start hook. In a headless run the skill was available and the hook's
     line reached the model.
   - **The committed settings can point at it by a relative path**
     (`extraKnownMarketplaces` `./.ai`, plus `enabledPlugins`). The first
     session registers it, and it loads from the second. It loads in place,
     so an edit to `.ai/` applies at the next session.
     - This was proven through `--settings`.
     - The plain project-settings route also needs each person to trust
       the folder once. That is documented, not run.
   - **Cursor cannot load `.ai/`.** cursor.com's docs now redirect to
     docs.grok.com ("Grok Build").
     - It loads rules only from `.cursor/rules/*.mdc`, and plugins only
       from the user's home or a git marketplace.
     - It reads `AGENTS.md`.
     - It runs hooks from `.cursor/hooks.json`, and from
       `.claude/settings.json` by default, with commands relative to the
       project root.

     So Cursor keeps a thin `.cursor/` that points into `.ai/`.
b. **Run fix.** Run opens the show in an ordinary window on the app's
   display:
   - no ask modal, nothing remembered, and a show already open is left
     alone;
   - a "Move to the other display" button appears only when 2 or more
     displays are reported;
   - the Remember row and the words "big screen" go.

   The code is `crates/hubs/present/src/lib.rs`: the blurb at :44,
   `run()` near 569, `settle()` near 656 and `ask_ui()` near 783.
c. **`requirements.md` into one file per group,** plus a README of links.
   The text moves word for word and the R-ids stay. The grouping is shown
   for approval before anything moves.
d. **Tests.** The reviewed guidance lives in [the gate pattern](../.ai/patterns/gate.md). The December 1 draft is preserved in `449bd60`.
   - The held results are in
     `D:\projects\devpulselabs-salvage\session-2026-12-01\`.

**Also decided 2026-12-01** (the operator's answers to the audit; decisions
for work, not requirements):
- **The pattern rule is adopted: code defines kinds, data declares
  instances.** See below. It lands in (a)'s golden patterns.
- **(a) starts with a throwaway proof.** A tiny plugin proves loading from
  `.ai/` in VS Code Claude and in terminal Claude, and Cursor is checked.
  This comes before the real plugin or any file move.
- **The in-app AI may drive the app in the internal build only, with each
  action approved.** The customer build never has it. AGENTS.md is amended
  to say so.
- **After a–d come the components, M3–M5** (R316), ahead of the backbone
  (R312) and the internal build (R313).

**Audit 2026-12-01: the operator's capability list against the code.** Every
item is ruled. Each waits on one of five foundations that are not built:

| Foundation | Unlocks | State |
|---|---|---|
| F1. One component runtime that works in a running show (M3–M5, then LS4c) | picking a premade template from the Library; interactive components; tap-to-play video with pause; moments that open a modal | 9 of 28 components on the M2 pattern. Interactive cards respond only in the gallery. Slide video is muted and looped with no pause (`crates/video/src/lib.rs`). The slide's `recipe` field is reserved and unused (`crates/doc/src/lib.rs:95`). Library has no "use this". |
| F2. A Claude Code connection, a channel for role instructions, and a room runner (RM2–RM4) | Claude and Codex in one channel, each with a role | Only Codex and Grok have adapters (`crates/ai/core/src/catalog.rs:658`). Roles and rooms are data only; nothing runs a room. |
| F3. A ruled path for the in-app AI to drive the app, with checks on the seam | impersonation (R24, R103); the AI demonstrating in the viewport | Ruled 2026-12-01: internal build only, each action approved. AGENTS.md still says devtools builds only, until it is amended. Chat only tags its buttons for tests. |
| F4. Windows UI Automation, plus each app's own route (Blender's Python) | working with external apps; scanning an app's inputs; Blender | Scanning and the coach run on Linux only (`crates/coach-runtime/src/lib.rs:278`). The Blender bridge is a research spike. |
| F5. A supervisor that starts, tracks and shows the background programs, plus the Postgres backbone (R276, R312) | clear services and a visible startup | The carried Postgres backend landed in #355. Showing service startup remains open. |

Machine awareness works on Windows: installed and running AIs, scanned once
at startup (`crates/ai/host/src/machine.rs`). Workflows run, but no stage
calls an AI, drives an interface or runs a tool.

**The pattern rule (adopted 2026-12-01).** The
code follows one consistent pattern: each list is a Rust registry function
with a census test (`docs/design/architecture.md` §4, the census law). That
is safe, but it compiles *instances* in, so each new AI, workflow, template,
role or room needs a code change and a rebuild:
- the AI catalog is JSON compiled in, by law (the architecture's
  `dpl-ai-core` row), which conflicts with AH2, add any AI (R305–R307);
- the built-in workflows are written in Rust
  (`crates/workflows/src/lib.rs:1047`), though `WorkflowDoc` already loads
  and saves from disk;
- painters are chosen by component id (`crates/slides/src/registry.rs:92`);
- tool depot ids are Rust constants (`crates/tools-deps/src/lib.rs:21`);
- tests pin hand-written lists: the Codex and Grok adapters, and the usage
  adapters.

The rule, for the golden patterns in (a): **code defines kinds, data
declares instances.**
- *Behaviour* is Rust, registered once per kind: a painter per body kind, a
  provider protocol, a workflow stage kind, an app driver.
- *Instances* are schema-checked documents loaded at runtime from the
  library or `.ai/`, with compiled-in copies kept only as seeds: templates,
  workflows, AIs, roles, rooms, tool entries and app packs.

The architecture's census law and `dpl-ai-core` row are amended in the same
commit as the audit table.

## Known broken (rechecked 2026-11-29 unless marked)

1. **A cold first launch can sit blank for about 25 seconds** before the AI
   sign-in checks finish. Seen in the release exe's log on 2026-11-29. The
   cause is not confirmed.
2. **Scenarios are not hermetic.** Chains share scratch libraries under
   `target/eguipilotai/`. They pass in their documented order on fresh
   libraries, and fail when run alphabetically over old state.
3. **EguiPilotAI cannot photograph a child window.** eframe delivers no
   screenshot for an immediate or a deferred viewport, so
   `platform-sees-providers` and `providers-control` fail.
4. **Rescan sees only the top of `content/inbox`** (`scan_inbox`,
   `crates/index/src/lib.rs:465`).
5. **`content/artifacts.db.corrupt`** (2026-07-24). Never delete it. Not
   proven to be fixed by RS2.
6. **The library is about 15 parallel systems,** and its folder walkers
   disagree on file types, links and depth (audit 2026-12-01; the walker
   list came from a code search, not re-read).
7. **`promote_asset` could delete a shipped backdrop**
   (`crates/composer/src/import.rs:282`; reached only from a test).
8. **The editor status bar is too short** (`status_h = 58.0`,
   `crates/composer/src/lib.rs:3577`).
9. **A failing Lottie renderer is reopened every frame.**
10. **The release zip ships without the tool depot.**
11. **Codex is not smooth** (verified 2026-10-20):
    - the depot's Codex lacks `codex-resources/` and `codex-path/`;
    - unmapped notifications become UNKNOWN cards;
    - native resume is written but off.
12. **Columns, charts and the interactive cards paint only their words on a
    real slide** until M3–M5.
13. **No engine shows its startup** (R276).
14. **Analytics can write but not query** (no DataFusion).
15. **The UI still states the old split**: "Raw material, never app
    ingredients" and "ADR-010 is this hub's law"
    (`crates/hubs/wiredfront/src/lib.rs:42`, `:1518`).
16. **Orphans:** `dpl-estate`'s `Tree::Docs` and `Tree::Manifest`, and
    `dpl-engine-ae` has no dependent.
17. **Chat** (not rechecked):
    - Log in before a project exists reaches "choose a project first";
    - Attach says it is not connected;
    - Grok's crate re-exports its runtime from its root;
    - live sign-in and native session continuation still need operator qualification.
18. **Green says more than the tests prove** (2026-12-01).
    - Each flow scenario run alone on a fresh library: 41 pass, 21 fail and
      20 are skipped.
    - A hand review found five real defects behind unit tests that pass.
      Gemini's sign-in is a dead end. Cursor has no usage adapter. Two
      tests never exercise what they name, and one loops over an empty
      list.
    - The details are held with (d).
19. **The app has no audio anywhere.** (The looping video that kept its
    ffmpeg after the slide was gone is fixed by retired merge 11.)
20. **Plans are not pruned.**
    - The November review counted 60 plan files, and some marked implemented were never
      deleted: private-tool-depot and recorder-stop-save. (coach-seam-s3b
      was deleted with retired merge 5.)
    - `plans/product-vision.md` has awaited the operator since 2026-07-30.
21. **Recent chats sat below the chat rail's fold** at 1440×900 and at
    1024×768 (the `chat-rail-at-size` experiment, 2026-12-14). CS1 puts
    each AI's chats directly under its row; the experiment's arms are
    rewritten for it but not rerun (#18).
22. **Design-system drift: 241 named bypasses** of ColdLight, counted by
    the drift ratchet (merge 9).
    - By kind: stock fonts 92, controls outside the trait system 78,
      hand-typed colours 28, old bespoke frames 25, hand alphas 18.
    - The worst crates: chat window, Coach hub and Workbench.
    - It is baselined, so `cargo green` fails on any increase; each count
      can only go down from here.

**Fixed:**
- an approval card staying open after its asker gave up, and reads waiting behind an open card (D1);
- the agent seam answering any request with no check (D0: a token for each launch);
- `cargo green` never checking the devtools feature (A2);
- a second copy colliding silently on the estate, the seam's port, the
  index and the capture chords (RS2);
- the Providers list running off the window (RS2);
- the debug app crashing on two lessons with one title (RS1);
- right click opening the navigator instead of going back (RS1);
- the arrow keys doing nothing while the teleprompter's window had focus
  (RS1).

## Waiting on the operator

**Start DevPULSE once** (dev run or the release exe): your old folders come
into `D:\projects\devpulselabs\library` by themselves, a copy, and it opens.
Then the Library card (status bar) has Open another library… and Add a
folder…, in the system's folder browser.

**Look at CS1 on the real window**: the top bar, the rail, People and
Content, and the narrow window. It merged on the local gate (R304; the
operator, 2026-12-15).

**Owed on the operator's own setup:**
- **A1, A2 and A1b in Cursor:** open Cursor once in this repo. There should
  be one `milestone-loop` skill (no `session-os`), one ledger row per event in
  `.ai/ledger/`, no doubled baseline run, and the `devpulse-fold` MCP server
  connected. Cursor's hook shell is not measured: its hooks run
  `target/debug/xtask` by plain path, which bash and PowerShell run but
  `cmd` does not.
- **A1b in Codex:** at the next Codex session in this repo, trust its four
  new hooks once (Codex asks).
- **The keep-up timer on platinum.** Auto mode blocked my install twice. The
  script is in the runbook ("Forge CI"); run it, or allow it once in the
  default permission mode.
- **Forgejo:** delete the tokens `devpulselabs-push` and
  `devpulselabs-setup-2026-12-03`, and cancel run 1.
- **The old `devpulselabs-pg` Docker container** is no longer used;
  remove it when you like.

**Decisions:**
1. **Whether to record the 2026-12-01 capability message as a
   requirement.** Blender and "other tools" have no ruling yet. R317 remains reserved for this decision, asked by its own card with the exact text.
2. **`AGENTS.md` still says never delete `D:\localdev\devpulselabs`** (moved
   there word for word from `CLAUDE.md`). The operator is deleting it, so
   the edit needs approval.

**Plans:**

| Plan | State |
|---|---|
| [(a) `.ai/` home](plans/ai-folder.md) | Approved 2026-12-02; amended 2026-12-03, 2026-12-04 and 2026-12-06. A1 (#341), A2 (#344) and A3 (#347) landed; A4 (with dev stats) and A5 next. |
| [AI drives the app](plans/ai-drives-the-app.md) (D0–D4) | Approved 2026-12-06. D0 (#348) and D1 (#350) landed; then D2 (the in-app chat), D3 (your AIs in one view), D4 (workflows the AI fills). |
| [Forge lane](plans/forge-ci.md) | Approved 2026-12-03. Both lanes landed (#342, #343). Backlog: mutation testing, EguiPilotAI drills, nightly builds. |
| (b) Run fix | Not written. |
| (c) Requirements split | The grouping is to be shown before anything moves. |
| (d) Tests | T1 review complete. The gate pattern records current practice and future automation. The December 1 audit remains available for follow-up. |
| [Move and organize](plans/organize-code-and-data.md), R311, R316 | M1, M2, M6, M7 and M8 (#356) landed; then the operator's Move it; M3–M5 later. |
| Moments, R314 | Not written. |
| [Backbone (Postgres)](plans/backend-postgres.md), R312 | One adapter, bots, Dragonfly; amended 2026-12-08 (§3.9, the app runs its own Postgres 19). BE1, BE2 and BE-C (#355) landed; BE3 next. |
| [Internal build](plans/internal-build.md), R312, R313 | IB1, then code context. No code. |
| [AH2: add any AI](plans/chat-ah2-any-ai.md), R305–R307 | Approved 2026-11-19. No code. |
| [Recording for AI](plans/recording-for-ai.md), R294 | RA1a landed. RA1b onward open. |
| [Run on any screen](plans/run-on-any-screen.md), R314, R315 | RS1 and RS2 landed; (b) simplifies it. |
| [Portable storage](plans/portable-storage.md) | ST1–ST3, ST5 and ST5c (#358, a location follows its folder, §4h) done. |

**Owed on the operator's own setup:**
- a two-screen Run after (b) lands, on Windows and on the GB10;
- the library move: open the release exe, tap **Bring in my existing
  library…**, check the list (374 files, 175.8 MB, into
  `D:\projects\devpulselabs\library`), then **Move it**;
- after ST5c: plug in a USB drive holding a linked folder on another letter
  and see it come back by itself; give `video` and `audio` **Change
  folder…** or **Remove**;
- Codex's four click checks (CW1).

## Next, in order

0. **The companion window and its measurement** (the operator's answers,
   2026-12-15): a native ColdLight window that extends the approval card;
   prose against structured answers decided by measuring both; four
   metrics to start (tokens and cost per turn, time per step, questions
   and answers, files and lines changed); one installable `.ai` kit. Its
   pass plan comes first. The owed quote cards are not worked on: the
   operator, 2026-12-15, wants code and features, not quotes.
0b. **CS2 to CS6** (chat program §4.8.5), in order, starting with the
   project axis.
1. **Chat, before new room implementation (R319).** Resolve the outstanding native drill findings. Then qualify a real provider turn and native resume, and reconcile the shared room log, participant identity, and each participant’s native session reference with BE3. The room acceptance test is a shared exchange followed by a restart and continuation in the same provider sessions.
2. **M8's done-when checks on the real library,** once its first start has
   brought the old folders in. Then the USB check and `video`/`audio`.
3. **The egui 0.38 migration,** a milestone with its own plan: the whole
   family at once, the screenshot harness and EguiPilotAI on the new
   capture API, and `Id::new` at 623 call sites.
4. **The forge's speed,** a `forge-ci.md` amendment for approval. In
   run 23 the Windows lane's release build took 9m12s of its 12 warm
   minutes (Linux 49s, this laptop 1m46s, for the same one crate). The
   suspect to test is Defender's real-time scan, which has no process
   exclusions. The amendment also covers the keep-up timer and
   `forge-status` crashing on a commit the forge never ran (`null`
   statuses).
5. **D1's live allow,** when the operator is at the app (one minute).
6. **BE3:** chats on the backend, live through Dragonfly.
7. **D2,** then **BE4** (Turso removed), **A4** (dev stats), **D3**, **D4**,
   **BE5 to BE7**, then **A5**.
8. **(b)**, then **(c)**, the remaining test audit, and **M3–M5**, the components.
9. **The seeds beside the exe:** `find_upward` still finds the repo's
   `seeds/` by walking up from the exe; it needs its own plan.

## Hazards outside this repo

- **Claude Code trusts a folder by its exact path string.** This folder is
  trusted as `d:/projects/devpulselabs`. A session started as
  `D:\projects\devpulselabs` (capital drive letter) counts as untrusted, so
  it silently ignores `.claude/settings.json`, and with it the `devpulse`
  plugin. Seen 2026-12-03 in headless runs. Start from the trusted spelling,
  or trust the other spelling once.
- **The first trusted session after A1 only registers the plugin**; the
  hooks and skills load from the next one.
- **The card answers Claude's permission prompts.** Its hook and server
  start with `cargo run`, so the first prompt after a code change waits for
  a build, and a build already holding the target folder makes it wait
  longer (hook limit 30 minutes). Close the card to fall back to Claude's
  own prompt.

- **Public CI uses hosted runners.** Never reconnect a self-hosted runner to
  public PR workflows. Since R304, merges do not wait for the hosted checks;
  when the operator says "on green", wait for them.
- **`D:\localdev\platform_devpulse`'s `cargo xtask run-dev`** kills every
  `xtask.exe` at startup. If `cargo green` dies silently with exit 1, that
  is why: check its `run-dev.log`, then re-run.
- **Screenshot pixel size is the window size times the display's scale.**
  Compare runs by the footer's `dpr`.
- **The second clone, `D:\localdev\devpulselabs`, is retired**
  (`dpl.retiredCheckout`). Never work in it. CLAUDE.md says never to delete
  it either; see decision 3.
- **Today's decisions and held results live outside the repo** in
  `D:\projects\devpulselabs-salvage\`, until (a) brings them in.
