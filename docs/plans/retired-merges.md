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
- Merge 10b (MCP connectors) is on branch `merge/mcp-connectors`.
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

The tags overlap, so 14 tags are 11 merges; PR #209 is the twelfth.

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
| 12 | PR #209 (`refs/pull/209/head`) | theme vocabulary, N1 `FramePatch`, the C1 providers carousel | 39 |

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
- **10c, Brainstorm** (`1831ea90`, `37ad9611`, `30f5924c`, `c0e9e8a`,
  `9333916`, about 1,200 lines):
  - waves per seat, every seat asked, and a seat that goes quiet let go;
  - one line parser for every seat, a board session of its own, and whose
    idea it was;
  - `schemas/brainstorm.v1.schema.json`.

  It is built on `main`'s rooms and participants (`crates/chat/core/src/
  rooms.rs`), not the rejected `seat` crate.
- **10d, the record merge:** the tag's history with `main`'s tree, and its
  docs:
  - `chat-as-coworkspace.md` stays as owed work; its quotes go to R321;
  - `chat-surface-map.md`, `coldlight-naming-and-the-pattern-library.md`,
    `providers-carousel-and-the-matrix.md`, `kernel-boundary.md` and
    `crate-consolidation.md` are each checked against `main`.

## 5. Order

Smallest first, so work lands at once: 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 →
10 → 12 → 11. #209 follows `providers-carousel`, which shares two of its
commits. One PR open at a time.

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
