# Journal — the docs conform to the code (2026-12-16)

## Done so far

- **#386** (open without asking; the folder browser) and **#387** (its
  Linux test race) are on `main`; all three lanes green at #387.
- **The full proof on the operator's setup:** the dev run's first start
  copied all 374 old files into `D:\projects\devpulselabs\library` (none of
  the originals changed); the backend answers (Postgres 19.0, schema 3, on
  31279 because 56905–61000 refuse to bind here).
- **`docs-conform` lands as #388:** 27 journals, 11 finished plans and an
  old proof folder deleted; library and chat passages, "superseded"
  banners, the map, AGENTS.md and the skills conformed; three code messages
  fixed. Three read-only audits (docs; Postgres and measurements; the
  component library) and a fourth (files and the runtime engine) are
  summarized in `docs/status.md` "Now".
- **The operator's rulings, 2026-12-16:** files once, then the component
  library; the factory after both ("Not yet" stands until then); devforge
  skipped for now; records in Postgres with a portable copy; site output as
  pictures and video; HTML mocks kept as references.

## Exact next step

Status "Next" 1, **files once**: `cargo xtask baseline start`, then the
pass plan. The audit's facts:
- the folder browser is `crates/app/src/folder_pick.rs` (rfd, app only;
  inventory row 73 says "app only", so widening it amends that row);
- hubs can't depend on the app or each other (`docs/design/architecture.md`
  §1, §5): a shared service needs a new support crate (with the §5
  checklist and an audit-table row in the same commit), or a pick
  request/answer domain on `dpl-fabric` with the app owning the dialog;
- the editor's Browse is `crates/composer/src/browse.rs`; saves go to a
  fixed `<library>/inbox` (`composer/src/lib.rs` save, ViziWiz captures);
  the editor's intake has the last typed path (`composer/src/intake.rs`);
  chat Attach is "not connected"; reveal-in-folder is duplicated
  (`crates/app/src/chat.rs`, `crates/egui-pilot-ai-cli/src/main.rs`).

## Landmines

- **Never pipe a proof or drill's output** (a scratch Postgres inherits the
  pipe); redirect to files and stop it with `pg_ctl`.
- **`docs/requirements.md` is behind a guard:** read it with Read or Grep;
  any shell command naming it is refused.
- **Scenarios stall on this machine** (known broken #2).
- **The Coach ruling:** it ships in the customer build (2026-12-15);
  `plans/coach-correctness.md` F3 must follow that before it is built.

## Verify commands

- `git log --oneline origin/main -3` shows #388.
- `gh run list --branch main --limit 1`: the three lanes.
- `ls docs/journal` holds only this file.
