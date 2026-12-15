# Pass — the ColdLight Resource Matrix (fonts, icons, and every embedded asset)

**Status:** not executed, written 2026-08-04 and kept unmerged until retired
merge 9 ([plan](retired-merges.md)) brought it onto `main` on 2026-12-15.
That merge landed this plan's seam and its measurement, not its steps:
- `cl::TypeRole`, `cl::type_id` and `cl::styled_type_id` (the seam the
  residency plane lands behind, §3);
- the drift ratchet (`cargo xtask drift`, `architecture.md` §7).

§4's steps 1 to 8 remain owed.

## 0. The ratified ruling (operator, 2026-08-04)

The operator asked for After-Effects-class graphic editing and content
creation:
- every font in the platform available everywhere, for designing the
  platform and new content and slides;
- a smart, optimized large library of fonts and presets;
- fonts allowed in from outside folders by symlink.

Their exact words go to them as a requirement card; a quote lives only in
`requirements.md`.

Three things this settles, permanently:

1. **Fonts are CONTENT, not chrome overhead.** Nothing is deleted for binary
   size. A deep, diverse font drawer is a *product capability* of an AE-class
   tool, not a cost to be trimmed. The prior session's "retire Phosphor to save
   488 KB" recommendation is **withdrawn** — it optimized the wrong axis.
2. **The library is large and OPEN.** Embedded curated pool *plus* the
   operator's own directories (junction/symlink included). A closed
   `&'static [FontDef]` array is not the shape.
3. **It is the ColdLight matrix, so it must MIX AND MATCH.** Any trait, any
   element, any slide can name any font in the catalog. Font is already an
   override axis in the trait system (`docs/design/doctrine.md:67`) — this pass
   is what finally makes that axis *live*.

## 1. Context — why this pass exists

The trait matrix has a `font` override axis. **Nothing consumes it.** Every
painter in the workspace hardcodes `FontId::proportional(…)` and drops
`style.font` on the floor. The axis is dead, and it is dead for a structural
reason: there is no component that can turn a *font id* into a *usable egui
family at paint time*. Adding font sources without that component would just
produce a bigger dead axis.

So this is not "a font loader" and "an icon registry" as two chores. It is one
missing layer — **the resource plane the matrix composes over** — and both
fonts and icons are instances of it. Getting it right is what lets ColdLight
actually be hyper-modular instead of nominally modular.

## 2. Current state (every line read in-session, 2026-08-04, `9a915e4`)

### 2.1 What ColdLight generates today

`crates/coldlight/build.rs` runs eight generators from eight authored sources.
Two are resource generators and they use **different, both-incomplete** shapes:

| Generator | Source | Runtime form | Payload law |
|---|---|---|---|
| `generate_fonts` (`build.rs:191`) | `tokens/fonts.json` + `assets/fonts/` | `include_bytes!` → `FontDef.bytes` | all 13 embedded, **all 13 resident at boot** |
| `generate_icons` (`build.rs:123`) | `tokens/icons.json` + `assets/lucide/` | build-time tessellated meshes | 24 of a 1,756 pool enter the binary |

The icon generator is the correct pattern and the font generator is not. Icons
do the expensive conversion **out of band** and ship a cheap runtime
representation with no global state. Fonts ship raw bytes and then hand *all of
them* to a global, eagerly-parsed egui structure at boot.

### 2.2 The boot path

`apply_theme` (`crates/coldlight/src/lib.rs:685-730`) builds one
`FontDefinitions` and calls `ctx.set_fonts` once:

- `Phosphor.ttf` inserted (`lib.rs:696`) and pushed onto `Proportional` +
  `Monospace` (`lib.rs:700-706`).
- Every pool font inserted, each getting its own `FontFamily::Name(id)` whose
  stack is `[self, default_sans, phosphor]` (`lib.rs:718-729`).

Result: **14 faces parsed at boot, unconditionally, whether or not a single
glyph of them is ever drawn**, and Phosphor sits in the fallback chain of all
13 families even though the M2 census proved zero glyph consumers remain.

### 2.3 The egui 0.35 facts that constrain the design

Read from the vendored registry source, not from memory:

- **`FontsImpl::new` eagerly parses EVERY entry in `font_data`**
  (`epaint-0.35.0/src/text/fonts.rs:980-1000`): a `FontFace::new` per entry, in
  a loop, at construction.
