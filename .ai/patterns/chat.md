# Chat

**Truth:** architecture §1 (chat), `plans/chat-project-storage.md` (R303),
`research/chat-rooms-and-roles.md`.
**Crates:** `crates/chat/<part>` → `dpl-chat-<part>`.
- **Domain (egui-free):** `core`, `store`, `interactions`, `runtime`,
  `projects`, `social`, `context` and `extensions`.
- **Surfaces:** `renderers`, `window` and `windows`.
- **Developer-only:** `testkit`, used only as a dev-dependency.

**The dependency DAG:**
- `core` is the leaf.
- Domain crates stay egui-free, with no circular imports.
- Surfaces depend on domain crates, never the reverse.
- `testkit` is never a runtime dependency.

## Kinds

- **Commands:** `commands()` in `crates/chat/core`, pinned by a census test.
- **Event renderers:** `BUILT_IN_RENDERERS` in `crates/chat/renderers`, one
  per `ChatEventKind`. A duplicate kind is refused, and a census pins the
  count.
- **Interaction cards:** `InteractionContent` in `crates/chat/interactions`.
  The fold round, its kinds and its step rules are in
  `interactions/src/fold.rs`.
- **Approval and scoped-grant cards:** a shared, cross-domain primitive.
  - The contract runs: default block, then a UI interrupt, then a
    reversible, scoped grant. That contract and its ColdLight painters
    belong to no one domain.
  - `dpl-chat-interactions` and `dpl-chat-renderers` consume it rather than
    own it, so every domain shares one governance contract.
- **Card painters** live in `crates/chat/renderers`, on ColdLight tokens. The
  chat window and the shared approval surfaces consume them.
- **To add a card:** a variant in `InteractionContent`, its text bound in
  `validate`, and its painter registered in `crates/chat/renderers`.

## Instances

- **Roles and rooms are the canonical model** for data-driven library
  instances.
  - **Seeds:** `crates/chat/core/library/{roles,rooms}/<id>.json`
    (`dpl.role/1`, `dpl.room/1`), validated against `schemas/role.v1` and
    `schemas/room.v1`.
  - **The operator's library:**
    `<account>/.userdata/.ai/chat/library/{roles,rooms}/<id>.json`.
  - **Merge** (`Library::with_user`) is strict and version-gated. An
    operator file replaces a seed of the same id only at a higher version,
    and a newer seed version wins on upgrade.
  - **To add a role or room:** drop a schema-valid JSON file into the
    library. No rebuild.
- **Project chats:** `<account>/.userdata/.ai/projects/<id>/chats/`. The
  project's workspace holds only its marker, `.devpulse/chat/project.json`.
- **Machine-local state:** the registry, trust and Codex storage profiles.
  They live outside the library, in the platform's state folder
  (`DPL_CHAT_STATE_HOME` overrides it).

## Folders and names

- **A data file is named by its `id`**, in kebab-case (`red-team.json`
  holds `"id": "red-team"`).
- **Seeds** live under `<crate>/library/<kind>/`.

## Tests

- **Unit tests** are inline in their module files.
- **The design-system guard:** `crates/chat/window/tests/no_raw_colour.rs`
  enforces ColdLight tokens.
- **Fixtures** come from `dpl-chat-testkit`, as a dev-dependency.

## The golden-pattern gate

This layout is the golden pattern for new domains. A new domain built on
it ships with zero exceptions. Chat's existing debt stays in the ledger
below until each item closes.

## Exceptions owed

| What | Removed by |
|---|---|
| The approval card's contract and painter live in chat (`interactions/src/fold.rs`, `renderers/src/fold.rs`), not in a shared home; scoped, reversible grants do not exist yet | D1–D2 (AI drives the app) |
| The operator's roles, rooms and project chats live at `.usr/.ai/` until the migration pass moves them to `.userdata/.ai/` | unscheduled (a migration pass) |
| The app links `dpl-chat-testkit` through its devtools feature (`chat-native-proof`) | A5 |
| Interaction cards have no census test | unscheduled |
| The chat window paints its own events instead of through `dpl-chat-renderers` | unscheduled |
| The fold round joins `InteractionContent` only when the in-app chat creates one | D2 (AI drives the app) |
| `dpl-chat-context` and `dpl-chat-extensions` are missing from the egui-free census | unscheduled |
| `dpl-chat-extensions` has no dependent | unscheduled |
| The state folder's casing differs by OS (`DevPULSE/chat` vs `devpulse/chat`) | unscheduled |
| `crates/app/src/chat.rs` has no `//!` header | unscheduled |
