# Merge every retired branch onto `main`, one PR each, on green

**R300** and its ruling (port each, one PR each), restated by the operator
on 2026-12-14 as merging each one on green. **Status:** executing. The
operator's instruction is the approval;
this plan records how each merge is resolved.
- Merge 1 (`rail-at-size`) landed in #366, a real merge commit.
- Merge 2 (`coach-teacher-dev-t0`) landed in #368. It also fixed a race in
  the composer intake tests from #365.
- Merge 3 (`authoring-c-editor`, holding `authoring-b-gallery`) landed in
  #369. It takes no code, by the operator's ruling (R131): #136 replaced that
  design, and #141 salvaged the overlay editor.
- Merge 4 (`stash-crate-consolidation-review`) landed in #370. It takes no
  code: #213 squash-merged its four commits on 2026-08-07 (all nine files
  byte-identical), and the stash's one untracked plan is on `main`, newer.
- Merge 5 (`coach-seam-s3b-foundry`) landed in #371.
  It takes no code: #321 landed the Foundry as `dpl-coach-pack::foundry` on
  2026-11-11 (checked file by file). Its pass plan, landed but never
  deleted, goes with it.
- Merge 6 (`estate-fjall-moka`) landed in #372. It
  takes no code: the estate crate landed in July (exact content) and has
  grown since; the workspace has Fjall, newer, and Moka.
- Merge 7 (`old-clone-uncommitted`, holding both `wip-c1` tags) landed in
  #373. It takes no code: the HTML chat mock is out by R271, the
  journals and old docs by one truth, `CLAUDE.md` by A1. **It found two
  things `main` lost, now owed:** two operator quotes that `requirements.md`
  lacks (2026-07-21 and 2026-10-18; requirement cards), and C4a, shared
  conversation context between providers (a chat-program amendment, beside
  R321).
- Merge 8 (`guided-workflow-snapshot`) landed in #374.
  R300's "fold it all in" is met: the interop crate is `dpl_workflows::interop`
  with its tests and example, and every other added line is on `main`. Not
  taken: the delivery bot (R300 ruled built-in auto-merge) and two drafts
  never wired in that would have taken the Coach out of the customer build
  (the operator, 2026-12-15: the Coach is built into the customer version).
- Merge 9 (`lucide-m2-migration`) landed in #375: real code,
  ported onto today's ColdLight and components.
  - `surface` and `ink` are generated from `tokens/slots.json`.
  - Font roles and `cl::alpha` are in the 23 slide files the tag touched.
  - Lucide M2 is finished, including six Phosphor uses added since August.
  - The drift ratchet is in the gate, baselined at 242, so counts only go
    down.
  - Its proof shots caught a hub-header icon printed as text, which the tag
    also had; fixed.
- Merge 10a (Codex models and modes) landed in #376.
  - `model/list` is read into each model's capabilities.
  - The composer's Thinking mode rides `turn/start` as `effort: "high"`
    when the default model advertises it; every other mode is refused by
    name.
  - Live: the installed Codex 0.177.4's default model (`gpt-6.3-astra`)
    advertises `high`, and no model supports personality.
  - 10a to 10c merge by squash. Only 10d, the record merge, uses `--merge`.
- Merge 10b (MCP connectors) landed in #377.
  - `dpl-ai-core` holds the connector kinds as data: each server's sign-in,
    its one connection state (fed by the list and the startup
    notification), its tools, and one `McpDirectory` per AI that folds
    every page and change.
  - Codex lists its servers page by page, starts a sign-in and re-reads
    its settings. A refused list, sign-in or model catalogue is its own
    event, never a provider failure (one would have marked Codex failed
    and dropped its session list; 10a's `model/list` refusal had that
    defect).
  - Chat: the `+` menu's Connectors entry opens a ColdLight panel. It shows
    what needs you first, each state in words and colour, tools on hover,
    and a sign-in page held behind a button. The app opens only the page
    Codex handed over.
  - A mode is now carried, available or refused: web search stands on a
    usable connector whose tool searches the web, and the send says the AI
    decides whether to use it. Codex earns the Modes capability once its
    model takes a mode, so the Thinking chip 10a wired can be switched on.
  - Live (both the installed 0.177.4 and the pinned 0.163.0): eight
    servers in one page, one signed out; 974 tools on one server, 51 of
    them file, mail or issue searches and none a web search, so the
    markers are narrow (`web_search`, `search_web`, `search_the_web`).