- **It `panic!`s on a bad file** — `.unwrap_or_else(|err| panic!("Error parsing
  {name:?} TTF/OTF font file: {err}"))` (`fonts.rs:994`). An operator font
  directory *will* contain a malformed or unsupported file. Handing external
  bytes straight to egui is an app-kill.
- **`Context::add_font` sets `self.fonts = None`** (`egui-0.35.0/src/context.rs:2546`
  region, applied at `context.rs:543-563`) — i.e. every single font add
  **re-parses all resident faces and discards the texture atlas and the entire
  galley cache**.
- `add_font` is **idempotent by name** (`context.rs:2066-2075`) and **queues to
  the next frame** via `memory.add_fonts` — you cannot synchronously obtain a
  face. Anything that requests a font must tolerate one fallback frame.
- `InsertFontFamily`/`FontPriority::{Highest,Lowest}` (`fonts.rs:464-484`) is
  the only knob for fallback ordering; `FontData.index` (`fonts.rs:458`) is how
  `.ttc` collections address a face.

**The load-bearing conclusion: `FontDefinitions` is not a library. It is a
bounded working set, and every mutation of it is O(all resident faces) plus a
full atlas rebuild.** A 300-font library can never live in it. That single fact
determines the entire architecture below.

### 2.4 viziwiz's actual control surface

Post-M2, most viziwiz chrome paints through the matrix correctly — the chip
helper (`crates/viziwiz/src/palette.rs:700-760`) composes
`cl::compose(tone, "neubrutalist", &[], state)`, paints the trait's shadow /
fill / edge, and draws a registry icon beside its word. That part is right.

What is **not** done:

- `palette.rs:709` and `:747` hardcode `FontId::proportional(13.0)` and ignore
  `style.font` entirely — the dead axis, at the highest-traffic control in the app.
- `palette.rs:295` — `ui.pilot_button(REFRESH_WINDOWS, "↻")`, a raw Unicode
  glyph masquerading as an icon. Never migrated.
- `palette.rs:397` — `ui.button("↻")`, same defect, and it is a bare egui
  button: no trait composition at all.
- `palette.rs:279`, `:593` — `ui.selectable_label`, stock egui widgets sitting
  outside the matrix.
- The registry has no id for refresh, and none for the several window/audio
  affordances these controls need.

## 3. Target design — three planes

The resource layer is **three planes with one-way dependencies**. Conflating
them is what produced the current state.

```
  PLANE 3  COMPOSITION      trait.font = "orbitron"   (a CATALOG id, always)
              │                    compose() → ResolvedStyle.font: FontRef
              ▼
  PLANE 2  RESIDENCY        FontResidency::ensure(id) -> Resolved
              │             bounded LRU · pinned tier · the ONLY egui toucher
              ▼
  PLANE 1  CATALOG          every font the platform knows about, metadata only
                            embedded ∪ shipped ∪ operator roots (symlink/junction)
```

### Plane 1 — the Catalog (unbounded, metadata only, zero parse cost)

One entry per *face*, carrying no glyph data:

```rust
pub struct FaceEntry {
    pub id: FaceId,                 // stable, hashed from source+index
    pub family: String,             // "Orbitron"
    pub style: FaceStyle,           // weight, italic, width  (from the OS/2 + name tables)
    pub class: FaceClass,           // display | retro | ui | mono | script | symbol
    pub source: FaceSource,
    pub provenance: Provenance,     // Embedded | Shipped | External { root_id }
}

pub enum FaceSource {
    Embedded { bytes: &'static [u8], index: u32 },   // .rodata — no I/O, ever
    File     { path: PathBuf,       index: u32 },    // mmap on demand
}
```

**A catalog of 5,000 entries costs nothing** because no entry holds a parsed
face. It is built from the union of:

- the **generated embedded registry** (`tokens/fonts.json` → `build.rs`, exactly
  as today — this is why the current generator survives, extended not replaced),
- a **runtime scan of registered roots**, each root an operator-added directory.
  Junctions and symlinks are followed by `std::fs` on Windows transparently;
  the scan records the *resolved* path so a broken link is a catalog-load
  warning, not a paint-time panic.

The scan result is indexed into the estate's Fjall store (already in-tree,
`docs/…/infra-estate-fjall-moka-axum`), keyed by `(path, mtime, len)`, so
a 3,000-file font directory is walked once and re-validated incrementally.

