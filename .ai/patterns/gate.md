# The gate and tests

**Truth:** architecture §5 (the new-crate checklist) and §6 (the audit),
`ops/definition-of-done.md`, AGENTS.md ("Commands"),
`eguipilotai-devpulse-authoring.md` (scenarios).
**Crate:** `crates/xtask` (`xtask`). `cargo green` is the gate.

**The dependency DAG:** `xtask` is a developer rail. It may read any
crate's manifest and depend on the product crates it audits. Nothing
depends on `xtask`, and it stays strictly egui-free (pinned by the census).

## Kinds

**Two lanes, one gate.**
- **The scripts lane (no compile).** Fast, static source walks for folder
  taxonomy, naming and structural boundaries. It runs on its own in the
  pre-commit hook and in CI, and it runs first, so a structural violation
  fails before anything compiles.
- **The build lane (`xtask`, `cargo green`).** Compiled, type-aware phases.
  - Each phase is one function in `crates/xtask/src/main.rs`, called once,
    in order, from `fn green`: fmt → lock → docs-status → spawn → structure
    → contracts → coverage (reports only) → clippy → devtools → tests →
    release build → smoke.
  - A phase large enough to need unit tests lives in its own module
    (`devtools.rs`, `ai/`).

**Audit tables:** a `const` inside its audit, paired with the matching table
in architecture.md. Both change in the same commit, with the reason
recorded.

**To add a phase:**
1. Implement it. A check that needs no compiling goes in the scripts lane.
   Otherwise write the phase function, or a module if it needs tests.
2. Wire one call into `fn green` (the build lane), or into the scripts
   lane's entrypoint.
3. Add its `main` task arm and usage line (xtask phases).
4. Document its line in architecture §6.

## Instances

- **UI scenarios:** `tests/eguipilotai/<domain>/<behavior>.toml` (the target
  layout). The `id` matches the kebab-case file name.
- **A scenario's state:** a `[fixtures.<id>]` in `.eguipilotai.toml`, with a
  scratch `CONTENT_ROOT` under `target/eguipilotai/<id>/`.
- **Profiles:** a `[profiles.<id>]` in `.eguipilotai.toml`.
- **Crate fixtures:** `crates/<crate>/tests/fixtures/`. Only the gate's own
  fixtures live in `tests/fixtures/` at the repo root.
- **To add a scenario:** the scenario's TOML file, plus its fixture if it
  needs new state. No code.

## Folders and names

- **Unit tests are colocated** with what they verify:
  - an inline `#[cfg(test)] mod tests` for a small module;
  - a colocated `tests.rs`, or a `tests/` submodule, for a larger one.

  A crate-level `tests/` folder holds only real-exe drills or standards
  corpora.
- **Name a test by the behaviour it proves**, as a sentence:
  `a_plain_dependency_of_the_app_fails_twice`.
- **Hermetic scratch:** every test uses a private scratch folder, removed
  on exit, and never the operator's library.

## Proving behaviour

- Exercise the public entry point the caller uses. Assert an outcome the caller can
  observe, such as a saved draft reopening with its original text. For a regression,
  show the check failing on the defect and passing on the fix when reproducible.
- Start each UI drill with its own scratch library and provider state. Run it
  independently. If it fails, name the first failed step and expected outcome,
  and keep the trace so the next run can reproduce it.
- Prove Postgres persistence against a real server with a scratch database per
  test. For subscription resume, use a real provider session, reopen the project,
  and verify that the next turn continues that session. Authored fixtures cover
  UI behaviour with controlled provider responses.

## Tests of the gate

- **Audit tables** are tested inline against synthetic input
  (`devtools.rs`, `ai/`).
- **A real-graph failure** is proven by a deliberate mutation, recorded in
  the plan's evidence.

## The golden-pattern gate

New phases, audits and scenarios ship with zero new exceptions. The
existing debt stays in the ledger below until each item closes.

## Exceptions owed

| What | Removed by |
|---|---|
| The scripts lane does not exist yet: structural checks run inside the compiled `structure` phase, and the pre-push hook runs fmt and clippy | unscheduled (its home is named when the lane is planned) |
| 83 scenarios sit flat in one folder; the authoring doc specifies `<domain>/<behavior>.toml` | unscheduled |
| Scenario names mix domains (`chat-`) with pass ids (`st2-`, `rs-`) | unscheduled |
| Running EguiPilotAI scenarios in the gate | planned in (d). Run the real-executable drills separately today. |
| Automated mutation testing | proposed nightly forge job in [the forge plan](../../docs/plans/forge-ci.md). |
| Fixtures are split across three places (`tests/fixtures`, `crates/*/tests/fixtures`, `interop/fixtures`) | unscheduled |
| The 7 crate-level `tests/` folders are not yet audited against the exe-drill or corpus rule | unscheduled |
| `ORPHAN_ALLOWED` still names two crates that are now workspace members | unscheduled |
| The `main.rs` header and `.cargo/config.toml` list only four phases | unscheduled |
| 26 per-crate `fn scratch` helpers, instead of one shared test-scratch utility | (d) |
