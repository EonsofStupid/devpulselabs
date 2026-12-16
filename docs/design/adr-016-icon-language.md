# ADR-016 — The icon language: SVG sources → generated stroke geometry

**Status:** FILED 2026-07-30. Authored in a parallel session as "ADR-015"
while #163 merged the same territory as `adr-015-svg-icon-engine.md`;
renumbered and filed during the 2026-07-30 alignment pass. This file
keeps §4's styled paint vocabulary (brutal at icon scale; clay per the
2026-07-30 "clay IS a button" doctrine ruling) and §5's
operator-SVG-same-pipe future, both gated on the vision mock
(`docs/design/mocks/visual-language-v3-mock.html`).

The icon engine is ADR-015 (`dpl-svg`, stroked meshes baked at build,
the Lucide pool at `crates/coldlight/assets/lucide/`, the registry
`crates/coldlight/tokens/icons.json`).

**Original status:** PROPOSED 2026-07-29 (rides the V3a pass PR; merging
the PR ratifies it).

## Context

- Operator redirect (2026-07-29, verbatim): *"Lucide for now that we will
  style in neubrutalist and claymorphism variants"* — the personal SVG
  library becomes a LATER intake through the same pipeline, not the gate.

## Decision

Decisions 1–3 (sources, geometry, build-deps) are ADR-015's.

4. **Style is applied at paint, never baked into assets.** The icon is
   geometry; the treatment is applied when it is painted: `cl::draw_icon`
   (plain, tintable), `cl::draw_icon_brutal` (the neubrutalist hard-offset
   shadow at icon scale) and `cl::icon_label` (an icon as a label), all in
   `crates/coldlight/src/lib.rs`; clay = the icon sitting IN `cl::clay()`
   (doctrine: content sits in it; clay is never a button). Trait data lives
   in `crates/coldlight/tokens/traits.json`.
5. **The operator-SVG future is the same pipe.** Their library lands as a
   sibling source dir + `icons.json` entries through the SAME generator;
   the registry API does not change. Curating/normalizing that set is its
   own later pass (POAM V3 note).