### Plane 2 — Residency (bounded, LRU, the only code that touches `egui` fonts)

```rust
pub struct FontResidency {
    resident: LruMap<FaceId, ResidentFace>,   // cap: RESIDENT_CAP
    pinned:   HashSet<FaceId>,                // chrome — never evicted
}

pub enum Resolved {
    Ready(egui::FontFamily),        // resident now — paint with it
    Loading(egui::FontFamily),      // queued; paint the fallback this frame
    Rejected(FaceId),               // failed validation — never retried
}
```

Rules, each forced by §2.3:

- **`RESIDENT_CAP` is a hard cap** (start at 32 faces). Exceeding it evicts LRU
  non-pinned faces through one `set_fonts` rebuild.
- **The pinned tier is the chrome working set** — the UI sans, the mono, and
  whatever `apply_theme` needs to render its own widgets. Pinned faces are
  resident from boot and never evicted, so the app can always draw itself.
- **Adds are BATCHED per frame.** Because each add costs a full re-parse,
  `ensure()` queues into a pending set that is flushed once at end of frame in
  a single `set_fonts`. Never one `add_font` per visible list item.
- **Bytes are validated BEFORE egui sees them.** External files are parsed with
  `skrifa`/`read-fonts` (already in-tree via harfrust — no new third-party
  crate) to confirm a usable face and to read family/style metadata. A file
  that fails is marked `Rejected`, logged once, and shown in the UI as a
  disabled catalog card. **egui is never handed an unvalidated byte.**
- `Loading` is a first-class state, not an error: `ensure()` calls
  `ctx.request_repaint()` and the caller paints the fallback family for that
  one frame.

### The specimen problem — and why it generalizes the icon law

A font wall showing 500 fonts each rendered in its own face would demand 500
residents. That is the naive design and it is fatal. The answer is the one the
icon engine already proved:

> **Do the expensive conversion out of band; ship the cheap runtime form.**

- **Embedded tier** — specimens are rasterized **at build time** in `build.rs`
  (a *build-dependency* rasterizer costs nothing at runtime and does not touch
  the dep ceiling) and emitted as a small alpha bitmap per face, exactly as
  icons are emitted as meshes. The font wall scrolls 200 specimens with **zero**
  residents.
- **External tier** — a catalog card renders the family name in a *pinned* UI
  face until the operator focuses it; focusing one font makes exactly one face
  resident, which the LRU absorbs. Runtime specimen rasterization is
  deliberately **deferred** — it is a real feature, but it is not needed to make
  the library usable, and pre-release velocity says ship the tier that works.

### Plane 3 — Composition (the dead axis wakes up)

`ResolvedStyle` gains `font: Option<FontRef>` resolved from the trait's `font`
axis (already authored, already generated, already composited — it is only the
*consumption* that is missing). Painters change from:

```rust
FontId::proportional(13.0)                       // today: axis ignored
```

to a ColdLight call that goes through residency and honours the fluid ramp:

```rust
cl::font_id(&style, fluid.fs_ui(), &mut residency)   // trait font ∘ fluid size
```

This is the whole point of the pass: after it, **a trait can restyle a
surface's typeface by data alone**, and the same catalog serves platform chrome
and slide content from one registry — the operator's "globally available for
designing the platform and new content/slides", literally.

### The generalized law (to be written into `docs/design/architecture.md`)

Every embedded resource class obeys the same four-part shape, whether it is
fonts, icons, or the raster art that comes later:

1. **Vendored source on disk** in the owning crate, verbatim, with LICENSE +
   VERSION beside it. Sources are never mutated.
2. **An authored manifest** `tokens/<class>.json` — one entry per *meaning*.
3. **A `generate_<class>` in `build.rs`** that fails the build on manifest⇄disk
   drift and emits the **runtime-cheapest representation** — geometry for
   vectors, bitmaps for specimens, raw bytes only when the consumer demands
   bytes. Always `include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), …))`, never
   a `src`-relative path (the generated file lives in `OUT_DIR`).
4. **A typed `*Def` + `fn <class>_def(id) -> Option<&'static _>`**; unknown → `None`.

Plus the two rules the current code violates:

- **Embedded ≠ resident.** Bytes in `.rodata` cost a few MB of file size and
  zero CPU. Residency costs a full re-parse of everything. **Embed generously;
  make resident stingily.** This is what reconciles "reliably embedded, never
  pulled at launch" with "a large library".
