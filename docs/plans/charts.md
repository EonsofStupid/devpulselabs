# Charts: seven charts paint on real slides (component library, M4)

Rulings: R311, R316 (the components, M2 to M5), R323 (the component
library), the operator's order of 2026-12-21 (I1 #392, M3 #393, then M4,
M5). The pattern is `organize-code-and-data.md` §4.2.

## 1. Context

Eight chart components are still structs that paint themselves: bar
compare, line trend, probability bars, stack layers, gauge dial, radial
progress, cost-meter face and donut share. On a real slide they paint only
their words, or nothing (known broken 12).

## 2. Goal and non-goals

**Goal:** seven charts paint on every real slide (the show, the editor,
thumbnails, the Author shelf) with the gallery look kept, and every part a
chart draws is a tap target in the editor whose tray edits it: a bar's
label, value and colour; a line's name, numbers and colour; a mark along
the bottom; a dial's value; the words drawn inside the chart.

**Non-goals:** the **donut** moves in M5: tapping a slice pulls it out and
shows its share, which is the component's own state (a state machine), and
a stateless painter would lose it. New charts; a new chart look.

## 3. Ground truth (read 2026-12-22 at `bb75888d`)

- `chart/stage.rs`: `ChartStage` fits a 960×540 logical space into a rect;
  `mono_label` and `display_text` paint text (their rect is dropped).
- Five charts paint on the `ChartStage` (bar compare, line trend, gauge,
  radial, cost meter); probability bars and stack layers paint on `Fluid`.
- Their text slots (`unit`, `prompt`, `value`, `label`, `readout`) are drawn
  inside the chart, in the chart's voice. `frac` and `level` are data slots
  holding one number from 0 to 1. Line trend's `labels`, like split's lines,
  are list items stored as bare strings (one text field each).
- `render/stack.rs` keeps body slots out of the column; a layout whose
  column names no slot gives the whole room to the body.
- `editor/src/lib.rs`: the item tray edits only text fields
  (`Slide::set_item_words`); a data block that holds a number, or a text
  block drawn by a body, has no tray of its own.

## 4. Design

### 4.1 Every body slot is a part

A painter returns one rect per part: a list item (`<slot>/<n>`), or any
other slot it draws, keyed by the slot (a column, a dial's number, words
inside the chart). The body test counts a list's items, else one per slot
(none for empty words).

### 4.2 The data (`dpl-doc`)

- `Slide::number(slot)` and `Slide::set_number(slot, f64)`: a data slot
  holding one number.
- `Slide::set_item_field(slot, n, field, Value)`: one field of a list item,
  any kind; on a bare-string item, the string itself. `item_words` reads a
  bare-string item as its one field.

### 4.3 The painters (`dpl-slides`)

The seven steps of §4.2 for each chart: a `layout` whose column names no
slot and whose body names every slot (`anchor: top`); the version goes to
1.1.0; `paint.rs` holds the moved code, reading `Body`; `Card::of` and one
`painter_of` line; the struct, `demo()`, `ui()` and `SlideTemplate` impl are
deleted. `ChartStage::mono_label` and `display_text` return the rect they
painted, so a painter can key it. `Body::tone()` reads the slide's Colour
prop as a tone (else the contract's default), for the series colours;
`Body::words(slot)` and `Body::number(slot)` read one slot. A painter on a
stage too small to hold it paints nothing.

### 4.4 The editor (`dpl-editor`)

- The item tray edits every field its contract gives a list item: words,
  a number (a drag value), numbers (one box, "1, 3, 9"), a colour
  (swatches, plus "The slide's colour").
- A number slot is its own tap target (`editor.value/<slot>`); its tray is
  a slider from 0 to 100%.
- Words a body draws open a words-only tray (the chart sets their size and
  ink, so Font, Size and Ink are not offered).

### 4.5 Docs

`organize-code-and-data.md` (the M4 row; the donut moves to M5's row),
`design-system.md` §4.7, `status.md` (known broken 12 names the donut and
the interactive cards).

## 5. Wiring (one PR, `feat/charts-m4`)

`dpl-doc`, then `dpl-slides` (the stage's rects, `Body`, seven charts, the
registry, tests), then `dpl-editor` (trays), then docs, shots and
`cargo green`.

## 6. Proof

- Tests: the body tests cover all seven at full size and as a miniature;
  `every_body_survives_a_tiny_stage`; bare-string items read and change; a
  kittest changes a bar's value and a dial's value through their trays.
- Shots, before (`main`'s exe) and after: the real show (`--present`) and
  the gallery, at 1440×900 and 1100×700.
- `cargo green`; drift may not rise above 240.

## 7. Risks

- **The gallery look.** The code is moved, not rewritten; the shots compare.
- **A chart's own words** move from fixed struct fields to slots the
  painter reads; an empty slot draws nothing, as before.
- **The donut** keeps painting only its words on a real slide until M5.

## 8. Evidence

Filled in when this lands.
