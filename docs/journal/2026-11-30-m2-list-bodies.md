# R316 — M2: lists painted on real slides, one component pattern

## Done so far

- **R316 recorded:**
  - the nightly is not needed now;
  - focus on organizing the existing code;
  - the component library on boring, predictable patterns, with variants
    kept with the lesson or slide;
  - the public `nightly` release (2026-11-09) and its tag were deleted on
    the operator's word.
- **M2 built on `feat/m2-list-bodies`** (plan:
  [move and organize](../plans/organize-code-and-data.md) §4.2):
  - **The contract:** a layout's `body: { "slots": [...] }`, needing
    `anchor: top`; `LaidOut::in_body`.
  - **The renderer:** `render/body.rs` (`Body`, `Paint`, `Body::fit`,
    `item_id`/`item_of`). In `stack.rs`, the column takes at most a third
    when there is a body, and the rest goes to `registry::painter_of`.
  - **The registry:** `Card` (a contract's first example on the one
    renderer) replaces nine structs:
    - agenda, features, timeline, each with a `paint.rs`;
    - title, media, quote, section, stat, callout, with no `paint.rs`.
  - **The slide model:** `Slide::items`, `item_words` and `set_item_words`.
  - **The editor:** each list item is a tap target
    (`editor.item/<slot>/<n>`), with a tray to edit its words.
  - **The harness:** `--author-layout <id>` opens a real slide of any
    component.
  - **Deleted:** `Density`.
  - **Moved to M5:** stats (a card flips) and code (Copy holds "Copied"),
    since both keep state.
- **Fixed on the way:** the timeline's first and last labels ran off the
  stage, the gallery included. The new body test found it.
- **A crash caught before landing:** the Layouts shelf draws every
  component live on small cards. There the agenda's row height went
  negative, and so did a font size (`Bad px_scale_factor`), killing the
  debug app in `layout-make`. Each painter now draws nothing for an item
  with no room, and `every_body_survives_a_tiny_stage` sweeps stage heights
  from 8 to 400 px. It fails without the guards.

## Exact next step

- Run `cargo green`, open the PR, merge, then read `main`'s run.
- Rebuild the release exe.
- **Then M3 (columns):** split and compare, through the same seven steps.

## Landmines

- **The editor's stage is small** (455×255 at 1440×900; 285×158 at
  1100×700), and type stops shrinking at the fluid floor. A painter must
  scale its item with `Body::fit`, or its words spill out of their box.
- **A painter must never ask for a font size of zero or less.** epaint
  debug-asserts it, so the debug app dies while release paints garbage.
  Return early when an item has no room.
- **The author carousel can't be swept by the pilot** (`scroll-into-view`
  timed out on the Layouts shelf). Use `--author-layout <id>` instead.
- **Photograph with `--shot-frame 180`.** Frame 6 catches lists before
  they fade in.
- **The pilot needs the devtools build:**
  `cargo build -p devpulselabs --features eguipilotai-devtools`.

## Verify commands

```sh
env -u ASSETS_ROOT -u USERDATA_ROOT CONTENT_ROOT=<scratch>/content \
  cargo test -p dpl-doc -p dpl-slides -p dpl-editor
# before/after shots: the scratchpad's m2_gallery_shots.sh and
# m2_slide_shots.sh → target/drills/m2/{before,after}
target/release/eguipilotai.exe test devpulse-windows tests/eguipilotai/list-items.toml author-m2
cargo green
```