- **Call-site ⇄ manifest is gated.** Fonts/presets/traits cross-validate refs at
  build time; icons do not, so a typo'd id degrades silently — `draw_icon`
  paints a hairline box (`lib.rs:201`) and deck's `tool_button` renders the raw
  id **as text** (`crates/deck/src/lib.rs:673`), indistinguishable from an
  intentional word-button. The `xtask` structure phase gains an icon census.

## 4. Changes, in execution order

Each step compiles and is independently committable.

1. **`crates/coldlight` — catalog types.** `FaceId`, `FaceEntry`, `FaceSource`,
   `FaceStyle`, `FaceClass`, `Provenance`. `generate_fonts` extended to emit
   `FaceEntry`s with `FaceSource::Embedded` instead of today's flat `FontDef`
   (`FontDef` kept as a deprecated-free rename, no shim — call sites move in the
   same commit, per the no-shim law).
2. **`crates/coldlight` — `FontResidency`.** LRU + pinned tier + batched flush +
   `Resolved`. Unit-tested headless: cap enforcement, pin immunity, eviction
   order, idempotent `ensure`, `Rejected` never retried.
3. **`apply_theme` rewritten** to register **only the pinned chrome set**, not
   all 13. Phosphor **stays vendored and stays in the catalog** (it is a symbol
   face and this is a design tool) but leaves the fallback chain of the 13 text
   families, where it was never wanted.
4. **External roots.** `FontRoot` registration (add/remove/rescan), the walker
   with symlink/junction resolution, `skrifa` validation + metadata extraction,
   Fjall-backed index keyed on `(path, mtime, len)`.
5. **Build-time specimens** for the embedded tier; the Library fonts wall
   (`crates/hubs/workbench/src/library.rs:742`) re-pointed at specimens so it
   scrolls with zero residents.
6. **Plane 3 wiring.** `ResolvedStyle.font` consumed; `cl::font_id(...)`; the
   viziwiz chip (`palette.rs:709,747`) becomes the first honest consumer.
7. **viziwiz button completion** — registry ids added for refresh and the
   remaining affordances; `↻` at `palette.rs:295` and `:397` migrated to painted
   icons; the two `selectable_label`s brought into the matrix.
8. **The gate.** `xtask` structure phase gains: the icon census (every literal
   id at every call site must resolve) and the asset law (no runtime `assets/`
   path outside declared exceptions). `docs/design/architecture.md` + the audit
   table in `crates/xtask/src/main.rs` amended **in the same commit** — structure
   is law.

## 5. Boundaries — what this pass does NOT touch

- **viziwiz LAYOUT.** Explicitly next, explicitly not now (operator: "one thing
  at a time"). This pass changes what buttons are *made of*, never where they sit.
- **The workbench editor rebuild.** Later pass, on top of this plane.
- Runtime specimen rasterization for external fonts (§3, deferred deliberately).
- Variable-font axis exposure (`wght`/`wdth` sliders) — the catalog carries the
  metadata so the later pass is additive, but no UI here.
- Presets: the operator named "fonts and presets" together. Presets already
  cross-validate correctly (`build.rs:629`); they inherit the open catalog for
  free once a preset's `font` field accepts a catalog id. No preset rework here.

## 6. Verification

- `cargo green` — with `cargo clean -p dpl-coldlight -p dpl-viziwiz` first, per
  the warm-gate law (a warm gate passes on cached clippy verdicts).
- Headless unit tests for residency (cap, pin, eviction, idempotence, rejection).
- A **malformed-font test**: a deliberately corrupt `.ttf` in a scratch root must
  produce `Rejected` + one log line and **must not panic** — this is the test
  that proves external directories are safe.
- Real-exe proofs at both window sizes (`--window 1100x700` and maximized):
  viziwiz palette with every button wearing an icon; the Library fonts wall.
- A residency counter surfaced under `--inspector` so the working set is
  observable, not assumed.

## 7. Commit plan

One branch, `feat/coldlight-resource-matrix`, one PR, merged only on
double-green (`gh pr checks --watch` both lanes). `gh pr list` first — parallel
sessions have duplicated work twice. Steps 1-8 land as ordered commits on that
one branch; no PR-per-fix.

## 8. Evidence

*(filled during execution — gate output, the malformed-font test result, proof
shots at both sizes, and the before/after resident-face count.)*
