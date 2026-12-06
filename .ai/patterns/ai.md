# AI

**Truth:** architecture §1 (AI), `plans/chat-ah2-any-ai.md` (the provider
schema, R305–R307), ADR-017 (capabilities).
**Crates:** everything under `crates/ai/`:
- `core`, `dpl-ai-core`: the vocabulary and the catalog, as pure data;
- `host`: presence and usage across providers;
- `accounts`, `profiles`, `browser-auth`, `imagine`;
- `providers/<vendor>`, `dpl-ai-<vendor>`.

## Kinds

- **The provider contract** is the trait `ProviderRuntime`
  (`crates/ai/core/src/adapter.rs`).
- **The vocabulary:** `Capability::ALL`, pinned by its census, and
  `ChatEventKind`.
- **A provider protocol** is one crate: `crates/ai/providers/<vendor>`.
  - It declares `PROVIDER`, `<Vendor>Usage` and `<Vendor>HistoryDecoder`.
  - Each is registered once: `usage_adapters()` with its census in
    `crates/ai/host/src/usage.rs`; presence through `specs()`, derived from
    the catalog.
- **AI depends on no chat crate.** The one named exception is in
  architecture §1, and the gate checks it.
- **To add a vendor:** the crate, its catalog entry, and one line in each
  registry it joins. The censuses say which are missing.

## Instances

- **Every AI DevPULSE knows is a catalog entry** (`dpl.ai-catalog/1`):
  `crates/ai/core/catalog/acp-registry.json`, the vendored ACP registry,
  pinned by sha256; and `devpulse.json`, our own entries.
- **The operator's AI data** lives in the account's `.userdata/.ai/` (see
  `library.md`):
  - accounts: `chat/accounts.db`;
  - profiles: `chat/provider-profiles.db`.
- **A vendor's own history** stays in the vendor's folder
  (`~/.codex/sessions`, `~/.claude/projects`). It is read, never copied.
- **To add an AI with no rebuild:** a catalog entry in the library. AH2
  delivers this; see the exceptions owed.

## Folders and names

- **Crates:** `crates/ai/<part>` → `dpl-ai-<part>`; a provider is
  `crates/ai/providers/<vendor>` → `dpl-ai-<vendor>`.
- **Modules** are `<name>.rs` beside `<name>/`, never `mod.rs`.
- **Vendored protocol files** keep the vendor's names
  (`crates/ai/providers/codex/schema/*.json`, plus `VERSION`).

## Tests

- Inline. Fixtures are inline JSON (`catalog.rs`, `presence.rs`).
- A vendored schema is pinned to its CLI version (`PINNED_CLI_VERSION`).

## Exceptions owed

| What | Removed by |
|---|---|
| The catalog is compiled in (`include_str!`); a new AI needs a rebuild | AH2 |
| `dpl.ai-catalog/1` has no file in `schemas/` | AH2 |
| Live adapters are a hand list in the app (`"codex"`, `"grok"`) | AH2 |
| History decoders are registered by hand in the app, with no census | AH2 |
| Grok's runtime has its own field instead of the shared `runtimes` map | AH2 |
| The operator's AI data lives at `.usr/.ai/` until the migration pass moves it to `.userdata/.ai/` | unscheduled (a migration pass) |
| Cursor has presence but no usage adapter | unscheduled |
| The Imagine cache is in `.userdata/cache/imagine`, not `common/cache` | unscheduled |
| `dpl-ai-cursor` is missing from the egui-free census | unscheduled |
