# Retired merges (R300), handoff after merge 9

Plan: [`plans/retired-merges.md`](../plans/retired-merges.md). The operator,
2026-12-14 and 2026-12-15: merge every retired branch onto `main`, one PR
each, on green; keep going.

## Done so far

- **Landed, each a real merge commit (`gh pr merge --merge`), so
  `git merge-base --is-ancestor retired/<tag> origin/main` proves it:**
  - #366 rail-at-size;
  - #368 coach-teacher-dev-t0, which also fixed a race in the composer
    intake tests;
  - #369 authoring-b-gallery and authoring-c-editor (no code, by R131);
  - #370 stash-crate-consolidation-review (already on `main` via #213);
  - #371 coach-seam-s3b-foundry (via #321), which also deleted the S3b
    plan;
  - #372 estate-fjall-moka;
  - #373 old-clone-uncommitted and both wip-c1 tags (no code; HTML mock out
    by R271);
  - #374 guided-workflow-snapshot (folded in; delivery bot and two unwired
    drafts not taken).
- **11 of the 14 tags are proven on `main`.**
- **Also landed:** #365 (video handoff, another session's PR) and #367 (A1b:
  hooks run the built program; Codex is the third host).
- **#375 (merge 9, lucide-m2-migration) is open, local gate green.** It is
  real code:
  - ColdLight `surface` and `ink` are generated from `tokens/slots.json`;
  - `cl::TypeRole`, `type_id` and `alpha` are in 23 slide files;
  - Lucide M2 is finished;
  - the drift ratchet is in the gate, baselined at 242;
  - the hub header icon printed as text is fixed.

## Exact next step

1. When #375's three lanes pass: `gh pr merge 375 --merge --delete-branch`,
   then `git switch main` and `git merge --ff-only origin/main`.
2. `cargo xtask baseline start`, then branch `merge/providers-carousel`.
3. Merge 10 is `retired/providers-carousel`: 85 files, 82 differing from
   `main`. Write a sub-plan section first (in `retired-merges.md`) piece by
   piece:
   - Codex modes limited to what the model advertises, `model/list`, server
     requests (onto `crates/ai/providers/codex`, `main`'s 0.163 schema);
   - MCP connectors' sign-in and health per server;
   - brainstorm waves per seat, and whose idea it was, without
     `crates/seat`;
   - docs: `chat-as-coworkspace.md` (the cowork quotes go to R321, the
     plan stays as owed work), `kernel-boundary.md`, `crate-consolidation.md`
     (on `main`), `coldlight-naming-and-the-pattern-library.md`,
     `chat-surface-map.md`, `providers-carousel-and-the-matrix.md`,
     `schemas/brainstorm.v1.schema.json`.

   `crates/ai-core` was superseded by `dpl-ai-core` (A1), and
   `crates/seat` is rejected (external-reach row 2).
4. Then merge 12 (PR #209, `refs/pull/209/head`), then merge 11
   (codex-subprocess-lifecycle: its own commit calls it a placebo; rebuild it
   as a real supervisor).

## Landmines

- **One PR open at a time;** a recovery PR merges with `--merge`, every
  other PR with `--squash`.
- **The requirements guard blocks a shell command that names the requirements
  file** unless it only reads, and it splits on `|` even inside regex quotes.
  Put such checks in a script file
  (`scratchpad/quotecheck.py` was the pattern).
- **Git Bash rewrites `ref:path` arguments into Windows paths.** Use
  `MSYS_NO_PATHCONV=1` for `git show <ref>:<path>` loops.
- **Python's `bash` on Windows is WSL's.** Use Git Bash's path for hook
  tests.
- **A regex with nested quantifiers hung on multi-line calls.** Use a scanner
  (`scratchpad/alphas.py`).
- **Requirement cards owed** (status lists them): R321 cowork (approved);
  the 2026-08-14 Teacher-dev words; the 2026-07-21 and 2026-10-18 chat words
  (merge 7); the 2026-12-15 Coach words (merge 8); the 2026-08-04 font words
  (merge 9). The approval card server (`plugin:devpulse:fold`) timed out at
  this session's start; it is built now, and `/mcp` reconnects it.
- **Open question for the AI-drives-the-app plan:** the 2026-12-15 Coach
  words versus the 2026-12-01 "internal build only" answer (memory note).
- **The operator closes the release exe before a gate;** ask before closing
  their windows.

## Verify commands

```sh
git fetch -q origin && git status --short --branch
gh pr list --state open
for t in $(git tag -l 'retired/*'); do git merge-base --is-ancestor $t origin/main && echo "on main: $t"; done
cargo xtask baseline check
cargo xtask drift
```
