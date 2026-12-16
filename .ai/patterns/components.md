# Components and slides

**Truth:** design-system §4.7 (the folder pattern), architecture §4
(component law), `research/lesson-slide-schema.md`.
**Crate:** `crates/slides` (`dpl-slides`). The gallery lives in the
Workbench (`crates/hubs/workbench/src/library.rs`).

## Kinds

- A component is a kind and its contract together:
  - the code is its body painter;
  - the data is its contract, `component.json` (`dpl.component/1`).
- The list is `demos()` in `crates/slides/src/registry.rs`. `components()`
  and `contract_of` derive from it, and `painter_of` maps each body kind to
  its painter.
- Census tests in `registry.rs` pin all of it:
  - the count;
  - the folder pattern;
  - disk against the registry;
  - body against painter;
  - fields against declared ids;
  - seeds filling their contracts.
- **To add a component:** the folder below, one line in `demos()`, and its
  painter in `painter_of`. The census tests say what is missing.

## Instances

- **The contract** is `crates/slides/src/components/<snake_id>/component.json`.
  It is compiled in with `include_str!`, and checked against
  `schemas/component.v1.schema.json` by the tests and the `contracts` phase.
- **A contract only grows.** The `contracts` phase compares it with `main`
  (`evolution_problems`).
- **Variants, props, slots and examples** are data in the contract, never
  code.
- **A slide refers to a component** as `<id>@<major>` (`title@1`).
- **Templates and the operator's slides** are documents (`documents.md`).

## Folders and names

- **One folder per component:** `component.json`, `mod.rs` and `paint.rs`,
  plus `state.rs` when it holds state. Nothing else (`registry.rs`, the
  folder census).
- **The folder** is the snake form of the kebab id
  (`bar_compare` ↔ `bar-compare`).
- **Slot, prop and axis ids** are snake_case. Contract ids and tags are
  kebab-case.
- **Versions are semver.** A fork records `forked_from: <id>@<x.y.z>`.

## Tests

- Inline, in `registry.rs` and the census files.
- The renderer's tests are in `render/tests.rs`.
- The Workbench scenarios in `tests/eguipilotai/` drill the gallery.

## Exceptions owed

| What | Removed by |
|---|---|
| 19 components are stateful structs built with `::demo()`, not `Card::of(contract)` | M3–M5 (R311, R316) |
| The `component_contract!` macro is indented inside the struct components | M3–M5 |
| Columns, charts and the interactive cards paint only their words on a real slide | M3–M5 |
| `plans/components-ls4.md` is cited by code but missing from the doc map | unscheduled |
| `group_chip`, `lift_tile`, `carousel_row` and `tile_grid` (`crates/coldlight/src/patterns.rs`) are used only by the chat window; none is in the slide element census (the operator's 2026-08-03 words; card owed) | unscheduled |
| The accordion lives inside the shell rail, not in `cl::patterns` | CS1 (chat program §4.8.5) |
| The provider selection burst and the chips' sporadic hover (the operator's 2026-08-02 words; card owed) are unbuilt; `crates/coldlight/tokens/motion.json` has neither | unscheduled |