- Merge 10c (brainstorm) landed in #378: every AI proposes to the board,
  and each idea names its proposer.
- Merge 10d (the record merge) landed in #379 as a real merge commit, so
  `retired/providers-carousel` is an ancestor of `main`. The chat window's
  layout was ruled while planning it (CS1, chat program §4.8.5).
- Two more tags were found on 2026-12-15 (`git tag -l 'retired/*'` lists 16,
  the table had 14): `stale-chat-draft` and `old-clone-main`, merges 13 and
  14 (§3).
- Merge 12 (PR #209) landed in #380: a record merge, plus the names that
  called a theme a "look" (§4c).
- Merge 13 (`stale-chat-draft`) landed in #381: a record merge; #332
  reconciled it file by file.
- Merge 14 (`old-clone-main`) landed in #382: a record merge; A1 and A1b
  superseded it.
- Merge 11 (`codex-subprocess-lifecycle`) is on branch
  `merge/process-supervisor`: a record merge, and the real supervisor its
  tag only pretended to be (§4d). With it, every retired tag and PR #209
  is in `main`'s history.

**Checked 2026-12-15 for the rest:** for each file a tag changed, whether
`main` ever held that exact content (`git log --find-object`).
- s3b Foundry: 12 of 29
- estate: 2 of 5
- the old-clone chain: 2 of 46
- guided workflow: 37 of 73
- Lucide M2: 0 of 52
- providers carousel: 3 of 85
- Codex lifecycle: 0 of 17
- PR #209: 0 of 59

Each still gets a file-by-file review, since `main` may hold an evolved
version.

## 1. Context

Fourteen `retired/*` tags hold work that never reached `main`. Twelve exist
only on this disk. Nothing was ported after R300 except what C2a and C2b
rebuilt from `providers-carousel`. Measured 2026-12-14 against
`origin/main` `883015c5` with `git merge-tree` (no branch touched): every tag
conflicts.

Every closed, unmerged PR was checked the same day (`git cherry` against
`main`, and the merged PRs that name it):
- **On `main`, every commit identical:** #20–#27.
- **Carried by a later PR:** #16 (#18), #92 (#93), #178 (#180), #222
  (#277), #308 (#319), #315 and #316 (#317); #143's fix is on `main` another
  way (`desktop-spike` builds X11 on Linux only).
- **Not on `main`:** the fourteen tags, and **PR #209** (theme vocabulary,
  N1, the C1 carousel): 6 of its 8 commits are in no merged PR and not in
  `providers-carousel`. It is merge 12.

## 2. Goal and non-goals

**Goal:** every tag's work is on `main`, each through its own PR, merged once
the local `cargo green` and all three hosted lanes pass.

**Non-goals:**
- resurrecting a doc `main` deleted under one truth (2026-10-12);
- resurrecting a crate `main` replaced (`crates/ai-core` → `dpl-ai-core`);
- merging what an operator ruling rejected (`crates/seat` is written against
  Shippin: external-reach row 2). Its logic is carried; the crate is not.

## 3. Ground truth: the merge units

The tags overlap, so 16 tags are 13 merges; PR #209 is the twelfth.

| # | Unit (tags) | Holds | Conflicts with `main` |
|---|---|---|---|
| 1 | `rail-at-size` | the first A/B experiment (rail at a small window); pilot honours a project's artifact root | 1: `.eguipilotai.toml` |
| 2 | `coach-teacher-dev-t0` | runtime-event vocabulary on the seam ledger | 1: `docs/research/coach/README.md` |
| 3 | `authoring-c-editor` (contains `authoring-b-gallery`) | the four-bucket gallery, comp filmstrip, overlay editor | 2: `workbench/src/author.rs`, `docs/STATE.md` |
| 4 | `stash-crate-consolidation-review` | a saved stash on four `feat/codex-host-wiring` commits: the host drives the seam, say when a provider becomes talkable, the live-UI witness. **All already on `main` via #213** (found 2026-12-15). | 3, all history: A1 moved the crate, one truth deleted the docs |
| 5 | `coach-seam-s3b-foundry` | Foundry v0, the staged pack builder, the first clickable demo. **Already on `main` via #321** (found 2026-12-15), as `dpl-coach-pack::foundry`. | 4: coach `Cargo.toml`, `lib.rs`, architecture, its plan |
| 6 | `estate-fjall-moka` | per-project persistence (Fjall) and cache (Moka). **Already on `main`** (found 2026-12-15): it landed in July and has grown since. | 4: `Cargo.toml`, `Cargo.lock`, `estate/src/lib.rs`, its design doc |
| 7 | `old-clone-uncommitted` (contains `wip-c1-paused-final`, `wip-c1-paused`) | the old clone's uncommitted files; C0 close-out; paused C1. **Accounted for** (2026-12-15): no code; two quotes and C4a owed. | 9, all docs `main` deleted or rewrote |
| 8 | `guided-workflow-snapshot` | GF0, GF1a, GF1b (R300: "Fold it all in"). **Folded in** (2026-12-15); delivery bot and two unwired drafts not taken, by ruling. | 18 |
| 9 | `lucide-m2-migration` | generated ColdLight slots; the drift ratchet; Lucide icons. **Ported** (2026-12-15). | 31 |
| 10 | `providers-carousel` | Codex modes and `model/list`; MCP connectors; brainstorm waves per seat; the cowork plan | 56 |
| 11 | `codex-subprocess-lifecycle` | a process supervisor its own commit calls a placebo that fails the gate (parked by the operator 2026-10-10) | 4 |
| 12 | PR #209 (`refs/pull/209/head`) | theme vocabulary, N1 `FramePatch`, the C1 providers carousel. **Recorded** (2026-12-15; §4c). | 39 |
| 13 | `stale-chat-draft` (`2a7d0a5c`, 2026-11-22) | the stale checkout's chat draft, preserved before reconciliation. **Accounted for:** #332 reconciled it file by file (`main-reconciliation.md`, "Draft disposition"); recorded by merge 13. | 33 files |
| 14 | `old-clone-main` (`cf21602f`, 2026-12-01) | the old clone's first `.ai/` attempt (`.claude` and `.cursor` moved under `.ai`, an ops ledger committed). **Superseded** by A1 and A1b (#367); recorded by merge 14. One line it added to `CLAUDE.md` holds the operator's words; its card is owed. | 35 files |

## 4. How each merge is done

1. `cargo xtask baseline start`, then branch `merge/<unit>` from `main`.
2. `git merge retired/<tag>`, so the tag's own commits are in the branch.
3. Resolve every conflict by one rule, recorded in the PR body as a table:
   - **The tag's work wins** unless `main` already carries it (then `main`'s
     copy stays, and the PR names where).
   - **A doc `main` deleted** (`docs/STATE.md`, `docs/ops/*`, old plans)
     stays deleted. An operator quote found in it that `requirements.md`
     lacks goes to the operator as a requirement card, never written from
     chat.
   - **A moved path** (A1 moved `crates/chat/{providers,accounts,profiles,…}`
     under `crates/ai/*`) takes the tag's change at the new path.
   - **No shims, aliases or `#[allow]`**; structure law and ceilings hold.
