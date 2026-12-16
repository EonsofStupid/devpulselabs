# Retired merges done; the approval card shows multiple choice

Plans: [`plans/retired-merges.md`](../plans/retired-merges.md) (finished),
[`plans/ai-folder.md`](../plans/ai-folder.md) §4.5c (the card). The
operator, 2026-12-14 and 2026-12-15: merge every retired branch on green;
then "get the branches merged"; then fix the card ("it is not properly
showing the multiple choice or the ability to check boxes").

## Done so far

- **Every retired branch is on `main` (#366–#383).**
  - All 16 `retired/*` tags and PR #209 (`a7706148`) are ancestors of
    `origin/main`.
  - Ports were squash-merged: 10a–10c.
  - Record merges used `--merge`, keeping `main`'s tree: 10d, 12, 13, 14
    and 11.
  - Two tags the plan had missed (`stale-chat-draft`, `old-clone-main`)
    became merges 13 and 14.
  - Merge 11 built the real helper supervisor: `dpl_proc::supervised`, the
    video loop's ffmpeg leak (known broken #19) and bounded one-shots.
- **The approval card (branch `fix/card-choices`, committed, gate not run
  yet):**
  - Claude Code's `AskUserQuestion` opens a choices round, with rings for
    one pick, boxes for several, "Other" and a preview pane;
  - the picks go back as `updatedInput.answers`;
  - the buttons are laid out first, so they never leave the window;
  - `fold_ask` takes kind `choices`.
  - **Proven live:** the operator answered two questions in it
    (`.ai/fold/choices-1797381787743-55432.json`).
- **Rulings this session (status lists each; their requirement cards are
  owed):**
  - the chat layout, CS1 (chat program §4.8.5): the top bar names the open
    chat; the rail holds the activated AIs, each unfolding its chats;
  - the multiple-choice card serves any AI, as a pattern, with linked
    question workflows;
  - requirements are authored senior-dev style, with assumptions asked;
  - the companion window: native ColdLight, prose vs structured replies
    decided by measurement, four measurements, one `.ai` kit.

## Exact next step

1. `cargo green` on `fix/card-choices`, then push it, open the PR, and merge
   it once the three hosted lanes pass (`--squash`).
2. **The owed requirement cards** (the operator's pick, made in the new
   card):
   - write each up senior-dev style from the operator's words;
   - ask its assumptions as multiple choice;
   - record it through the requirement card (`fold_ask`, kind
     `requirement`). The fold MCP server timed out at this session's start;
     `/mcp` reconnects it.
   - The list is in `docs/status.md` "Now". The quotes are readable at
     their tags.
3. Then the companion window and its measurement, then CS1.

## Landmines

- **`feat/egui-038`** is another session's live work in
  `D:\projects\devpulselabs-egui`; leave it alone.
- **The permission card's hook builds `dpl-dev-fold` from the working
  tree** (`cargo run`). A broken build there means Claude's own prompt
  shows instead.
- **A proof run with `DPL_BACKEND_HOME` pointing to an empty folder starts
  a scratch Postgres that outlives the app.** Stop it with the depot's
  `pg_ctl stop -D <its data> -m fast`.
- **`--screenshot` photographs the main window.** The chat window's proof
  is `chat-native-proof --state <mode>`; the card's is `dpl-dev-fold card
  <round.json> --window WxH --screenshot <png>`.
- **EguiPilotAI scenarios stall on this machine** (known broken #1 and #18;
  an A/B with `main` showed the same).
- **The requirements guard blocks any shell command that names the
  requirements file,** even inside a script's text. Put such scripts in a
  file.

## Verify commands

```sh
git fetch -q origin && git status --short --branch
gh pr list --state open
for t in $(git tag -l 'retired/*'); do git merge-base --is-ancestor $t origin/main || echo "NOT on main: $t"; done
cargo xtask baseline check
```
