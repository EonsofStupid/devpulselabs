# Engines and tools

**Truth:** architecture §1 (engine crates) and §4 (ADR-009: an external
capability is a subprocess behind a seam), `dptools-deps/README.md`,
ADR-013 (the browser driver).
**Crates:**
- **Engines:** `crates/engine-<name>` → `dpl-engine-<name>`: capture, media,
  steps, ae, browser.
- **Process and depot infrastructure:** `crates/proc` (`dpl-proc`, quiet
  spawning), `crates/tools-deps` (`dpl-tools-deps`, the verified depot).
- **Lottie and FFI:** `crates/lottie` (the façade), `crates/lottie-render`
  (the spawned C++ FFI leaf).
- **Supporting domain crates:** `crates/guide`, `crates/intent`,
  `crates/ledger`, `crates/svg`.

**The dependency DAG:** engines are egui-free leaves below every surface,
hub and the shell (architecture §1). They depend on document crates,
`dpl-proc` and `dpl-tools-deps`, never upward. `dpl-proc`, `dpl-intent` and
`dpl-svg` have no internal dependencies.

## Kinds

- **Engine crates:** one crate per concern, strictly egui-free (pinned by
  the census).
- **Spawned processes:** every subprocess goes through `dpl_proc::quiet`, or
  carries a `// spawn-audit: exempt(<reason>)` marker. The spawn audit
  enforces this.
- **Native `-sys` links** are allowed only in `dpl-lottie-render`
  (`SYS_ALLOWED`).
- **Tool identity:** a `DependencyId`, paired with a `DependencyFamily` that
  names its depot folder.
- **The approval and scoped-grant boundary.** When an AI asks an engine to
  run a tool (D1–D4), the request consumes the shared, cross-domain
  primitive: default block, then a UI interrupt, then a reversible, scoped
  grant. An engine never decides for itself what an AI may run.
- **To add an engine:**
  1. create the crate, `crates/engine-<name>`;
  2. add its census entries (egui-free, plus a ceiling if it is pure);
  3. complete the new-crate checklist (architecture §5).

## Instances

- **Tool entries are data:** a `[[dependency]]` entry in
  `dptools-deps/sources.<name>.toml`, with id, family, version, target,
  source and entrypoint. `sources.example.toml` is committed;
  `sources.local.toml` is not.
- **Staging:** `cargo xtask stage-tool-deps` writes
  `dptools-deps/<family>/<id>/<version>/`, plus `manifest.json`.
- **Resolution:** the app finds each tool through `resolve_current`. Every
  binary is SHA-verified, and nothing is resolved from `PATH`.
- **To add a tool:**
  1. add its `[[dependency]]` entry;
  2. stage it with `cargo xtask stage-tool-deps`;
  3. add the one line in the app that hands the resolved path to its engine.

## Folders and names

- **Engines:** `crates/engine-<name>` → `dpl-engine-<name>`.
- **Binaries:** kebab-case names, declared, from snake_case sources
  (`capture-cli` ← `src/bin/capture_cli.rs`).
- **Tool ids:** kebab-case. **Families:** lower-case words (`media`,
  `provider`, `browser`).

## Tests

- **Unit tests** are inline in their module files.
- **Real-tool drills** live in the crate's `tests/` folder, marked
  `#[ignore]` when they need the staged tool
  (`engine-browser/tests/browser_drill.rs`).
- **The smoke gate:** the gate's smoke phase renders real frames from
  `tests/fixtures/lottie/`.

## The golden-pattern gate

New engines and tools ship with zero new exceptions. The existing debt
stays in the ledger below until each item closes.

## Exceptions owed

| What | Removed by |
|---|---|
| Tool ids are Rust constants, listed again by hand in xtask; no census | unscheduled |
| The `engine-*` family (5 crates) is flat, not `crates/engine/<name>` | unscheduled |
| Some engines pin dependency versions instead of inheriting the workspace's | unscheduled |
| The `guide.json` manifest is camelCase, with no `schema` | unscheduled |
| `release-contract.md` and `sources.example.toml` claim a `PATH` fallback that the code refuses | unscheduled |
| ADR-009 has no file of its own; it is one bullet in architecture §4 | unscheduled |
| The ledger's domains are bare strings, with no enum or census | unscheduled |
