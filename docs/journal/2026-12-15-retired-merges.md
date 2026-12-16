# CS1 in progress; the retired merges and the card landed

Plans: [`plans/cs1-chat-layout.md`](../plans/cs1-chat-layout.md) (the pass),
[chat program](../plans/chat-native-program.md) §4.8.5 (the ruled design).
The operator, 2026-12-15: "I WANT MY CODE RESTORED … THE FEATURES"; quotes
and requirement cards are not wanted. Merge on the local gate (R304) and
then read `main`'s run.

## Done so far

- **Retired merges done** (#366–#383): all 16 tags and PR #209 are in
  `main`'s history.
- **No code was dropped.** Retired-merges §4e: each of the 125 Rust items
  the branches added and `main` lacks by name is either renamed, replaced
  by a working version, or left out by a named ruling.
- **The approval card shows multiple choice** (#384), proven live.
- **`main`'s runs are green** through #384.
- **CS1, branch `feat/chat-layout-cs1`:**
  - commit `183cd981`: the audit table and status;
  - commit `23d112fd`: the pass plan;
  - step 1, the accordion lifted into `cl::patterns` (`unfold`,
    `accordion_body`): the shell uses it, its 37 tests pass, drift is 242.

## Exact next step

CS1 step 2 (plan §4): `crates/chat/window/src/rail.rs`, the rail's model
with no painting.

- **The activated AIs**, replacing `connected_tabs`
  (`crates/chat/window/src/lib.rs:3090`).
- **Each AI's chats:** live sessions from `runtime.provider_views()` plus
  history rows (`history_rows`, about :3341). General first, then by
  workspace string, newest first; the latest five until "Show all".
- **The open set** (`BTreeSet<ProviderId>`): the open chat's AI is forced
  open.
- **A find filter** by title.
- **Unit tests.**

Then steps 3 to 8: paint the rail, the People and Content overlays, the top
bar (rename intent), the narrow rail, the deletions, then the tests,
scenarios and shots.

The grounding map, with line numbers for the strip (`title_and_tabs`
2423), the rail (`ai_sidebar` 2628, `provider_roster` 3148, `session_groups`
3365, `presence_rail` 2986), the tests and the 8 scenarios to change, is
summarised in the plan's §3.

## Landmines

- **`SelectDomain(Ai)` carries "General selects its backing".** It moves to
  `SelectClyffy` when the tabs go.
- **Pilot ids to keep:** `PROVIDERS_ID`, `SESSIONS_ID`,
  `HISTORY_SECTION_ID`, `CLYFFY_ROW_ID`, `NEW_CHAT_ID`,
  `PROVIDER_CATALOG_ID`.
- **The drift ratchet** is 242. New rail code uses ColdLight patterns and
  tokens only.
- **`feat/egui-038`** is another session's work in
  `D:\projects\devpulselabs-egui`; leave it alone.
- **EguiPilotAI scenarios stall on this machine** (known broken #1 and #18).
  Window tests (kittest) and `chat-native-proof` shots are the proof.
- **A proof run with `DPL_BACKEND_HOME` on an empty folder leaves a
  scratch Postgres running;** stop it with `pg_ctl stop`.

## Verify commands

```sh
git fetch -q origin && git status --short --branch
gh pr list --state open
cargo xtask baseline check
gh run list --branch main --limit 2
```
