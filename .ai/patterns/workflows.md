# Workflows

**Truth:** `design/workflow-doctrine.md`, `plans/wiredfront-workflows-program.md`.
**Crate:** `crates/workflows` (`dpl-workflows`).
- **Domain (egui-free):** `dpl-workflows` holds the core types, validation,
  `DryRunner`, the crash-safe writer and the schemas.
- **Execution surface:** `crates/composer` (`WfRunner`).

**The core rule:** a workflow is a typed, declarative document that the app
executes, never a bespoke code path.

**The dependency DAG:** `dpl-workflows` is a pure domain crate, with no UI
dependency. Runners in higher layers, such as `crates/composer`, depend on
`dpl-workflows`, never the reverse.

## Kinds

- **Stage kinds:** `StageKind`, executed through the `StageRunner` trait.
  `DryRunner` lives in `crates/workflows`, and `WfRunner` in
  `crates/composer`.
- **Intake fields:** `IntakeFieldKind`.
- **Surfaces:** `Surface`.
- **Brainstorm operations:** `BrainstormOp` and its `apply`.
- **The approval and scoped-grant boundary.** When stages gain AI,
  app-driving or tool execution (D4), privileged and cross-project
  operations consume the shared, cross-domain primitive: default block,
  then a UI interrupt, then a reversible, scoped grant. Approval logic is
  never local to a workflow.
- **To add a stage kind:**
  1. add a `StageKind` variant;
  2. implement its arm in every `StageRunner`;
  3. add its rules in `validate`;
  4. update `schemas/workflow.v1.schema.json`.

## Instances

- **The workflow document:** `WorkflowDoc`, checked by `validate` and
  refused by `execute` when invalid.
- **Seeds:** the built-in workflows, format profiles and brainstorm
  scaffolds.
  - Each is exposed through one registry function: `workflows()`,
    `format_profiles()`, `brainstorm_scaffolds()`.
  - Each is pinned by a census test.
- **Schemas:** `workflow.v1`, `storyboard.v1`, `bible.v1` and `brainstorm.v1`
  in `schemas/`, pinned by `mod schema_pin`.
- **Run output** goes into a fresh folder in the library's `content/inbox/`:
  `workflow-<id>[-<n>]/storyboard.json` and
  `brainstorm-<id>[-<n>]/brainstorm.json`.
- **Guided explainer:** the editor reads a saved bible or a promoted board's intake answers. A tailored run keeps its `bible.json`, `workflow.json` and `storyboard.json` together in a fresh run folder.
- **Persistence:** every write goes through the crate's one crash-safe
  writer, into `fresh_dir`.
- **To add a workflow (the target):** drop a schema-valid workflow document
  into the library. No rebuild, and a strict version-gated merge once
  data-loaded seeds land. Today a Rust seed function is still needed; see
  the exceptions owed.

## Folders and names

- **Ids** are kebab-case (`kebab_ok`).
- **Document file names** are crate constants: `storyboard.json`,
  `workflow.json`, `bible.json`, `brainstorm.json`, `intake-prefill.json`.
- **Run folders** are `<kind>-<id>[-<n>]`.

## Tests

- **Unit tests** are inline in their module files.
- **Interop tests:** `tests/interop_*.rs`. They drill the Arazzo and Open
  Workflow standards corpora in `crates/workflows/interop/{fixtures,schemas}/`.
- **Scenario tests:** `tests/eguipilotai/wiredfront-workflows.toml` and
  `tests/eguipilotai/chat-brainstorm.toml`.

## The golden-pattern gate

New workflow capabilities and sibling domains ship with zero new
exceptions. The workflows' existing debt stays in the ledger below until
each item closes.

## Exceptions owed

| What | Removed by |
|---|---|
| The built-in workflows are Rust functions, not seed documents loaded from data | unscheduled (its own plan, ai-folder §2) |
| No stage calls an AI, drives the app or runs a tool | D4 (AI drives the app) |
| The doctrine lists three schemas and two documents; there are four and five | unscheduled |
| The brainstorm run folder is `brainstorm[-n]`, not `brainstorm-<id>` | unscheduled |
| No census for `StageKind` or `BrainstormOp` | unscheduled |
| The integer `v` (see `documents.md`) | unscheduled |
