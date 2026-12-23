# Pictures in the approval card (R326)

**R326 (2026-12-22).** **Status:** approved through R326's card (round
`requirement-1797983308139-56036`): the operator chose the approval card as
the viewer's home and numbered notes. One milestone, one PR.

## 1. Context

The coding AIs ask the operator through the approval card (`dpl-dev-fold`,
plan `ai-folder` A2 §4.5): a window with the question and choices on the
left and an editable example on the right. It shows only text. Design
references and proof shots live as PNG files the operator has to find and
open by hand, then describe in words what is wrong where. R326 puts the
pictures in the card, beside the question, with pinned notes that come back
to the AI with their place.

## 2. Goal and non-goals

**Goal.**
- `fold_ask` takes `pictures`: one or more image files (PNG, JPEG, WebP).
- The card shows them: fit to the window, scroll (or pinch) to zoom about
  the pointer, drag to pan, **Fit** to see all of it again (a double-click
  would pin a note with its first click), one at a time with the others as
  thumbnails.
- A click (not a drag) pins a numbered note at that spot; its words are
  typed in the notes list. A note's place is kept as fractions of the
  picture (0..1 across and down), so zoom, pan and window size never move
  it.
- The notes come back with the answer (sent, approved with edits, or
  declined), each with its picture's path, its number, its place and its
  words.
- `dpl-dev-fold view <image>…` opens the same viewer without a question;
  closing it prints the notes as JSON on stdout.

**Non-goals.** Drawing, cropping or editing pictures; video; pictures in
the app's own permission prompts (`crates/app/src/drive.rs` passes none);
a picture fetched from the network (a path on this computer only).

## 3. Ground truth (read 2026-12-22)

- The round is `dpl-grant` (`crates/grant/src/fold.rs`): `FoldAsk`,
  `FoldRound::ask`, the steps `Ask`, `Answer`, `Final`, `Approve`,
  `Reject`, `Close`, checked in `apply`. Its file is `dpl.fold-round/1`
  under the gitignored `.ai/fold/`; no JSON schema file exists for it.
- The painter is `dpl_coldlight::patterns::grant::fold_card`, with
  `FoldDraft` as its state between frames.
- The window is `crates/devtools/fold/src/card.rs` (eframe, wgpu, always
  on top, 960×600 by default); the MCP server is `mcp.rs` (`fold_ask`,
  `fold_final`; `outcome` builds the answer the AI reads).
- `crates/app/src/drive.rs` builds a `FoldAsk` for the app's permission
  prompts.
- The workspace already has `image` 0.25 with `png`, `jpeg` and `webp`;
  `dpl-dev-fold` does not depend on it yet.

## 4. Design

### 4.1 The round (`dpl-grant`)

- `FoldAsk.pictures: Vec<String>` and `FoldStep::Ask { pictures }`: the
  files as given, at most `MAX_FOLD_PICTURES` (8), each non-empty, within
  the label bound, ending in `.png`, `.jpg`, `.jpeg` or `.webp`. Absent in
  the file means none, so every round already written reads the same
  (`dpl.fold-round/1` gains an optional field; no new major).
- `PictureNote { picture: usize, x: f32, y: f32, text: String }`, numbered
  by its place in the list. `FoldStep::Answer` and `FoldStep::Reject`
  gain `notes: Vec<PictureNote>`. `apply` refuses a note on a picture the
  round never showed, a place outside 0..1 or not finite, more than
  `MAX_PICTURE_NOTES` (32), or words over the label bound.
- The floats mean the step types derive `PartialEq` without `Eq`.

### 4.2 The viewer (`dpl-coldlight`, `patterns/pictures.rs`)

One pattern, "small first, full size on click" (the operator's answer on
the M5b questions, 2026-12-22: it becomes the shared pop-up pattern that
ViziWiz's captures use later):
- `PictureView` state: which picture is shown, its zoom and pan.
- `pictures(ui, &[Picture], &mut PictureView, &mut Vec<PictureNote>)`
  paints the picture fit to its rect, the thumbnail strip under it when
  there are several, the numbered pins, and the notes list with one text
  field and a remove button per note. `Picture` is a texture and its pixel
  size; loading is the host's.
- The view's math is pure and tested: fit, zoom about a point, screen to
  fraction and back.

### 4.3 The card (`dpl-dev-fold`)

- `card.rs` loads each picture with `image` into a texture once. A file
  that cannot be read shows its path and the reason in place of the
  picture, and the card still works.
- With pictures, the window opens at 1360×860 and splits: pictures on the
  left (about three fifths), the card on the right. The draft's notes go
  into the `Answer` and `Reject` it records; a note counts as a change, so
  **Approve as is** gives way to **Send**.
- `mcp.rs`: the `fold_ask` schema gains `pictures` (absolute paths). The
  server checks each is a file before it opens the window. `outcome` adds
  `notes: [{picture, n, x, y, text}]` to answered, approved-with-edits and
  declined.
- `view <image>…` (with `--window`, `--screenshot`) runs the viewer alone.

## 5. Wiring

| Step | Where |
|---|---|
| Round fields, checks, tests | `crates/grant/src/fold.rs` |
| The app's ask passes no pictures | `crates/app/src/drive.rs` |
| The viewer pattern and its math tests | `crates/coldlight/src/patterns/pictures.rs`, `patterns/mod.rs` |
| The card's split, notes into steps | `crates/coldlight/src/patterns/grant.rs`, `crates/devtools/fold/src/card.rs` |
| `pictures` in, `notes` out, `view` | `crates/devtools/fold/src/mcp.rs`, `main.rs`, `Cargo.toml` |
| Docs | `.ai/README.md` ("The approval card"), `AGENTS.md`, `docs/status.md` |

## 6. Proof

- Unit tests: the round refuses bad pictures and notes and keeps good
  ones; old round files still load; the view's math round-trips a place;
  `outcome` carries the notes; `fold_ask` refuses a missing file.
- Shots at real sizes, sequential: the card with the component-library
  reference (1360×860 and 1100×700), with two pinned notes, and `view`
  alone.
- A real round: the first use is M5b's proof shots, shown to the operator
  through the card.
- `cargo green`.

## 7. Risks

- A large picture as one texture: an 8K PNG is about 130 MB of RGBA. The
  card scales a picture down to at most 4096 px on its long side when it
  loads it (wgpu's usual texture limit is 8192).
- A click that was meant as a small drag: a pin needs a press and release
  within egui's click distance, so a pan never pins.

## 8. Evidence

(Filled at landing: tests, shots, gate, CI.)
