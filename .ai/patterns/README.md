# Golden patterns: where every new thing goes

**Status:** approved by the operator through the approval card,
2026-12-04 to 2026-12-06. The law these patterns serve is
`docs/design/architecture.md`. A pattern cites it and never restates it.

## The rule: code defines kinds, data declares instances

- **A kind is Rust.** It is one enum or trait. It is listed by one
  registry function, beside it, and pinned by one census test that fails
  when the code and the list drift (architecture §4, census law).
  Examples: a painter per component body, a provider protocol, a workflow
  stage kind, an interaction card.
- **An instance is data.** It is a schema-checked JSON document, loaded at
  runtime. A copy compiled into the binary is only a seed. Adding an
  instance never needs a rebuild. Examples: a template, a workflow, an AI,
  a role, a room, a tool entry, an app pack.

## The shapes, the same everywhere

| What | Shape |
|---|---|
| An instance with no companions | `<id>.json` |
| An instance with companions (revisions, media, code) | `<id>/<kind>.json`, companions beside it |
| Its id | kebab-case; a ULID only where the operator makes copies freely (slides) |
| Its version | `"schema": "dpl.<kind>/<major>"` inside the document; a newer major is refused |
| Its schema | `schemas/<kind>.v<major>.schema.json` at the repo root |
| A seed (compiled in) | `crates/<…>/library/<kind>/<id>.json`, read with `include_str!` |
| An operator override | in the account's `.userdata/` (see `library.md`); it replaces a seed of the same id only at a higher version |
| A crate | `crates/<name>` → `dpl-<name>`; a family of more than three → `crates/<family>/<name>` → `dpl-<family>-<name>`. Hubs keep their plural folder (`crates/hubs/<name>` → `dpl-hub-<name>`), and AI providers drop their middle folder (`crates/ai/providers/<vendor>` → `dpl-ai-<vendor>`) |
| A developer-only crate | `crates/devtools/<tool>` → `dpl-dev-<tool>` |
| A module with children | `<name>.rs` beside `<name>/` |
| A test | colocated with what it verifies: an inline `#[cfg(test)] mod tests` for a small module, a colocated `tests.rs` or `tests/` submodule for a larger one; a crate-level `tests/` folder only for a real-exe drill or a standards corpus |

## The patterns

| Boundary | File | Truth |
|---|---|---|
| Documents | `documents.md` | architecture §4 (document law) |
| Components and slides | `components.md` | design-system §4.7, architecture §4 (component law) |
| AI | `ai.md` | architecture §1 (AI) |
| Chat | `chat.md` | architecture §1 (chat) |
| Workflows | `workflows.md` | workflow-doctrine |
| Engines and tools | `engines.md` | architecture §4 (ADR-009) |
| Library and storage | `library.md` | ADR-014, portable-storage |
| Hubs, shell and app | `hubs.md` | shell.md, architecture §1 |
| The gate and tests | `gate.md` | architecture §6, definition-of-done |
| Devtools | `devtools.md` | architecture §1 (devtools) |

## Cross-cutting rules (every pattern)

- **The dependency DAG.** Each pattern states its crates' direction.
  Dependencies point down (architecture §1), never up or sideways.
- **One approval and scoped-grant primitive.** Every privileged or
  AI-initiated action (a write, a tool run, a UI action) consumes the one
  shared, cross-domain primitive: default block, then a UI interrupt, then a
  reversible, scoped grant. No domain owns or reimplements it. Today its
  surface is the approval card (`chat.md`, `devtools.md`); its shared home
  lands in D1–D2.
- **Two `.ai` homes, never mixed.** The repo's `.ai/` is for developing
  DevPULSE: skills, these patterns, the coding AIs' chats. The
  application's own data is `.userdata/`, and its AI data is
  `.userdata/.ai/`. The same name in two places is deliberate: where it
  sits names its intent.
- **Projects are sessions.** Project awareness is a platform concern that
  the shell and chat share. Each project is its own isolated session, with
  its runtime state under `.userdata/projects/<id>/` (`library.md`,
  `hubs.md`).
- **The golden-pattern gate.** A new domain or capability built on a
  pattern ships with zero new exceptions. Existing debt stays in each
  pattern's ledger until it closes.

## Exceptions owed

Each pattern ends with what does not follow it yet. An exception names the
pass that removes it, or says **unscheduled**: the operator decides when an
unscheduled move runs. Nothing is fixed in passing, and nothing new copies
an exception.
