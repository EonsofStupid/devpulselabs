# egui 0.38: the family moves at once, with its design pass

**Status: asked 2026-12-15** ("get it done", answering the recommendation
that egui 0.38 be its own milestone). One milestone, one PR (R296), merged
on the local gate (R304). The PR waits its turn behind the R300 merge queue
(#379, then Merge 12, #209), and is rebased on top of them.

## 1. Context

- **#359** (Dependabot) moved `egui` to 0.38, but `eframe` and `egui-wgpu`
  only to 0.37, and failed on every lane. **#362** took its other 18
  updates and made Dependabot hold the egui family's minor versions for
  this milestone.
- **egui 0.37 was parked on 2026-11-09** (tag
  `parked/egui-0.37-migration`, `e430658`). It "compiles and passes the
  full gate, but egui 0.37 lays text rows out 1-2 px taller, which shifts
  cards and truncates labels". Kittest also panicked on missing glyphs
  (journal 2026-11-09). That migration was parked for "its own milestone
  with a design pass", and this is that milestone.

## 2. Goal and non-goals

**Goal.**
- **One version:** `egui`, `eframe`, `egui-wgpu`, `egui_extras` and
  `egui_kittest` all at 0.38.
- **The current API at every call site,** with no deprecated call left
  (the gate's Clippy denies warnings; no `#[allow]` or `#[expect]`).
- **Every screen looks and fits as it does on 0.36** at the real window
  sizes, or better.

**Non-goals.** New UI, restyling, and adopting 0.38's new widgets.

## 3. Ground truth (read 2026-12-15 on `main` `c6c0ed95`, egui 0.38.0's source)

- **Screenshots.** `egui::Event::Screenshot` is gone. A screenshot is
  `ViewportCommand::Screenshot(ScreenshotCallback)`, a one-shot
  `FnOnce(Arc<ColorImage>)`, or `Context::request_screenshot`
  (`context.rs:4593`, `data/screenshot_callback.rs`).
  - Our users are `dpl_shell::screenshot::frame` (the app, the first-launch
    pages, the fold card) and EguiPilotAI's capture: 2 event sites and 4
    command sites.
- **`Id::new`** is deprecated and is now just `Id::unique` with the same hash
  (`id.rs:102`), so renaming keeps every id: 83 calls in 22 files. Our own
  `PilotId::new` and `HubId::new` are untouched.
- **`WidgetType`** is now `egui::Role` (accesskit's), with renamed variants
  (`TextEdit` is `Role::TextInput`): 25 uses in EguiPilotAI.
- **Other renames:**
  - `ScrollArea`'s `State.offset` is private: `clamped_offset()` or
    `unclamped_offset()`;
  - `Ui::unique_id` and `UiBuilder::unique_id` are `scope_id`;
  - the panels' `show_*` calls are renamed;
  - the `WidgetAtom` types are renamed.
- **The first type-check on 0.38** (`--keep-going`): 5 errors and 22
  warnings, in `egui-pilot-ai` and `dpl-coldlight`. The crates that depend
  on those are not yet checked.
- **The emoji fonts are opt-in.** 0.36's defaults loaded `NotoEmoji-Regular`
  and `emoji-icon-font`; 0.38 loads them only with the
  `monochrome_emoji_fonts` feature (epaint `font_definitions.rs`). Without
  them, the first gate saw 25 chat-window kittests panic on "↗" (U+2197):
  "No glyph … Installed fonts: [Ubuntu-Light, egui-icons]". The app would
  have drawn an empty box for it, and for every such symbol. This is the
  "missing glyphs" panic the 0.37 attempt met.
- **`docs/design/design-system.md` §0.5** and the `egui-build` skill still
  describe egui 0.35's API.

## 4. Design

1. **The family moves in one commit:** the five crates at 0.38 in
   `Cargo.toml`, with `cargo update` for each. Dependabot keeps holding
   their minor versions, so the next minor is its own milestone too.
2. **A script does the mechanical renames,** so it runs again after the
   rebase onto Merge 12:
   - egui's `Id::new` becomes `Id::unique`;
   - `unique_id` becomes `scope_id`;
   - `WidgetType` becomes `Role`, through a variant table.

   Everything else the compiler names is fixed by hand at its call site.
3. **Screenshots through the callback.** `dpl_shell::screenshot::frame`
   keeps its contract: one call per frame, `Some(verdict)` when done, the
   300-frame timeout. On the target frame it requests a screenshot whose
   callback fills a shared slot, and on later frames it reads the slot.
   EguiPilotAI's capture does the same.
4. **The design pass** is decided by evidence:
   - **The shots:** every route the harness can reach, on `main` and on this
     branch, at 1280×800 and 1100×700, with a pixel diff of each pair.
   - **Kittest glyph panics:** each is fixed where it happens, with the font
     the test needs.
   - **A label that truncates, a card that moves or a bar that clips** is
     fixed by changing its size or layout, never by shrinking text below
     its token. Bars with fixed heights, such as the editor's `status_h`,
     are checked first.
   - **A visible change left as is** is shown to the operator before merging.
5. **Docs:**
   - `design-system.md` §0.5 and the `egui-build` skill are updated to
     0.38's facts;
   - the journal's "egui 0.37 held back" landmine is answered in `status.md`;
   - the parked tag is deleted when this lands.

## 5. Wiring

- `Cargo.toml` and `Cargo.lock`.
- `crates/shell/src/screenshot.rs`.
- The `egui-pilot-ai*` crates.
- `dpl-coldlight`.
- Every crate the compiler names.
- `docs/design/design-system.md` and `.ai/skills/egui-build/SKILL.md`.
- `docs/README.md` (this plan) and `docs/status.md`.

## 6. Proof

- **The gate:** `cargo green` on Windows, plus GitHub's three lanes and the
  forge's two.
- **The shots:** route-by-route before-and-after pairs at 1280×800 and
  1100×700, with the diff count of each, and every visible change named.
- **EguiPilotAI:** the scenarios that pass on `main` pass on this branch.

## 7. Risks

- **egui changes layout and text, not only its API.** The shots catch it,
  and the operator sees any change left visible.
- **`wgpu` moves with `egui-wgpu`.** A GPU or driver problem would show in
  the smoke phase and on the forge's software adapter.
- **The rebase onto Merge 12** touches the same files; the rename script
  runs again after it.

## 8. Evidence

- **The migration, 2026-12-15** (`feat/egui-038`, on `main` `325465f8`):
  - 83 `Id::new` calls renamed by script (`Id::unique`, the same hash);
    24 `WidgetType` uses became `Role`; 19 "Renamed to" deprecations were
    applied at the compiler's own spots; the rest were fixed by hand
    (screenshot callback, `IdSalt` atoms, `ColorImage::resolution`,
    `clamped_offset`, `align(LEFT_CENTER)`, the wheel's `source`).
  - `cargo clippy --workspace --all-targets -D warnings`: clean.
- **Fonts, found by the gate:**
  - The first gate's 25 chat-window kittests panicked on "↗": egui 0.38's
    emoji fonts are opt-in. With them on, 21 panicked on "●".
  - egui's own font system, probed with the app's fonts, has no glyph for
    → ← ● ◆ ◐ ↳ ✕ ✦ ✓ ─. Those drew as empty boxes on 0.36 as well.
  - The fix:
    - JetBrains Mono, already vendored, is the last fallback
      (`install_fonts`);
    - the board's ↳ ✕ ✦ buttons draw registry icons, with `idea-split` new;
    - Away is ◑;
    - the chat window's 23 test harnesses install the app's fonts.
  - The catalog test now steps until the catalog is there: egui lays a new
    area out a frame later (it appears on the third step, not the second).
- **The gate:** `cargo green` on Windows, with a private Postgres on port
  57491, so that no other checkout's gate could stop it. 1,724 passed,
  0 failed, 6 ignored, with the drift ratchet unchanged (242 → 242), the
  release build and smoke.
- **The design pass,** 12 routes × 1280×800 and 1100×700, before (0.36,
  `main` `c6c0ed95`) and after (0.38), one run at a time on fresh scratch
  libraries:
  - every pair differs: text rows are about 2–3 px taller, so stacked cards
    shift down (home: 5 cards, about 14 px in all; changed pixels 0.2–9%
    per route);
  - nothing truncates or clips on any route, except **one regression,
    fixed**: the WiredFRONT editor's comp-name field cut its hint to
    "name this co…". The field is now as wide as its hint at its font,
    never narrower than before; the re-shot shows the hint whole at both
    sizes;
  - Test Lab's tabs and the text fields have a little more padding;
  - the footer's build stamp, a tooltip and a hover-only scrollbar differ
    between runs, from the build and the mouse pointer, not egui;
  - the shots are kept in the session's scratch folder, not committed.