4. Unit tests for every behaviour the tag adds; a real-exe drill or shot for
   every UI piece, at real window sizes.
5. `cargo green` passes here → push → PR → all three hosted lanes pass →
   `gh pr merge <n> --merge --delete-branch`. **A real merge commit, not a
   squash** (operator, 2026-12-14, for these twelve PRs only; every other PR
   keeps R304's squash): afterwards
   `git merge-base --is-ancestor retired/<tag> main` proves the tag landed.
   The PR body names the tag's SHA.
6. Read `main`'s run. A red lane is the next work.

Unit 11 cannot go green as written; it lands as a real supervisor (F5,
R276), so it is last and gets its own plan section when reached.

### 4b. Merge 10 in four parts (checked 2026-12-15)

`retired/providers-carousel` is 22 commits, and 82 of its 85 files differ
from `main`. Some pieces are already on `main`:
- the providers rail, chips and carousel (C2a);
- the composer's actions and modes (C2b, `crates/chat/core/src/composer.rs`);
- the server-request handling;
- the A1 boundary, instead of the tag's `crates/ai-core` and its K1-K3
  refactor.

`crates/seat` is rejected (external-reach row 2; written against Shippin).

Four pieces never reached `main`. Each is ported as its own PR, citing the
tag's commits; the tag's history is recorded last, so git's proof is honest:
- **10a, Codex models and modes** (`78a67a7c`, `4fbbdc99`, `e48ce8e5`, about
  650 lines):
  - `model/list` is claimed and read into each model's capabilities;
  - the composer's modes ride the send as `Prompt` fields, and only the
    fields the model advertises go on the wire.

  On `main`, modes stop at the composer and `Prompt` carries only text.
- **10b, MCP connectors** (`735a9fc4`, about 1,270 lines): each server's
  status, its startup state and reason, and OAuth completion, mapped both
  ways and shown in chat.
- **10c, Brainstorm: every AI proposes, and the board knows whose idea it
  was.**

  Ported from `1831ea90`, `37ad9611`, `30f5924c`, `c0e9e8a0` and `93339167`
  on `retired/providers-carousel`, onto `main`'s board (`dpl-workflows`) and
  host. R23 (other AIs offer counterpoints) and R300.

  **Not taken:**
  - `crates/seat` (external-reach row 2) and its `Basis` billing axis;
  - the schema file's reformat;
  - three tag tests that assert a constant, a literal or a `Vec`. Tests that
    drive the host replace them.

  **Steps:**
  1. **The board names its proposer** (`crates/workflows`).
     - `BrainstormItem` and `BrainstormOp::AddItem` gain
       `proposer: Option<String>`: an AI's provider id, or `imagine`.
     - `apply` refuses a proposer on an operator item, and `EditItem` clears
       it with the origin.
     - `schemas/brainstorm.v1.schema.json` gains the optional property, in
       the same commit (the workflow doctrine's v1 amendment rule).
     - The tag's four attribution tests come along, re-expressed, plus a
       schema-pin case.
  2. **One idea parser** (`crates/ai/imagine`).
     - `ideas_from_lines` (140-character cap; drops lead-ins ending `:`) and
       `suggest_prompt` are shared by the API path and the line path.
     - The tag's five parser tests come along.
  3. **Waves per AI** (`crates/app/src/chat/brainstorm.rs`; the board's host
     code moves here from `chat.rs`, with no re-export).
     - One wave per proposer, each refused by name while it thinks, and one
       undo step per wave.
     - Each AI with a live runtime gets its own board session. Its reply is
       buffered and lands on `TurnFinished`.
     - A 120 s deadline cancels the turn.
     - A late or repeated reply lands nothing (`93339167`).
     - Fixes the tag lacked:
       - dispatch after the empty-seed guard;
       - board sessions forgotten when a runtime stops;
       - a stopped AI's wave ends at once, not at the deadline (`main`'s
       board has no close path: it stays open for the chat session);
       - each board turn is in the AI-call ledger;
       - a permission request on a board turn is declined, and the wave says
         so.
     - "Every AI" means Imagine plus the seam AIs (Codex today). Grok joins
       when it moves to the seam.
  4. **The badge names the proposer** at both board sites in the chat window
     ("Codex", "Imagine"; "AI" for an idea saved before proposers).
     - Proof: `docs/proof/chat-brainstorm-proposer-native.png`, from
       `chat-native-proof --state brainstorm` at the chat window's own size;
       the tool has no size flag.
     - The `chat-brainstorm` scenario stalls in its first wait step here.
       Built from `main` (#377), the board-free `chat-command-strip`
       scenario stalls the same way, so it is known broken #1 and #18, not
       this port.
  5. **The PR maps each tag commit to its path on `main`**, and lists what was
     not taken and why.

- **10d, the record merge:** the tag's history with `main`'s tree (a
  merge that takes no file), and its six plan docs, each checked against
  `main` (no other plan was added on the tag):
  - `chat-as-coworkspace.md`: owed work, folded into the one chat plan as
    passes CS1–CS6, beside C4a (`chat-native-program.md` §4.8.5) rather than
    a seventh chat file. Its 2026-08-03 words are R321's.
  - `coldlight-naming-and-the-pattern-library.md`: §1 withdrew itself; §2's
    owed rows (the slide-library census, the accordion, the selection
    burst, the sporadic hover) are in `.ai/patterns/components.md`.
  - `providers-carousel-and-the-matrix.md`: built as C2a and C2b; its two
    unbuilt effects are the same owed rows.
  - `chat-surface-map.md`: an August inventory, superseded by the chat
    program §3.1, `.ai/patterns/chat.md` and architecture §1.
  - `kernel-boundary.md`: K1–K3 done another way by A1 (#322, #323), ruled
    out in the chat program; K5 is pass C4. K4, an egui-free editing engine,
    has no plan on `main`; whether it is wanted is the operator's call.
  - `crate-consolidation.md`: superseded three days later by
    `crate-consolidation-review.md` (R258, on `main`); its open rows are in
    `.ai/patterns/chat.md`'s exceptions owed.
  - Its quotes that `requirements.md` lacks become requirement cards
    (status).

### 4c Merge 12: PR #209, recorded

PR #209 (8 commits, 61 files) was closed unmerged on 2026-08-03. Checked
against `main` on 2026-12-15:
- **The C1 providers carousel** landed as C2a and C2b, and has grown since
  (`crates/coldlight/src/patterns.rs` holds more than the PR's copy). Two of
  its commits are the same patches as `providers-carousel`'s.
- **N1, `trait` → `FramePatch`,** was withdrawn by its own author
  (`f076557c`, now in `main`'s history by merge 10d). It contradicts
  `design-system.md` §0.6.1, which replaces traits instead of renaming
  them.
- **"Looks → Themes"** contradicts R286, which made "look" the product
  noun. Its two new design docs and the skill edit are not taken.
- **Taken:** the names that called a theme a "look":
  - `DevEditor::look_enter` → `theme_enter` (it reads `styling.theme.enter`);
  - the theme tier's comments and three theme tests in `dpl-doc`;
  - the Themes wall's comment in the Workbench library.

The merge keeps `main`'s tree and records the PR's commits, so
`git merge-base --is-ancestor a7706148 origin/main` proves it.

### 4d Merge 11: a real supervisor for the helper processes

**The tag** (`retired/codex-subprocess-lifecycle`, `d063e874`) parked a
`ProcessManager` that only looked like supervision:
- it spawned each tool bare and killed that copy, leaving the real spawns
  unchanged;
- its lazy start, idle timeout, restart policy and ready check were never
  read;
- it registered a fake `cmd /C exit 0`.

Its plan's intent stands. Every helper is owned, bounded, stopped when its
owner goes, and visible while it runs. No operator quote is in its docs.

**The record merge** keeps `main`'s files: no `process_manager.rs`, no
`.plan/`. External-reach row 22 is updated.

**`dpl-proc` gains the supervisor** (std only; its dependency ceiling stays
empty):
- **`Owned`**, from `dpl_proc::spawn(name, &mut Command)`:
  - applies `quiet`;
  - lends out its pipes;
  - `stop(deadline)` kills the child and reaps it within the deadline;
  - `Drop` does the same, so no owner can leave a helper behind.
- **`run(name, &mut Command, deadline)`** for the one-shots; it kills and
  reaps on timeout. `bounded_output` stays for captured output.
- **`running()`**: a registry of `{name, pid, started}`. An entry leaves when
  its child exits or is dropped. This is the internal build's Processes tab
  seam (IB5, a later pass).
- **Kills the direct child only.** The helpers here (ffmpeg, the Lottie
  renderer, pdftoppm) start no descendants. Tree kill needs a dependency or
  a second `unsafe` exception, so it waits for a helper that needs it.

**Adopted where helpers leak today:**
1. **Video (known broken #19).** Each video ever shown keeps an endless
   ffmpeg alive, because `loop_backdrop` caches its player in egui memory
   and nothing evicts it. Players a frame no longer paints are evicted, and
   the player's ffmpeg is `Owned`. A stalled ffmpeg no longer outlives its
   stop: the reader stops on a stop request, not only between frames.
2. **Lottie:** the player's `Drop` asks the helper to quit, then stops it
   within a deadline, instead of waiting forever.
3. **The one-shots:** `run_ffmpeg`, `finish_recording`, pdftoppm and the
   Lottie export each get a deadline sized to the job.
4. **The coach overlay** child is owned, not dropped.

**Not touched:**
- Provider runtimes, which already own and reap their child; one owner
  each.
- The backend's Postgres, which must outlive windows.
- The self-restart, which is detached by design.

**The spawn audit** counts `dpl_proc::supervised` and
`dpl_proc::bounded_output` as quiet, since both apply `quiet` themselves.
Amended while building: the planned rule that a `.spawn()` outside `dpl-proc`
needs an owner is not added. The audit reads text, and text cannot tell a
process spawn from a thread spawn (the video crate has both). A precise rule
needs a parser, and an imprecise one would teach people to ignore it.

**Proof:**
- **Tests** re-exec a fixture role (as `dpl-proc` already does):
  - a dropped `Owned` leaves no process;
  - a hung one-shot is killed at its deadline;
  - the registry follows spawn and exit;
  - a video player over a fake ffmpeg is gone after eviction, and after a
    stalled pipe;
  - a Lottie helper that ignores `q` is stopped.
- **The real-exe drill:** present a video slide, leave it, and count the
  app's ffmpeg children. **It did not run here** (2026-12-15): scenario runs
  stall on this machine (known broken #1, #18), and the recorder drill
  captures the operator's screen, which needs their consent. The eviction
  and stop paths are proven by tests that run a real child process as a
  fake ffmpeg.
- **The gate:** all three lanes, since platform code is involved.

### 4e Was any code dropped? (checked 2026-12-15)

The operator: "I WANT MY CODE RESTORED … THE FEATURES". **The method:**
- For each retired tag and PR #209, take every Rust item (`fn`, `struct`,
  `enum`, `trait`, `type`, `const`, `static`, `mod`) that the branch added
  in a file it changed, from its fork point off `main` before the merges
  (`2b528264`).
- Check each name against every item defined in today's `crates/`.

**Result:** 125 code items (and 75 tests) are not on `main` by that name.
None is a lost feature:

| Not on `main` by name | Where it is, or why not |
|---|---|
| `McpAuthStatus`, `McpStartupState`, `McpServerStatus`, `modes_from_tools`, `set_mcp_servers`, `set_pending_mcp_auth` | Ported in 10b as `McpAuth`, `McpConnection`, `McpServer`, the composer's tool markers and `set_provider_connectors` |
| `WaveSource`, `dispatch_*_wave`, `land_board_reply`, `Standing` | Ported in 10c (`chat/brainstorm.rs`: `Arrival`, `ask_ai`, `turn_finished`) and 10b (`ModeStanding`) |
| `ComposerAction`, `COMPOSER_ACTIONS`, `offered_for`, `set_composer_capabilities`, `COMPOSER_PLUS_ID` | `main`'s composer census (`dpl_chat_core::composer`, C2b) |
| `provider_carousel_overlay`, `supplement_tile`, `open_provider_catalog`, `open_generation`, `LIFT_SECONDS` | The carousel as C2a/C2b (`SUPPLEMENTS`, `lift_tile`, `LIFT`), and the generation overlay |
| `AI_SUBSYSTEM`, `KERNEL`, `INTERFACE_PREFIXES` | The kernel gate, done another way by A1 (architecture §1) |
| `STYLE_PERSONALITY` | Not ported: no Codex model supports personality (checked live, 10a) |
| `seat` crate (`Basis`, `Occupant`, `seat_*`, `propose_seat`, `proposing_seats`) | Not taken (external-reach row 2); carried as the board's `proposer` (10c) |
| The placebo `ProcessManager` and its statics | Replaced by the real `dpl_proc::supervised` (merge 11) |
| N1: `FramePatch`, `FrameStyle`, `StrokeSpec`, `WidgetState`, `frame_patch*`, `patch_swatch`, `LINEAGES` | Withdrawn by its author (`f076557c`); traits are replaced, not renamed (§0.6.1) |
| `apply_theme_preset`, `theme_preset_tray` | Became the look tray (R286) |
| The gallery: `Bucket`, `Palette`, `palette_*`, `author_card`, `comp_*`, `DraftCard`, `load_drafts` | The four buckets were red-penned (R131); the filmstrip is on `main` (`author.rs`, `filmstrip`) |
| Stale draft: `RoleChoice`, `MachineObservation`, `probe_program`, `observed_route` | Saved bots (BE2), the "on this computer" line, `ai/host` presence, `RouteContextState` |
| Stale draft: `PlatformContext`, `platform_*`, `for_platform`, `create_at`, `open_at`, `storage_guard` | The inferred build/library identity that #332 rejected |
| `read_frames` (stash) | The Codex runtime's reader, rewritten since |
| `checkpoint_artifact`, `human`, `operation` | False alarms of an earlier run of the check; on `main` |

## 5. Order

Smallest first, so work lands at once: 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 →
10 → 12 → 13 → 14 → 11. #209 follows `providers-carousel`, which shares two
of its commits. One PR open at a time.

## 6. Proof

Per unit: the conflict table, `cargo green`, three hosted lanes, the drill.
At the end: for every tag, `git merge-tree` shows its work is on `main` or the
PR that states why a file was not taken.

## 7. Risks

- Old code against a moved `main` (egui 0.36, A1's paths): resolved per file,
  never by taking a side wholesale.
- `estate-fjall-moka` adds dependencies: ceilings amended in the same commit
  as the audit table.
- The tags stay until the last unit lands; deleting them is the operator's
  call.

## 8. Evidence

`git merge-tree --write-tree --name-only origin/main retired/<tag>`, run
2026-12-14 on `883015c5`; conflict counts above.
