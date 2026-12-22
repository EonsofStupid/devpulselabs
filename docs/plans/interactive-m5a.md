# Interactive M5a: a component's own state machine, on the interactions engine

Rulings: R323 part 5 ("both kinds", one dispatcher: a component's own state
machine in its `state.rs`, declared in its `component.json`), R311, R316,
the operator's order of 2026-12-21 (I1 #392, M3 #393, M4 #394, then M5).

## 1. Context

Ten components keep tap state of their own (the donut's selected slice, the
checklist's ticks, the reveal's opened rows, the quiz's picks…). Each is a
struct that paints itself, so on a real slide they paint only their words
(known broken 12), and their taps exist only on the gallery card. M5 moves
them onto the one renderer and the one dispatcher; it is split in two PRs
because it is ten components and a new engine:
- **M5a (this plan):** the engine, proven on the donut, the checklist and
  the reveal.
- **M5b:** choice, quiz, cost meter, predict, drag-match, stats and code
  (code's Copy needs a side effect, the clipboard, which M5b adds to the
  engine), then `SlideTemplate` and `contract::instantiate` are deleted.

## 2. Goal and non-goals

**Goal:** the donut, the checklist and the reveal paint on every real slide
and answer taps in the show and in the editor's live preview, through one
engine: a typed state machine per component (`state.rs`), held by the
slide's `Live` for the visit, at rest (its default) in thumbnails and the
wall.

**Non-goals:** the other seven (M5b); authored chains that drive a
component's machine (a later step); a look change.

## 3. Ground truth (read 2026-12-22 at `5110e0f2`)

- `live.rs`: `Live::tap(map, slide, step, at, now)` is the one tap rule (the
  open pop-up, then the smallest shown block with a chain, else the beat);
  the deck and the editor's preview both call it; `restart` clears a visit.
- `render/body.rs`: `Body` carries no interaction state; painters are
  `fn(&Body)`.
- The three structs: `DonutShare.selected: Option<usize>` (a tap on a slice
  toggles it); `Checklist.checked_at: Vec<Option<f64>>` (a tap anywhere
  checks the next open item, presenter law); `RevealList.revealed_at`
  (a tap anywhere reveals the next row).

## 4. Design

### 4.1 The engine (`dpl-slides`, new `machine.rs`)

```rust
pub trait Machine: Default + Serialize + DeserializeOwned {
    /// A tap on the component (`part`: the part under it, if any). True
    /// when the machine took it; false lets the deck's beat have it.
    fn tap(&mut self, slide: &Slide, part: Option<&str>, now: f64) -> bool;
}
```
`registry::machine_of(id)` maps a component to its tap (one line each).
`Live` holds the slide's machine state as JSON for the visit (`restart`
clears it) and offers a tap to the machine after the pop-up and the chains,
before the beat. `Body::state::<M>()` gives the painter its machine's state:
the visit's in the show, the live preview and the gallery card, the default
at rest (thumbnails, the wall). The gallery `Card` keeps a `Live` of its
own and passes a click through `Live::tap`, so a card answers taps as its
struct did.

### 4.2 The declaration (`component.json`)

A component with a machine says so: `"machine": {"on": ["tap"]}`. A census
test fails a declaration no code carries out, and a machine no contract
declares; `on` names only events of the catalog (`tap`).

### 4.3 The three components

The seven steps of `organize-code-and-data.md` §4.2, plus `state.rs`:
- **donut** (`slices` and the centre words in the body): tapping a slice
  toggles it (pulled out, its share in the centre); a tap off the ring
  clears it, and the beat takes a tap when nothing was selected.
- **checklist** (`heading` in the column; `items` in the body, with the
  progress meter): a tap checks the next open item until all are checked,
  then taps go to the beat.
- **reveal** (`heading` in the column; `items` and the counter in the
  body): a tap reveals the next row until all are shown, then the beat.

## 5. Wiring (one PR, `feat/interactive-m5a`)

Engine and `Live` first, then the three components, the census test, the
docs, shots and `cargo green`.

## 6. Proof

- Tests: each machine's transitions; `Live` offers a tap to the machine
  before the beat and gives the beat the tap once the machine is done; the
  body tests cover all three; the census test.
- Shots, before and after, of the real show (`--present`, then `--tap` to
  drive a tap) at 1440×900 and 1100×700.
- `cargo green`.

## 7. Risks

- **Taps in the show:** a checklist or reveal now takes taps until it is
  complete, as its gallery card always did (presenter law); the beat comes
  after.
- **The gallery card** must keep its taps: `Card` runs the same `Live`
  (§4.1); a test taps a gallery card.

## 8. Evidence

Filled in when this lands.
