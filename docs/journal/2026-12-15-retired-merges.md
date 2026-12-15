# Retired merges (R300), handoff during merge 10b

Plan: [`plans/retired-merges.md`](../plans/retired-merges.md) (§1 progress,
§4b merge 10 in four parts). The operator, 2026-12-14 and 2026-12-15: merge
every retired branch onto `main`, one PR each, on green; "Port everything
first".

## Done so far

- **Landed:**
  - recovery merges, each a real merge commit, so `git merge-base
    --is-ancestor retired/<tag> origin/main` proves them: #366, #368–#375;
  - #376, merge 10a (squash): Codex reads `model/list`; Thinking rides
    `turn/start` as `effort: "high"`.
- **12 of the 14 tags are proven on `main`.** Left: providers-carousel
  (10b–10d), codex-subprocess-lifecycle (11), and PR #209 (12).
- **Merge 10b, MCP connectors, is on branch `merge/mcp-connectors`,
  uncommitted until the gate passes.** Every touched suite passes; the
  plan's §1 lists what it does. In short:
  - `dpl-ai-core`: `connector.rs` (`McpServer`, `McpDirectory`),
    `Capability::Connectors`, the three connector commands, and events
    including `McpListFailed` and `ModelsRefused` (a refusal is never a
    provider `Failure`);
  - Codex: list pages, sign-in, re-read settings; two vendored 0.163
    response schemas;
  - chat-core: `Availability::ThroughConnector`, `ModeStanding` (carried,
    available, refused) and its status sentence, which replaced `split`;
  - the window: `connectors.rs` panel, `DomainOverlay::Connectors`, four
    intents, and mode chips that a usable connector can offer;
  - the app: `chat/connectors.rs` (list on connect, follow pages, re-list
    after a sign-in, open only the page Codex handed over); Codex earns
    `Modes` after `model/list`; `--chat-proof connectors`;
  - Codex's catalog entry declares `connectors`; the `connectors` icon is
    counted in ColdLight's registry test;
  - proof: `docs/proof/chat-connectors-native.png`, taken with
    `chat-native-proof --state connectors`.
- **The operator's new direction (2026-12-15), queued after the ports:** the
  multiple-choice card available to any AI (the coding AIs and DevPULSE's
  own), captured as a pattern, with question workflows linked A to Z that
  always end in a developer plan with milestones and sprints. Recording it
  is approved; it waits for the approval card (status, owed cards).

## Exact next step

1. Run `cargo green` on `merge/mcp-connectors` (log to the scratchpad).
2. Commit in two parts (the code, then plan, status and proof), push, open
   the PR (squash), merge on the local gate, and read `main`'s three lanes.
3. 10c, brainstorm: port the tag's commits `1831ea90`, `37ad9611`,
   `30f5924c`, `c0e9e8a` and `9333916` onto `main`'s rooms
   (`crates/chat/core/src/rooms.rs`) with `schemas/brainstorm.v1.schema.json`;
   never `crates/seat`.
4. 10d, the record merge of `retired/providers-carousel` (`--merge`) with
   its docs (plan §4b). Then merge 12 (#209), then 11.

## Landmines

- **A proof run with `DPL_BACKEND_HOME` pointing to an empty folder starts
  a scratch Postgres that outlives the app** and holds the shell's output
  open. Stop it with the depot's `pg_ctl stop -D <its data folder> -m fast`.
- **`--screenshot` photographs the main window.** The chat window's proof is
  `target/debug/chat-native-proof.exe --out <png> --state <mode>`
  (devtools build, `--bins`).
- **The runtime refuses a capability the AI's catalog entry does not
  declare** (`CapabilityNotDeclared`), and it stops at the first one.
  Declare it in `crates/ai/core/catalog/devpulse.json` first.
- **The approval card server (`plugin:devpulse:fold`) timed out again** at
  this session's start; the owed cards (status) wait for it.
- **One PR open at a time;** recovery merges `--merge`, ports `--squash`.
- **The requirements guard blocks a shell command naming the requirements
  file;** read it with the Read or Grep tools.
- **Git Bash rewrites `ref:path` arguments;** use `MSYS_NO_PATHCONV=1`.

## Verify commands

```sh
git fetch -q origin && git status --short --branch
gh pr list --state open
for t in $(git tag -l 'retired/*'); do git merge-base --is-ancestor $t origin/main && echo "on main: $t"; done
cargo xtask baseline check
```
