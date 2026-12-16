# Journal — CS1, the chat window's layout (2026-12-15)

## Done so far

- **CS1 is complete on `feat/chat-layout-cs1`** and lands as #385 on the
  local gate (R304). The pass plan is deleted on landing; its evidence is
  in the PR and `docs/status.md`.
  - Step 1: `cl::patterns::unfold` and `accordion_body`; the shell rail
    uses them.
  - Step 2: the rail's model, `crates/chat/window/src/rail.rs`.
  - Steps 3–4: the rail (each activated AI unfolding its chats, Add an AI,
    People and Content icons) and the People/Content overlays, now with a
    header and a tracked Close.
  - Step 5: `crates/chat/window/src/open_chat.rs`, the bar naming the open
    chat; `ChatRuntime::rename_session` (trimmed, 1–200 characters) behind
    `ChatWindowIntent::RenameChat`. The host's autosave keeps the archive.
  - Step 6: the narrow rail (`narrow_rail`, `narrow_ai` with a flyout);
    the wide rail and the flyout paint one `ai_chats` list, a pilot list
    `chat.rail.ai/<ai>/chats` that exists only when there are chats.
  - Step 7: deleted the tabs, `ModeTab`, the More AIs page, `ChatDomain`,
    `SelectDomain` and the full-page Content/Social views. Their facts
    moved: `SetupStep`/`setup_row`/`catalog_order` on the catalog tiles;
    the disabled Send and transport reason in the People overlay.
  - Step 8: the eight tab scenarios rewritten; two proof states
    (`two-ais`, `two-ais-large`); shots in `docs/proof/cs1-*.png`.
- **Tests:** window 96, core 29, ColdLight 73, runtime 17, all passing.

## Exact next step

The companion window and its measurement (status "Next" 0). Start with
`cargo xtask baseline start`, then its pass plan in `docs/plans/`. The
operator's answers are in status "Next" 0; ask any open assumption as
multiple choice through the card.

## Landmines

- **Proof shots leave a scratch Postgres running.** `chat-native-proof`
  starts the app, which starts a carried Postgres under the scratch
  `DPL_BACKEND_HOME`. Never pipe the proof tool's output (`| tail`): the
  Postgres inherits the pipe and the shell waits forever. Redirect to a
  file and stop it after each shot:
  `target/debug/dptools-deps/backend/postgres/19.0/bin/pg_ctl.exe stop -D
  target/cs1-proof/backend/data/pg19-windows-x86_64 -m fast -w -t 60`.
  The scratchpad script `cs1_shot.sh` did exactly this.
- **Kittest reads egui's roles, not the pilot's.** A catalog tile tracked
  as `Role::Tab` is a `Button` to kittest. Off-screen tiles: call
  `scroll_to_me()` before `click()`.
- **EguiPilotAI scenarios still stall on this machine** (known broken #18);
  the rewritten scenarios were checked by parsing and against the code's
  ids, not run.
- **`feat/egui-038`** is another session's branch in
  `D:\projects\devpulselabs-egui`; leave it alone.

## Verify commands

- `git log --oneline origin/main -3` shows the CS1 squash.
- `gh run list --branch main --limit 1`: the three lanes on `main`.
- `cargo test -p dpl-chat-window` with `CONTENT_ROOT` set to a scratch
  folder: 96 pass.
- `target\release\devpulselabs.exe` mtime is after the merge.
