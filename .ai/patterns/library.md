# Library and storage

**Truth:** ADR-014 (the three rings), `plans/portable-storage.md` (ST),
`plans/organize-code-and-data.md` §4.3 (the final layout, R311 M6–M8),
`design/estate-and-agent-seam.md`, and the operator's ruling of 2026-12-06:
one application ring, `.userdata/`, with the app's AI data in
`.userdata/.ai/`.
**Crates:**
- **The library layer (egui-free):**
  - `crates/roots` (`dpl-roots`): the library, its rings and `Layout`. It is
    pure, with an exact dependency ceiling (architecture §2).
  - `crates/volume` (`dpl-volume`): drive and folder identity, read-only
    (ST5c). A location keeps its folder's identity, so it follows a
    rename or a move on its drive under any letter; the only Win32
    calls `dpl-roots` reaches (architecture §3).
  - `crates/index` (`dpl-index`), `crates/estate` (`dpl-estate`),
    `crates/ledger` (`dpl-ledger`): egui-free storage engines.
  - `crates/backend` (`dpl-backend`): the one backend adapter
    (`plans/backend-postgres.md`). It is the only crate that names the
    engine (Postgres, and Dragonfly for live chats from BE3). A domain
    declares a port, a trait and its records, in its own pure crate, and
    `dpl-backend` implements it. Its address and secret are machine-local
    (`dpl_roots::machine`, then `backend/`).
- **Projects and sessions:** project awareness is a platform concern,
  consumed by both the shell and chat. Both know which projects are active,
  and each project is its own session.

**The dependency DAG:** nothing in the library layer depends on a hub, the
shell or a surface; callers pass paths built from `Layout`. Platform and
domain crates, chat included, consume `dpl-roots` and the project session
state, never the reverse.

## The layout (one library)

```text
<program>/roots.toml               where the library lives
<state>/libraries.json             this computer's libraries; the last
                                   opens where no roots.toml says otherwise
<library>/library.json             its identity (refused when newer)
<library>/common/{cache,temp}      shared, disposable
<library>/accounts/<account>/
  content/     operator-authored work: library/{slides,lessons,looks}, shows, inbox
  assets/      captured or imported media: captures/<kind>/<job>
  .userdata/   the application's own data, one ring:
    index.db, analytics/
    .ai/         what AI made or learned: chat/ (roles, rooms, accounts, profiles),
                 projects/<id>/ (chats, logs, context, media)
    projects/<id>/   each project's estate and session
```

## Kinds

- **The layout** is `Layout` in `crates/roots/src/model.rs`. A new ring
  folder needs:
  - a field on `Layout`;
  - its creation in `ensure_rings`;
  - its check in `validate_layout`;
  - a census test pinning the ring list.
- **The estate's partitions** are `Tree` and `Tree::ALL`, pinned by a census
  test. Each new storage concern claims its own partition.
- **Per-project isolation:** each project owns its own folders and its own
  storage handle, built from `Layout`:
  - its AI data at `.userdata/.ai/projects/<id>/`;
  - its app state at `.userdata/projects/<id>/`.

## Instances: where each kind of data goes

- **The operator's work:** `content/`. Each document is a folder
  (`documents.md`).
- **Captured or imported media:** `assets/`.
- **The app's runtime and project state:** `.userdata/`. It is rebuildable
  or migratable, never authored by hand. Per-project handles live under
  `.userdata/projects/<id>/`.
- **What AI made or learned:** `.userdata/.ai/`. This covers roles, rooms,
  learned governance profiles, chats and other AI artifacts, per project
  under `.userdata/.ai/projects/<id>/`.
- **The coding AIs' data:** strictly the repo's `.ai/`, never the app's
  `.userdata/.ai/`. The two are never mixed.
- **Machine-local state:** outside the library, in the platform's state
  folder, `dpl_roots::machine::state_home()`: `libraries.json` (the
  libraries this computer opened, and which was last), `chat/` (project
  bindings) and `backend/` (`backend.json`, the secret, and DevPULSE's own Postgres:
  `data/pg<major>-<os>-<arch>/` and `log/`).
- **The records that travel with the library:** `.userdata/backend/portable.sql`,
  written by the window that stops DevPULSE's Postgres, and restored into a
  new data folder on another computer or a new Postgres major.
- **Never in the library:** secrets and credentials.
- **The approval and scoped-grant boundary.** Any AI operation that
  writes, moves or deletes in the operator's library (D1–D4) consumes the
  shared, cross-domain primitive: default block, then a UI interrupt, then
  a reversible, scoped grant. Sources are never mutated in place; a change
  files a new copy.

## Folders and names

- **Ring and folder names** are lower-case and defined once in code. A path
  is always built from `Layout`, never by joining strings.
- **Versions:** every persisted library file carries
  `"schema": "dpl.<kind>/<major>"`, validated against its pinned schema
  (README). A load refuses a newer version. A migration copies, checks,
  then renames.

## Tests

- **Colocated:** tests live with the module they verify: an inline
  `#[cfg(test)] mod tests` for a small module, or a colocated `tests.rs`
  (or `tests/` submodule) for a larger one. A crate-level `tests/` folder
  holds only a real-exe drill or a standards corpus (README).
- **Hermetic:** every test runs against a private scratch library. The gate
  injects `CONTENT_ROOT`, `ASSETS_ROOT` and `USERDATA_ROOT`
  (`target/gate-tests`). No test may find or touch the operator's library.

## The golden-pattern gate

New library folders, partitions and data kinds ship with zero new
exceptions. The existing debt stays in the ledger below until each item
closes.

## Exceptions owed

| What | Removed by |
|---|---|
| `crates/chat/projects` lives under `crates/chat/`, not as a platform-level project and session crate that chat consumes | unscheduled |
| `library.json` and older documents carry an integer `v`, not `"schema": "dpl.<kind>/<major>"` | unscheduled |
| The ring folders are listed by hand in five places in `dpl-roots`, with no census test | unscheduled |
| `Tree` has no census test | unscheduled |
| The estate is one per account, not one per project under `.userdata/projects/<id>/` | unscheduled |
| Per-project `logs/`, `context/` and `media/` have no writer yet | R312 (internal build) |
| `portable-storage.md` says `.aidata` and R303 says `.usr/.ai`; both give way to `.userdata/.ai` | unscheduled |
| ADR-014 puts cache and temp in `.userdata`; the code uses `common/` | P3 (docs-one-truth) |
| Shows in two shapes: `content/<show>/<ep>` and `content/shows/<show>/episodes` | unscheduled |
| `find_upward` walks up from the exe to find `seeds/` (ADR-014 law 5); the seeds need a home beside the exe first, which M8's approved scope does not cover | unscheduled |
| The legacy `content/` tree at the checkout; bringing in the library | M8: the operator's **Move it** |
| The library index is a Turso file, not backend rows | BE4 |
| The estate is Fjall, not the backend's `app.state` | BE6 |
