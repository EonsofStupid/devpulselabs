# Documents

**Truth:** architecture §4 (document law), `research/lesson-slide-schema.md`.
**Crates:** `crates/doc` (`dpl-doc`), `crates/comp` (`dpl-comp`), and the
document side of `crates/workflows` (`dpl-workflows`).

## Kinds

- A document kind is one Rust struct in its crate, with its enums beside it
  (`Background`, `Block` in `crates/doc/src/lib.rs`).
- A closed vocabulary is a `const` list with its accessor (`ROLES` and
  `roles()`, `INKS`, `ENTERS` and `enters()`), pinned by a census test.
- **To add a kind:** the struct, its `schemas/<kind>.v1.schema.json`, a test
  that checks every seed against that schema, and the version and file
  name below. Then add it to the doc map.

## Instances

- One document per instance, as `<id>/<kind>.json` with its companions:
  `library/slides/<ulid>/slide.json` beside `revs/<rev>.json`.
- **The version** is `"schema": "dpl.<kind>/<major>"` (`dpl.slide/3`,
  `dpl.lesson/1`, `dpl.look/1`). A load refuses a newer major.
- **Writing** goes through `dpl_doc::save_json`, the one crash-safe writer:
  pretty JSON with a final LF, written via tmp, then `.bak`, then rename.
- **Seeds** are found by the seed loader under `seeds/<kind>/…`. The
  operator's documents live in the library (`library.md`).
- **To add an instance:** write the file in its folder. No rebuild.

## Folders and names

- **The file name is the kind:** `slide.json`, `lesson.json`, `look.json`,
  `episode.json`, `comp.json`.
- **Ids:** ULIDs for what the operator copies freely (slides), kebab-case
  everywhere else. A folder name is never an id.
- **Schemas:** `schemas/<kind>.v<major>.schema.json`, with
  `$id` `https://devpulselabs.local/schemas/<kind>.v<major>.schema.json`.

## Tests

- Inline `mod tests`.
- Each kind has a schema-pin test, which loads its seeds against
  `schemas/`, using `jsonschema` as a dev-dependency.

## Exceptions owed

| What | Removed by |
|---|---|
| An integer `v` instead of `schema`: `comp.json`, `theme.json`, template `episode.json`, the four workflow documents | unscheduled |
| The architecture's document law says "`v`", and `schema` is the newer form | this pattern's approval amends it |
| No schema for `comp.json`, `theme.json`, template `episode.json`, `intake-prefill.json` | unscheduled |
| `$id` as `urn:devpulselabs:…` (bible, brainstorm, storyboard, workflow) | unscheduled |
| Schemas checked only in tests, not when a document loads | unscheduled |
| Two episode reserved lists (`lib.rs:1471` vs `episode.rs:405`) | unscheduled |
| `find_upward` walks up from the exe and the working folder to find `seeds/` (ADR-014 law 5); the seeds need a home beside the exe first | unscheduled |
| Code headers cite deleted plans (`lessons-ls3`, `linked-looks-lk1`, `-lk2`) | unscheduled |
