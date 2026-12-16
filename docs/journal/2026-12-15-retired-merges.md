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

Steps 1 to 4 are committed on `feat/chat-layout-cs1` (latest `e3801fb7`).
- The rail is live in `crates/chat/window/src/rail.rs` (`ai_rail`,
  `rail_top`, `ai_section`, `chat_row`, `domain_icons`, `domain_overlay`).
- 97 window tests pass and drift is 242.
- A real-window shot (`chat-native-proof --state ai`) shows the rail.

**CS1 step 5: the top bar names the open chat.** `title_and_tabs`
(`crates/chat/window/src/lib.rs`, about 2423) becomes `open_chat_bar`:
- the brand mark, the open chat's title, the AI's accent and name, its
  project (`rail::project_name`), and Ready or Thinking;
- the window controls, as now;
- a rename intent, `RenameChat { provider, session, title }`, which writes
  the session's title (find where the runtime holds titles).

Fold `general_header` (about 4036) and the provider header row (about
3870) into it, so each fact shows once.

**Then step 7, the deletions:**
- `AiTab`, `SelectProviderTab`, `SelectMoreAis`, `connected_tabs`,
  `focused_provider_tab`, `ModeTab`;
- the More AIs page;
- the tab ids;
- the `MoreAis` proof modes in `crates/app/src/chat.rs` and
  `chat_native_proof.rs`.

`SelectDomain(Ai)` carries "General selects its backing": move that to
`SelectClyffy`.

**Then:** step 6 (the narrow rail), step 8 (the tests, the 8 scenarios and
the 3 shots), the gate, the PR, and the operator's review.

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
