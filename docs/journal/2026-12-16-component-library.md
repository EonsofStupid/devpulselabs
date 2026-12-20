# Journal — next: the component library (2026-12-16)

## Done so far

- On `main` (once #389 merges): #386 (open without asking; the folder
  browser), #387 (its test race), #388 (the docs conform to the code), #389
  (files once: `dpl-files`).
- **#389, files once:** `crates/files` (`dpl-files`, SUPPORT layer):
  `FilePick::{folder, open_file, open_files, save_as, answered}`,
  `Picked`, `Kind`, `reveal`, `folder_name`, `media_kind`, `unclaimed`,
  and `browse` (the Browse panel, with `BrowseExtras` and `Plain`). Used by
  the app, the editor (Browse, intake Open…), Workbench (Bring in
  pictures…), WiredFRONT's gallery (Save a copy…) and chat (Attach).
  Features: `pilot-answers` (devtools: `DPL_PICK_FOLDER`, `DPL_PICK_FILE`),
  `no-dialogs` (every dependent's tests).
- The operator's rulings (2026-12-16): files, then the component library,
  then the factory ("Not yet" until then); devforge skipped for now;
  records in Postgres with a portable copy; site output as pictures and
  video; HTML mocks kept as references; a save stays in the library with
  Save a copy… beside it.

## Exact next step

Status "Next" 1, the component library: `cargo xtask baseline start`, then
its pass plan. The audit's facts (2026-12-16):
- slides: 28 components compiled in (`crates/slides/src/registry.rs`
  `demos()`), 9 on `Card::of` (title, media, quote, section, agenda, stat,
  callout, features, timeline), 19 hand-painted; blocks 0
  (`crates/slides/src/blocks/census.rs`); elements 6; seeds 4 (static only);
  no "use this" in the Library; `recipe` unused;
- ColdLight: `crates/coldlight/src/lib.rs` (3,482 lines, no control kit),
  `patterns.rs`; the chat window's private helpers (`quiet_icon_button`,
  `quiet_button`, `sidebar_row`, `icon_word_button`, `icon_button`,
  `chat_chip`, `stable_interaction_button`); drift 240;
- `design-system.md` step 3′ (kill traits/`compose`, split `lib.rs`)
  contradicts `drift.rs` ("compose() it"): settle it in the plan;
- the design-system merges (`coldlight-matrix`, `doctrine`,
  `visual-language`, `adr-016`) fold in with this pass;
- output to pictures and video (ruled): nothing renders components to
  files today (`--screenshot` only).
Ask the operator, as multiple choice, the open assumptions before code.

## Landmines

- **Never pipe a proof or drill's output** (a scratch Postgres inherits
  the pipe); redirect to files; stop it with `pg_ctl stop -D <data> -m
  fast`.
- **`docs/requirements.md` is guarded:** Read or Grep only.
- **Scenarios stall on this machine** (known broken #2).
- **Direct `cargo test` env:** unset `ASSETS_ROOT` and `USERDATA_ROOT`
  (`env -u`), don't set them empty; set `CONTENT_ROOT` to a scratch folder.
- **The drift ratchet counts per crate:** moving code between crates reads
  as a raise; bless with `--allow-raise` and say why.

## Verify commands

- `git log --oneline origin/main -5` shows #386–#389.
- `gh run list --branch main --limit 1`: three lanes.
- `cargo test -p dpl-files`: 9 tests.
