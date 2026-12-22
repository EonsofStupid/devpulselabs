# Interactions: the event and action engine (component library, I1)

Rulings: R323 part 5 (drafted 2026-12-21; recorded on the card before this
PR merges), R44, R98, R128, R150, R287 (LS4c, "interactive, with touch
sub-events"), R314, R318.

## 1. Context

Slides react in one way today: a tap anywhere shows the next line (the
slide's `reveals`, set in the editor's On tap tab). Everything else is
missing:
- The seven interactive components each hand-code their own tap logic, and
  on a real slide they paint only their words (known broken 12).
- `Slide.recipe` is reserved and nothing reads it
  (`crates/doc/src/lib.rs:95`).
- Workbench's Interactions shelf is empty
  (`crates/hubs/workbench/src/author.rs:2919`).
- `design-system.md` §3 describes interaction as data, but calls it
  "recipe", a word the industry uses for style variants.

## 2. Goal and non-goals

**Goal:** a slide carries its interactions as data: when a line or a
picture is tapped, or a video ends, do an action to a target. You author
them in the editor's On tap tab. One dispatcher runs them, in the show and
in the editor's preview, and one catalog checks them.

**The first actions:** next, back, play, pause, show, hide, open as a
pop-up, close, pulse.

**The first video pop-up:** tap a line, and the video opens over the slide
and plays. Tapping outside it, or its ✕, closes it.

**Chains and effects (the operator, 2026-12-21: "easily mix interactions
motion and other effects and interactions have them chain together"):**
- one event runs a chain: ordered steps, each with an optional wait;
- a step that moves something carries an effect from the motion pool;
- an action that ends sends its own event, so chains continue across
  events: a video ends, then the pop-up closes, then the next beat.

**Not in this pass** (each is named here so it isn't lost):
- the seven interactive components moving onto state machines in their
  `state.rs`: that is M5, built on this engine;
- hover, drag, keys assigned to actions (R314 puts keys later, with the
  OBS module), conditions and variables, and timed triggers;
- turning a video into an interactive pop-up by itself (the R318
  direction): that needs a video cut into scenes, and the pop-up built
  here is the surface it will use;
- sound (known broken 19): video plays silent, as it does today.
- the node and SVG library for building agent workflows, populated from
  configured providers, subscriptions and API-key labels (the operator,
  2026-12-21): its own milestone, after the component library.

## 3. Ground truth (read 2026-12-21 at `856899ce`)

- **`dpl_doc::Slide`** (`lib.rs:60–100`): blocks (`Text`, `Media` with
  `as: image | video`, `Quote`, `Data`), `reveals`, and the reserved
  `recipe: Option<String>`. `validate` checks `reveals` against block ids.
  No stored slide or seed has a `recipe` key (grep, 2026-12-21).
- **The renderer:** `render_step` returns a `RenderMap` of
  `(block id, Rect)` and has `block_at(p)` (`render/mod.rs:25–48`). Media
  blocks are full-stage backdrops, painted in a pre-pass
  (`stack.rs:82–120`). Text is measured whether it is revealed or not, so a
  step never reflows the slide.
- **Video:** a slide's video loops through `dpl_video::loop_backdrop`.
  `ClipPlayer` (`video/src/clip.rs:129`) plays a finite file and has
  `toggle`, `seek`, `ended` and `texture`; dropping it kills its ffmpeg pipe.
- **The show:** `DeckHost` (`deck/src/lib.rs`). `tap_intent` sends a tap
  in the left 15% back and any other tap to the next beat. One key table
  covers every key (R314).
- **The editor:** `taps_ui` (`editor/src/lib.rs:1681`) puts lines on taps
  (writing `reveals`), takes the teleprompter's words, and previews the
  card at each tap.
- **The motion pool** (`coldlight/tokens/motion.json`): 19 effects,
  `reward-pulse`, `reveal-pop` and `enter-bloom` among them.
- **Seeds:** `seeds/slides/interactive/` exists and is empty.

## 4. Design

### 4.1 The data (`dpl-doc`, new `interaction.rs`)

```rust
/// What happened.
pub enum Event { Tap, Ended }
/// What to do: a typed command.
pub enum Action {
    Next, Back, Close,
    Play { target: String }, Pause { target: String },
    Show { target: String }, Hide { target: String },
    Open { target: String }, Pulse { target: String },
}
/// One link of a chain: an action, the effect it moves by, and how long
/// to wait after the step before it.
pub struct Step { pub action: Action, pub effect: Option<String>, pub wait_ms: u32 }
/// The wiring: when `source` sends `when`, run the chain `run`, in order.
pub struct Interaction { pub when: Event, pub source: String, pub run: Vec<Step> }
```

On a slide:

```json
"interactions": [
  { "when": "tap", "source": "watch", "run": [
      { "action": { "do": "pulse", "target": "watch" }, "effect": "reward-pulse" },
      { "action": { "do": "open", "target": "demo" }, "effect": "enter-bloom", "wait_ms": 300 } ] },
  { "when": "ended", "source": "demo", "run": [
      { "action": { "do": "close" } },
      { "action": { "do": "next" }, "wait_ms": 400 } ] }
]
```

- **`Slide.recipe` is deleted.** `Slide.interactions: Vec<Interaction>`
  takes its place. The field is new and optional, so the schema stays
  `dpl.slide/3`.
- **Loading is strict:** tagged enums with `deny_unknown_fields`, so a
  misspelt action fails at load with a message.
- **`validate` checks:**
  - the source and the target are block ids;
  - play and pause target a video;
  - only a video sends `ended`;
  - there is at most one interaction per event and source;
  - a chain has at least one step;
  - an effect is a motion-pool id, and only on an action that moves
    something (show, hide, open, pulse).
- **A block's starting state is derived, never stored:**
  - a block that some `show` targets starts hidden;
  - a block that some `open` targets lives only in the pop-up, and is
    never painted on the stage.

### 4.2 The catalog (`dpl-doc`, `interaction::catalog`)

One table. The validator, the editor's menus and the Workbench shelf read
it, and later the AI's schema will too:

| What | Sends | Takes |
|---|---|---|
| every block | tap | show, hide, open, pulse |
| a video | ended | play, pause |
| the slide | — | next, back, close |

Each action carries the name and tooltip the editor shows. A component's
own state machine declares its events and actions in its `component.json`
in M5.

### 4.3 The runtime (`dpl-slides`, new `live.rs`)

**`Live`** holds one slide's interaction state, in a show or a preview:
- which blocks are shown or hidden;
- the open pop-up;
- the blocks pulsing (block to start time);
- a clip player for each playing video (block to `ClipPlayer`).

**Its methods:**
- `Live::dispatch(slide, event, source, now)` queues the matching chain:
  each step is due at the previous step's time plus its wait.
- `Live::tick(slide, now)` runs every step that is due, and returns the
  navigation steps (next, back) to the host.
- `restart()` runs on entering a slide.

The state transitions are pure and unit-tested; the players are their only
side effect.

**The renderer:** `render_step_live(ui, rect, slide, styling, step, now,
t0, &mut Live) -> RenderMap` is the one path that carries live state:
- a hidden block isn't painted, but keeps its rect;
- a pulsing block scales by `reward-pulse`;
- a playing video paints its clip's frames;
- the pop-up paints last: a scrim, then a card at 72% of the stage holding
  the block (a video playing, a picture shown whole, or words drawn large),
  with a ✕.

`render_step` becomes `render_step_live` with a fresh `Live`, so there is
still only one path.

### 4.4 The show (`dpl-deck`)

A tap is handled in this order:
1. **An open pop-up takes the tap.** The ✕, or a tap outside the card,
   closes it; a tap on a video inside it plays or pauses the video.
2. **Otherwise, a block with a tap interaction runs it**: the topmost block
   under the tap.
3. **Otherwise, today's rule applies:** the left 15% goes back, anywhere
   else goes to the next beat.

Every frame, a video that has just ended sends `ended`. Arriving on a slide
restarts its `Live`.

### 4.5 The editor (`dpl-editor`, the On tap tab)

A new part, **When it's tapped**, goes under "What each tap shows". It has
one row per line or picture:
- the block's chain, one step per row: its action, its target (Play
  lists only videos), its effect (for an action that moves something) and
  its wait;
- "+ Then…" adds a step, and each step has a remove chip;
- with no chain, one chip row: "Nothing" and each action the block can
  start.

Every chip has a tooltip. Each tap writes `slide.interactions` at once. The
preview beside it is live: tap the card to try it.

### 4.6 Workbench › Author › Interactions (the shelf)

The shelf lists the catalog's actions, one card each. Each card is painted
by the real path: an example slide in the moment after its action (the
pop-up open, a line pulsing, and so on). The shelf's slug `recipes`
becomes `interactions`.

### 4.7 Docs

- **`design-system.md`:** §0's ladder line, and §3 rewritten as
  "Interactions: behaviour as data". "Recipe" keeps only its look meaning.
- **`organize-code-and-data.md`:** the M5 row says the components' state
  machines run on this engine.
- **`AGENTS.md`:** the harness list gains `--tap`, `--author-interaction` and `--author-shelf`.
- **`status.md`.**

## 5. Wiring (one PR, on `feat/component-library`)

| Step | Files | Deleted in the same PR |
|---|---|---|
| 1. The data, the catalog, `validate`, tests | `doc/src/interaction.rs`, `doc/src/lib.rs` | `Slide.recipe` |
| 2. `Live`, the renderer, tests | `slides/src/live.rs`, `slides/src/render/*` | — |
| 3. The show | `deck/src/lib.rs` | — |
| 4. The editor | `editor/src/lib.rs` | — |
| 5. The shelf | `hubs/workbench/src/author.rs` | the empty-shelf branch |
| 6. The seed: **dropped** (no picture or video ships with the app, so a picture seed would open on a "file not found" plate; the Interactions shelf starts a wired card from every action instead) | — | — |
| 7. The harness flags `--tap <block-id>` (with `--present`: taps the block through the show's real dispatch), `--author-interaction <id>` (a card started from an action, the shelf's path) and `--author-shelf <slug>` | `app/src/main.rs`, `hubs/workbench`, `hubs/present`, `AGENTS.md` | — |
| 8. The docs | §4.7 | §3's recipe text |

## 6. Proof

- **Unit tests:**
  - the catalog and `validate`: an unknown action is refused at load, and
    play on a text line is refused;
  - `Live`'s transitions: open then close, show and hide, a pulse that
    settles, and next and back handed to the host;
  - the show's tap order: the pop-up first, then the block, then the beat;
  - the editor writes `slide.interactions` (a kittest that taps "Open as a
    pop-up" and a target).
- **Shots** at 1440×900 and 1100×700 on a scratch library, before and
  after:
  - Workbench › Edit › On tap with the new part;
  - the Interactions shelf;
  - the show before a tap, and after `--tap watch` with the video pop-up
    playing (a 6-second test clip that the depot's ffmpeg makes in the
    scratch library).
- **The gate:** `cargo green`, then `main`'s run read after the merge.

## 7. Risks

- **Taps that used to advance now do something else.** Only a block with a
  tap interaction catches a tap; every other tap follows today's rule. A
  test proves it.
- **Video in the pop-up starts ffmpeg.** There is one `ClipPlayer` per
  opened block, dropped on close and on leaving the slide (`Drop` kills the
  pipe, `clip.rs:268`).
- **The drift ratchet:** the pop-up paints with ColdLight tokens only, and
  the ratchet must stay at 240.
- **A crowded On tap tab at 1100×700:** the new part goes after the
  existing one, and the shots check it.
- **R322 and R323 are not recorded yet.** They are recorded on the card,
  in a session started in `d:/projects/devpulselabs`, before this PR
  merges.

## 8. Evidence

Filled in when this lands.
