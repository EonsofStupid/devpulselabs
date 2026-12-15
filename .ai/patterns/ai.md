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
- **Connectors** (`crates/ai/core/src/connector.rs`): an AI's MCP servers
  as `McpServer`, and one `McpDirectory` per AI that folds what it reports.
  A mode a connector can serve names its tool markers in the composer
  census, so a new tool-backed mode is data.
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
- **The operator's AI records** live in the backend (`library.md`,
  `plans/backend-postgres.md`), each behind a port in its own crate:
  - saved bots: `dpl_ai_core::bots::BotStore` (`ai.bots`, `ai.bot_tasks`);
  - provider profiles: `dpl_ai_profiles::ProfileStore` (`ai.provider_profiles`);
  - the activation ledger and permission modes: `dpl_ai_accounts::AccountStore`
    (`ai.provider_activations`, `ai.provider_settings`). The ledger is held in
    memory; its changes are queued and kept through the backend's worker.
- **The operator's AI files** (roles, rooms, project chats) stay in the
  account's `.userdata/.ai/`.
- **An AI's connectors** stay in the AI's own settings
  (`~/.codex/config.toml`). DevPULSE lists them, asks the AI to re-read
  them or start a sign-in, and never holds a credential.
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
| Cursor has presence but no usage adapter | unscheduled |
| The Imagine cache is in `.userdata/cache/imagine`, not `common/cache` | unscheduled |
| `dpl-ai-cursor` is missing from the egui-free census | unscheduled |
