# Journal — open without asking, browse like any app (2026-12-16)

## Done so far

- **The pass `open-and-browse` lands as #386** on the local gate (R304).
  Its plan is deleted on landing; the evidence is in the PR and
  `docs/status.md`.
- **First start:** `storage_startup::ready()` makes "My library" in the
  program's `library\` when nothing is registered and no old folders sit
  beside the program. With old folders, `Startup::new` starts
  `bring_in(program, source, ctx)` at once and shows the copy.
- **The folder browser:** `crates/app/src/folder_pick.rs` (`FolderPick`,
  `Picked`, `folder_name`), `rfd` 0.18 with `xdg-portal`, app only
  (inventory row 73). Devtools: `DPL_PICK_FOLDER`. Under `cfg(test)` the
  browser closes unanswered; tests use `FolderPick::answered`.
- **The Library card:** `dpl_shell::LibraryRequest` is `PlanHome`,
  `ChooseMove`, `Move`, `OpenLibrary`, `AddFolder`;
  `Shell::set_library_said`. The app runs the browser and the work
  (`library_work`, `LibraryDone`, `point_at_library`).
- **Proof:** the release exe from `target/ob-proof/legacy` (old folders)
  and `target/ob-proof/fresh`, with a relative `LOCALAPPDATA`: both opened
  with no question; every old file arrived under `library\accounts\me\`;
  the originals were untouched.

## Exact next step

The companion window and its measurement (status "Next" 0): run
`cargo xtask baseline start`, then write its pass plan.

## Landmines

- **The operator's own first start copies their old folders** (374 files,
  0.1 GB) into `D:\projects\devpulselabs\library`. That is the intended
  move (M8). Never run the checkout's own exe in a drill without a seam:
  use a scratch program folder or `--content-root`.
- **The folder browser was never seen on screen in a proof:** it is the
  system's own window. Only the operator's first use shows it.
- **Proof shots leave a scratch Postgres running** when a backend is set up;
  redirect output to files (never a pipe) and stop it with `pg_ctl`.
- **EguiPilotAI scenarios still stall on this machine** (known broken #18):
  `st2-disconnected` and `st3-ask` were rewritten and parsed, not run.

## Verify commands

- `git log --oneline origin/main -3` shows #386.
- `gh run list --branch main --limit 1`: the three lanes.
- `cargo test -p devpulselabs --bin devpulselabs -- storage_startup` with a
  scratch `CONTENT_ROOT`: 8 pass.
- `target\release\devpulselabs.exe` mtime is after the merge.
