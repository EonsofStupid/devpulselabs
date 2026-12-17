# Journal — files once (2026-12-16)

## Done so far

- On `main`: #386 (open without asking; the folder browser), #387 (its test
  race), #388 (the docs conform to the code). `main` green at #387; #388's
  run was in progress at handoff (check it first).
- The operator's library is at `D:\projects\devpulselabs\library`
  (brought in by the dev run's first start, 374 files, originals
  untouched). The backend runs on an OS-named port (31279) because ports
  56905–61000 refuse to bind here.
- **This pass, files once:** the plan is `docs/plans/files-once.md`, on
  branch `feat/files-once`, pushed with the plan only. Rulings on the card
  (2026-12-16): files first, then the component library; the factory after
  both; devforge skipped for now; the shared service is a new crate
  `dpl-files`; a save stays in the library and every place adds Save as….

## Exact next step

Plan step 1: create `crates/files` (`dpl-files`, a SUPPORT crate).
1. `cargo xtask baseline check` (continuing this milestone, not starting).
2. Read `docs/design/architecture.md` §5 (the new-crate checklist) and the
   audit table in `crates/xtask/src/main.rs` (`structure_audit`); add
   `dpl-files` to the SUPPORT row and its ceiling (`dpl-coldlight`,
   `dpl-proc`, `egui`, `egui_pilot_ai`, `rfd`) in the same commit.
3. Move `crates/app/src/folder_pick.rs` into it, generalized:
   `FilePick::{open_file, open_files, save_as, folder}` with kind filters,
   `Picked`, `reveal(path)` through `dpl-proc` (check the spawn audit's
   allowed list first), `folder_name`; devtools answers
   `DPL_PICK_FOLDER` / `DPL_PICK_FILE` behind a crate feature the app's
   `eguipilotai-devtools` turns on; `cfg(test)` closes unanswered.
4. Amend inventory row 73: `rfd` lives in `dpl-files`.
Then steps 2–5 of the plan.

## Landmines

- **Never pipe a proof or drill's output:** a scratch Postgres inherits the
  pipe. Redirect to files; stop it with `pg_ctl stop -D <data> -m fast`.
- **`docs/requirements.md` is guarded:** read it with Read or Grep only.
- **Scenarios stall on this machine** (known broken #2); `st3-ask` uses
  `DPL_PICK_FOLDER` from the `st3-portable` profile.
- **Talk before creating:** `dpl-files` and its folder `crates/files` are
  ruled; any other new name or folder needs the operator's word.
- **Browse extraction (step 3):** `crates/composer/src/browse.rs` uses
  `import::media_kind`, `packs::pack_size`, `mogrt::read`, `SURFACE`: those
  come in through a small trait the editor implements.

## Verify commands

- `git log --oneline origin/main -4` shows #386–#388.
- `gh run list --branch main --limit 1`: three lanes.
- `git log --oneline origin/feat/files-once -1` is the plan commit.
