# Devtools

**Truth:** architecture §1 (the devtools boundary), §3 (the owed list) and
§4 (naming); `plans/ai-folder.md` §4.0; `.ai/README.md`.
**Homes:**
- `crates/`: product code that ships.
- `crates/devtools/<tool>` (`dpl-dev-<tool>`): developer-only tools.
- `.ai/`: the coding AIs' configuration and development data. It holds no
  source code, and it is never mixed with the app's `.userdata/.ai/`.

**The dependency DAG:**
- A devtools crate may depend on product crates.
- A product crate never depends on a devtools crate. The one exception is
  `crates/app`, through its optional devtools feature, which release
  builds leave out.
- Dev-dependencies are allowed.
- The gate enforces both the release graph and the dependency direction
  (`crates/xtask/src/devtools.rs`).

## Kinds

- **Developer tools:** one crate per tool in `crates/devtools/<tool>`, named
  `dpl-dev-<tool>`.
- **The app's developer code:** an optional dependency under the devtools
  feature, behind `#[cfg(feature = "devtools")]`, checked by the gate's
  devtools phase.
- **The approval and scoped-grant surface.** `dpl-dev-fold` is the coding
  AIs' current surface for the shared, cross-domain primitive: default
  block, then a UI interrupt, then a reversible, scoped grant. When the
  primitive's contract moves to its shared home in D1–D2 (see `chat.md`),
  `dpl-dev-fold` hosts it rather than owning it.
- **To add a tool:**
  1. create `crates/devtools/<tool>` (`dpl-dev-<tool>`);
  2. add it as a workspace member;
  3. complete the new-crate checklist (architecture §5).

## Instances (in `.ai/`)

- **Skills:** `.ai/skills/<name>/SKILL.md`. Its `name` matches the folder,
  and its `metadata.group` names a ledger group.
- **Agents:** `.ai/agents/<name>.md`, with its Cursor model declared in
  `.ai/cursor.json`.
- **Ledger groups:** one entry per group in `.ai/ledger/groups.json`.
- **Hooks:** `.ai/hooks/hooks.json` (Claude) and `.cursor/hooks.json`
  (Cursor). Every hook runs `cargo xtask ai hook`, except the permission
  card, which runs `dpl-dev-fold`.
- **MCP servers:** `.ai/.mcp.json` (Claude) and `.cursor/mcp.json` (Cursor).
- **Patterns:** `.ai/patterns/<boundary>.md`.
- **Never committed:** `.ai/chat/`, `.ai/fold/`, `.ai/ledger/*.jsonl`.
- **After adding a skill or agent:** run `cargo xtask ai sync` to regenerate
  Cursor's pointers; the gate fails when they drift.

## Folders and names

- **The executable boundary:** the program behind any `.ai/` feature lives
  in `crates/devtools/`, never inside `.ai/`.
- **Naming:** kebab-case for skill folders, agent files, group ids and
  tools.

## Tests

- **Colocated** with what they verify:
  - an inline `#[cfg(test)] mod tests` for a small module;
  - a colocated `tests.rs`, or a `tests/` submodule, for a larger one.

  Each uses a stand-in for any window or host, such as the stand-in window
  in `dpl-dev-fold`'s MCP tests.
- **The real binary** is proven by screenshots taken at a real `--window`
  size.

## The golden-pattern gate

New developer tools and `.ai/` extensions ship with zero new exceptions.
The existing debt stays in the ledger below until each item closes.

## Exceptions owed

| What | Removed by |
|---|---|
| `egui-pilot-ai-runtime`, `-transport`, `-runner`, `-cli`, `dpl-chat-testkit`, `dpl-coach-overlay` and `dpl-desktop-spike` live outside `crates/devtools/` | A5 |
| The app's feature is `eguipilotai-devtools`, not `devtools` | A5 |
| `egui-pilot-ai-cli`'s `main.rs` has no `//!` header | A5 |
