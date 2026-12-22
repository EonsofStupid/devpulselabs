# Move and organize: components on one pattern, data in `.userdata`

**R311 (2026-11-24/25), R316 (2026-11-30).** **Status:** M1 (#333), M2
(#339), M3 (#393), M4 (#394), M5a (the engine, 2026-12-22), M6 (#334), M7
and M8 (#356, §4.4) landed.
Since #386 (2026-12-16) the first start on a computer with no library brings
the old folders in by itself; the operator's library came into `library\`
that day. M5b follows.

This is the one work queue for the move. It does not restate design that
already has an owner: component layout is
[`components-ls4.md`](components-ls4.md) and
[`design-system.md`](../design/design-system.md) §4.7; storage layout is
[`portable-storage.md`](portable-storage.md) §4.1.

## 1. Context

R311 asks for one fully written plan, the move finished, boring and
predictable folder patterns, colocated code, errors surfaced by the move and
then fixed, and no compatibility or legacy code. It also expects the AI and
`.userdata` folders inside the library, and names the 2026-11-14 ruling
(`<library>/.usr/.ai/`, grouped per project) as the one to carry out.

## 2. Goal and non-goals

**Goal.**
- Every slide component lives in one folder named by its id, with the same
  file names, and is painted by the one renderer on real slides.
- Every byte the app stores lives inside the library, in `.userdata`, with
  what AI made or learned in `.userdata/.ai`, grouped per project (the
  operator's ruling of 2026-12-06, [`ai-folder.md`](ai-folder.md)).
- The old paths are deleted in the same PR that replaces them.

**Not in this plan:** new components, wider parameters and media slots, your
own templates (LS4d), loading contracts at runtime, accounts beyond "me".
Each is its own pass after this one.

## 3. Ground truth (read or run 2026-11-25)

| Fact | How it was checked |
|---|---|
| 28 components; 6 are painted from their contract (title, section, quote, stat, callout, media); 22 hand-paint in Rust and only in the gallery | counted from every `component.json` |
| A real slide's list or data content is not painted at all | `render/stack.rs`: a `Block::Data` is skipped; status known-broken #12 |
| Folder names did not match contract ids (`big_number` was `stat`), layouts and charts sat in two folders, and `lib.rs` and `elements/mod.rs` re-exported other modules' items | read; fixed in M1 |
| The contracts gate compared by file path, so a moved folder silently skipped the only-grows check | `crates/xtask/src/main.rs`; fixed in M1 |
| THE checkout still uses the old layout: `content\`, `assets\` and `.userdata\` at the repo root; there is no `library\` and no `roots.toml` | `ls` at `D:\projects\devpulselabs` |
| No `.ai`, `.usr` or `.aidata` folder exists anywhere | `ls`; the code reserves `<library>\.aidata` and creates it empty |
| AI data is written into `.userdata` today: `chat\accounts.db`, `chat\provider-profiles.db`, `chat\library\`, `profiles\provider-auth-*`, `analytics\`, `cache\imagine\` | `grep userdata_root()` across `crates/` |
| A project folder keeps its chat archive at `<project>\.devpulse\chat` | `crates/chat/projects/src/lib.rs` |
| The AI folder was `.usr/.ai` (ruling 2026-11-14, confirmed 2026-11-25) and is `.userdata/.ai` since the operator's ruling of 2026-12-06; `.aidata` was the storage plan's earlier name | requirements R303, R311; `ai-folder.md` |

**Assumed, not verified:** that nothing outside this repo reads
`.userdata\chat` or `.userdata\profiles`; the Linux lane for M1 (only the
hosted run proves it).

## 4. Design

### 4.1 Code: one component, one folder (M1, built)

```text
crates/slides/src/
  components/<id>/component.json   always: the contract
  components/<id>/mod.rs           always: the code
  components/<id>/paint.rs         only when it paints a body (lists, charts)
  components/<id>/state.rs         only when it is interactive
  chart/        what charts share
  render/       the one renderer, one job per file
```

A test fails the gate when a folder breaks the pattern. No file re-exports
another's items.

### 4.2 Code: a body painter per component (M2–M5)

The renderer keeps painting the text column from the contract's layout. A
contract's layout gains `body: { "slots": [...] }`: the slots its own
`paint.rs` draws. A layout with a body anchors its column to the top (a
contract rule), and the column takes at most a third of the room, shrinking
its words to fit there on a small stage. The rest goes to the painter
(`crates/slides/src/render/body.rs`, as built in M2):

```rust
pub struct Body<'a> {
    pub painter: &'a egui::Painter,
    pub rect: egui::Rect,         // the room under the column
    pub fluid: dpl_coldlight::Fluid,
    pub accent: egui::Color32,    // the card's colour
    pub slide: &'a dpl_doc::Slide, // resolved: blocks, props, variant
    pub now: f64,
    pub t0: f64,
}
/// One rect per item ("items/0", "items/1", …) for the editor.
pub type Paint = fn(&Body) -> Vec<(String, egui::Rect)>;
```

`Body::items(slot)` reads a list slot (through `Slide::items`), and
`Body::fit(room, needed)` is the one factor an item's contents shrink by
when its rect is smaller than they need, so nothing spills out of its box
on a small stage. Fields join `Body` only when a painter reads them (the
step for M5's reveals, a font when a painter needs one).

Each component's existing paint code moves into its `paint.rs` and reads
`Body` instead of its own struct. The paint is not rewritten, so the gallery
look is kept (LS4a's first attempt failed that bar). `registry::painter_of`
maps a component id to its painter. The component's struct, its `ui()` and
its `SlideTemplate` impl are deleted; its gallery card is
`registry::Card::of(contract)`, the contract's first example painted by the
renderer. `mod.rs` keeps only the doc comment, `pub mod paint;` and
`component_contract!`.

**The editor** (M2): every item a painter returns is its own tap target
(`editor.item/<slot>/<n>`, named by its first words). A tapped item opens
its tray: one field per text field the contract gives the list's items
(`editor.item-field/<field>`), saving as you type through
`Slide::set_item_words`.

**The same seven steps for every component:**
1. `component.json`: add `layout` (column slots, `anchor: top`, `body`),
   raise the minor version.
2. Create `paint.rs`; move the body of `ui()` into `paint(&Body)`.
3. Register it: `Card::of` in `demos()`, one line in `painter_of`.
4. Delete the struct, `demo()`, `ui()` and the `SlideTemplate` impl.
5. Tests: `every_body_paints_one_target_per_item` covers it (its example as
   a real slide, full size and as a miniature, one rect per item inside the
   stage and under the column's words), and
   `every_body_survives_a_tiny_stage` (a painter draws nothing for an item
   with no room; a negative row height once asked egui for a negative font
   size).
6. Shots of the gallery card and a real slide at 1440×900 and 1100×700,
   beside the before shot (`--author-layout <id>` opens a real slide).
7. `cargo green`.

### 4.3 Data: the library's final layout (M6–M8)

```text
<library>\
  library.json
  common\cache\  common\temp\          regenerable
  accounts\me\
    content\   assets\
    .userdata\                         app state: index.db, estate\,
                                       policies and settings, profiles\
                                       (browser and sign-in sessions),
                                       analytics\, composer state
      .ai\                             what AI made or learned (ai-folder.md)
        chat\accounts.db               M6: was .userdata\chat\accounts.db
        chat\provider-profiles.db      M6: was .userdata\chat\provider-profiles.db
        chat\library\roles\ rooms\     M6: was .userdata\chat\library
        projects\<project-id>\         M7: was <project>\.devpulse\chat
          chats\                       the journal of chats and drafts
          providers\codex\             that project's native Codex sessions
          writer.lock
          logs\  context\  media\      made by the pass that first writes them
```

- `dpl-roots` owns the path: `Layout.ai` and `dpl_roots::ai_root()`. No other
  crate joins a path under `.userdata` for AI data.
- **M6 keeps relative paths the same** (`chat/…`), so a caller changes only
  which root it asks for.
- **Existing data is carried once, when the library opens** (`ai_carry.rs`):
  each folder of an older AI home (`.usr\.ai\<name>`, then `.userdata\chat`)
  that is not yet in `.userdata\.ai` is copied and checked byte for byte.
  The source is only read and stays where it was. A failed copy removes
  what it made and the open reports it. Once carried, `.userdata\.ai` is the
  truth and is never copied over.
- **Stays in `.userdata` for now, each with its reason:**
  - `profiles\provider-auth-*`: browser sign-in sessions, shared with the
    browser engine's profiles; moving one risks a forced sign-in.
  - `analytics\`: the whole app's signal ledger, and the coach daemon finds
    it on its own through `USERDATA_ROOT`. It moves with M7's `logs\` if the
    operator wants the AI part split out.
  - `cache\imagine`: regenerable.
- **A project folder keeps only the link** (M7):
  `<project>\.devpulse\chat\project.json`, its identity marker. Every save
  still checks that marker at the project's path, so a replaced or missing
  project is refused exactly as before.
- **`dpl-chat-projects` takes the store as an argument**
  (`Project::create(store, workspace, label)`); the app passes
  `<account>\.userdata\.ai\projects`. The crate still discovers nothing itself.
- **A project whose chats are in another library** is refused in plain
  words ("The chats of '…' are not in this library") and nothing is made.
- **Chats an older build kept inside the project folder** are copied into
  the library once, on open, checked byte for byte; the project folder's
  copy is only read.
- **Stays on this computer, outside the library:** the project registry,
  trust grants and Codex profile homes (`%LOCALAPPDATA%\DevPULSE\chat`).
  Trust was ruled machine-local (AH1b), so a library carried to another
  computer does not carry permission to act there.

### 4.4 M8: the library registered once (amended 2026-12-08)

Asked 2026-12-08: the library should never be a question. It grows by
linking what is already on disk, nothing about it is hardcoded, connections
come back when they are available, and extending it never needs a new
build. Approved through the card unchanged (round
`question-1796775325960-60332`).

**Ground truth (read in the code 2026-12-08):**
- Bringing in the old folders is built: it copies, checks every file byte
  for byte, writes `library.json` last, and never deletes the source. Since
  `open-and-browse` (2026-12-16) it runs by itself at the first start on a
  computer with no library, with no question.
- Locations (ST5) let a drive, a share or any folder join the library in
  place. They are remembered and reconnect on their own when they come back,
  even on another drive letter. Extending a library needs no build.
- **Three gaps made a window ask** (M8 closed them):
  1. **A library was remembered only by a program folder** (`roots.toml`
     beside the exe), and none existed. The release exe asked, and so
     would any unzipped copy.
  2. **The dev run hardcoded the library:** `cargo xtask dev` passed
     `--content-root <checkout>\content`, so it opened as a "Test library".
     The drive MCP looked for the seam token at `<checkout>\.userdata` for
     the same reason.
  3. **The bring-in did not re-point locations.** A location is recorded
     relative to the library; after the move it would have pointed somewhere
     else (the operator's two themeforest folders would break).

**Design:**
1. **This computer remembers its libraries** (`portable-storage.md` §4.2):
   - `dpl-roots` `registry.rs` keeps `libraries.json` in the machine-local
     state folder (`machine::state_home()`):
     `{ "v": 1, "last": <id>, "libraries": [{ id, label, account, path }] }`,
     written through `.tmp` and a rename. It holds no secrets.
   - **Opening order:** a seam (`--content-root`/`CONTENT_ROOT`), then the
     program folder's `roots.toml`, then this computer's last library, then
     the first start (#386): old-layout folders beside the program are
     copied into its `library\`, or a new "My library" is made there. A page
     asks only when that fails.
   - A library opened from the list is treated as linked: it is looked for
     on other drive letters, and when it is away, the Disconnected page names
     it and offers Locate.
   - Every library that opens outside a seam is recorded and becomes the
     last. A failed write is said in the log and never stops the open. A
     seam never reads or writes the list.
   - Locate… in a program folder that opened its library from the list
     points the list at the folder it finds, so no `roots.toml` appears
     beside an exe that never had one. Everywhere else Locate… replaces the
     program folder's `roots.toml`, as before. The first start, and "Use a
     library on this machine" on the Disconnected page, write `roots.toml`
     as before; the library they open then goes on the list.
   - A copy that opened its library from the list can't move it ("Move it
     from the DevPULSE you set it up with"): a move rewrites the program
     folder's `roots.toml`, and that copy has none.
   - Every pilot profile without a seam sets a relative `LOCALAPPDATA`,
     which DevPULSE refuses as a state folder, so a drill never writes
     this computer's list.
2. **Nothing hardcodes the library:**
   - `cargo xtask dev` passes no library. The app opens the registered one,
     like the release exe; a drill's `--content-root` still wins.
   - The drive MCP asks `dpl-roots` which library a DevPULSE built at the
     checkout opens (`roots.toml`, then the list), and reads the seam token
     there, unless `DPL_SEAM_FILE` names it.
3. **The bring-in re-points locations:** `locations::rebase` runs in the
   copy after the byte check and before `library.json` is published, as the
   move between drives already does (`switch.rs`).
4. **The operator's move** (done 2026-12-16):
   - `cargo xtask move-library --dry-run <checkout>` lists every folder,
     file count and size; the copy itself runs only in the app;
   - since #386 the first start on a computer with no library copies the
     old folders beside the program into its `library\`, showing the copy,
     with no question; the dev run's first start brought the operator's
     library into `D:\projects\devpulselabs\library` that way;
   - the old tree is left untouched until the operator deletes it.
5. **The layout is corrected** to the AI home ruled on 2026-12-06
   (`ai-folder.md`): `accounts\me\.userdata\.ai\`, not `.usr\.ai` (§4.3).

**Not in M8:** `find_upward`, which finds the repo's `seeds/` by walking up
from the exe (ADR-014 law 5). Removing it needs the seeds shipped beside the
exe, a packaging change with its own plan; the patterns list it as
unscheduled.

**Known and left as it is:** the bring-in copies only `content`, `assets`
and `.userdata`. The checkout's `common\` (regenerable) stays behind. The
regenerable `cache\` and `temp\` inside `.userdata` move with it, and so
does `.userdata\chat` (an older AI home, already carried into
`.userdata\.ai`).

**Tests:**
- Opening order: a seam wins; `roots.toml` wins over the list; the list
  opens a library with no `roots.toml`.
- A listed library that is gone shows as disconnected, with its name.
- A seam never reads or writes the list; every other open records the
  library and makes it the last.
- Locate without a `roots.toml` points the list, not a new file.
- The bring-in re-points a location so it resolves to the same folder.
- The dev run passes no library unless asked.
- The drive finds the token through the list.

**Done when:**
- The release exe, double-clicked, opens the library with no question.
- A dev run opens the same library, not a "Test library".
- After the move, both locations still play.
- A location's drive unplugged and plugged back in reconnects.
- A fresh unzipped copy on this computer opens the same library.

## 5. Wiring: the queue

| # | Milestone (one PR each) | What moves | Deleted in the same PR |
|---|---|---|---|
| **M1** | Component folders (built) | 28 folders to `components/<id>/`; `infographics/{stage,tone_cycle}` to `chart/`; `document.rs` split into `render/`; callers in editor, deck, workbench and home name real modules; contracts gate follows `id`; the pattern test | `templates/`, `infographics/`, `document.rs`, every `pub use` in `dpl-slides` |
| **M2** | Lists (built) | `Body`, `layout.body`, `painter_of`, `Card`; agenda, features, timeline through the seven steps; the six LS4a components (title, media, quote, section, stat, callout) onto `Card`; list items selectable and editable in the editor; `--author-layout <id>` | nine structs and `ui()`s; `Density` |
| **M3** | Columns (built) | split and compare through the seven steps; a column (an object slot) is one part keyed by its slot, its own tap target and tray in the editor (`editor.column/<slot>`: words, lines, strength, colour); `Body::object`, `Body::axis`, `Body::wrap`; words wrap to their column | `SplitPanel`, `SplitSide`, `AccentSide`, `CompareVs`, `Contender`, their `ui()`s |
| **M4** | Charts (built) | seven charts through the seven steps (bar compare, line trend, probability bars, stack layers, gauge dial, radial progress, cost-meter face); every slot a body draws is a part (a list's items, else one per slot); the item tray edits every field kind (words, number, numbers, colour; "The slide's colour" takes a colour away); a number slot is a tap target with a slider tray (`editor.value/<slot>`); words a chart draws open a words-only tray; `chart/` stays shared; the show's slide ends above its toolbar | `BarCompare`, `LineTrend`, `ProbabilityBars`, `StackLayers`, `GaugeDial`, `RadialProgress`, `CostMeterFace` and their data structs and `ui()`s |
| **M5a** | Interactive: the engine (built) | `machine.rs` (`Machine`, `tap_as`, `read`), `registry::machine_of`, `Live` holds a component's machine state for the visit and offers it a tap after the pop-up and chains, before the beat (`Live::tap`, `Live::tap_on`); `Body::state`; `component.json` declares `machine: {on: [tap]}`, and the folder test holds `state.rs`, the declaration and `machine_of` together; the gallery card runs its own `Live`; `--tap` repeats; donut share, checklist and reveal through the seven steps plus `state.rs` | `DonutShare`, `Slice`, `Checklist`, `RevealList`, `RevealItem` and their `ui()`s |
| **M5b** | Interactive: the rest | choice, quiz, cost-meter, predict, drag-match, stats (a card flips to its detail), code (Copy holds "Copied": the engine gains a side effect for the clipboard) onto the engine, each with its `state.rs` | their structs and `ui()`s; the `SlideTemplate` trait and `contract::instantiate` once nothing implements it |
| **M6** | The AI home in the code (built; `.usr/.ai`, moved to `.userdata/.ai` on 2026-12-06) | `dpl-roots`: `Layout.ai` at `.usr/.ai`, `ai_root()`, the one-time carry; provider accounts, provider profiles and the role and room library write under it | `.aidata`, `aidata_root()`, the three AI paths under `userdata_root()` |
| **M7** | Chats per project (built) | chats and each project's provider sessions under the AI home's `projects\<id>\`; the project folder keeps only the link | the archive body under `<project>\.devpulse\chat` |
| **M8** | The library registered once (built, #356), then the operator's move (done at the first start, #386; §4.4) | this computer's `libraries.json`, read after `roots.toml`; the dev run and the drive MCP open the registered library; the bring-in re-points locations; then the dry run, and the first start's copy into this layout | the dev run's `--content-root <checkout>\content`; the drive's `<checkout>\.userdata\seam.json` |

Order: M1, then M2 to M5, then M6 to M8. M6 does not depend on M2 to M5 and
can go first if the operator wants the data folders before the components.

**Existing data.** Pre-release, so there is no fallback read of the old
place. M6's carry is the pattern: copy, verify, leave the source untouched.

## 6. Proof (every milestone)

- Unit tests named in its row, plus the folder-pattern test.
- `cargo green` locally before merge; `main`'s hosted run read after.
- M2 to M5: shots at 1440×900 and 1100×700 on a scratch library, before and
  after, and the LK and LS pilot scenarios re-run.
- M6 to M8: a scratch library before and after, listed file by file; the
  dry run's output on a copy of the operator's layout; a restart that finds
  every chat and sign-in.

## 7. Risks

- **A component looks worse after it moves.** The paint code is moved, not
  rewritten, and step 6 compares shots before merge.
- **The editor loses tap targets.** `paint` returns a rect per item; a test
  per component counts them.
- **Operator data.** M6 to M8 never delete; they run only on a tap; the
  drill seam keeps tests off the operator's library.
- **Sign-in homes move.** A provider that stores absolute paths in its home
  may need a fresh sign-in; M6 checks each one and says so.
- **Platform-only files.** `dpl-roots` has Windows and Linux branches; the
  hosted Linux lane is read after every merge.

## 8. Evidence

**M1** (2026-11-25, `feat/ls4m-components-structure`):
- `cargo check --workspace --all-targets`: no errors, no warnings.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo test -p dpl-slides`: 43 passed (42 before, plus the pattern test).
  The renderer's own tests moved with it unchanged, including
  `every_seed_renders_through_the_one_path`.
- Full `cargo green` passes on Windows. Its contracts phase reads "28 found,
  28 compared with origin/main — every one only grew", so all 28 moved
  contracts were still compared.

**M6** (2026-11-25, `feat/m6-usr-ai`):
- `cargo test -p dpl-roots`: 51 passed, including
  `ai_data_is_carried_once_into_usr_ai_and_the_source_is_untouched` and
  `a_library_without_old_ai_data_just_gets_the_folder`.
- Full `cargo green` passes on Windows.
- Real exe on a scratch library holding a copy of `.userdata\chat`
  (`target/drills/m6-usr-ai`): after one launch `.usr\.ai\chat` holds
  `accounts.db`, `provider-profiles.db` and their `-wal` files, and the
  source files hash the same as before the launch.

**M7** (2026-11-25, `feat/m7-chats-per-project`):
- `cargo test -p dpl-chat-projects`: 33 passed (31 before), including
  `chats_live_in_the_store_and_the_project_folder_keeps_only_the_link` and
  `chats_an_older_build_kept_in_the_project_folder_are_carried_once`.
- Clippy clean on the workspace; the `eguipilotai-devtools` build checks.
- Full `cargo green` passes on Windows. The real exe starts on a scratch
  library with the chat window open and creates `.usr.ai`.
- **Not proven:** a real signed-in chat saved through the window on the
  operator's own library. This computer has no project registry yet
  (`%LOCALAPPDATA%\DevPULSE\chat` does not exist), so no real project has
  ever been set up here.

**M2** (2026-11-30, `feat/m2-list-bodies`):
- **Shots.** 11 components as gallery card and real slide, at 1440×900
  and 1100×700, before and after (`target/drills/m2/`):
  - the six already-moved components: unchanged (0.0–0.4%, the Library's
    moving backdrop);
  - the lists' gallery cards: the same look (0.5–1.5%, the heading now set
    by the column);
  - the lists' real slides: rows painted where only the heading was, and
    fitting their rows on the editor's small stage.
- **Unit tests:**
  - `every_body_paints_one_target_per_item`;
  - `every_body_survives_a_tiny_stage` (fails without the painters'
    guards);
  - `every_body_has_a_painter_and_every_painter_a_body`;
  - the folder test (`paint.rs` exactly when there is a painter);
  - `a_body_names_what_the_component_paints`;
  - `a_list_items_words_change_in_place`.
- **Scenarios:**
  - `list-items` and `list-items-1100`: tap row 2, change its title, and
    the slide says it;
  - 20 slide and editor scenarios pass (LS2a and LK, Library, Studio,
    LS4a, LS3a, RL).
- **Full `cargo green` on Windows:** 1,514 passed, 0 failed; contracts:
  28 compared with `origin/main`, every one only grew.

**M8** (2026-12-08, `feat/m8-library-registered`):
- **Unit:** `dpl-roots` 60 tests, 6 of them new:
  - this computer's last library opens where no `roots.toml` says
    otherwise; without a list the program asks, and a `roots.toml` wins
    over the list;
  - a seam never reads or writes the list;
  - a listed library that is gone shows its name, and opens once back;
  - an unreadable list is said and never overwritten;
  - Locate… without a `roots.toml` points the list and makes no file, and
    that copy refuses a move;
  - the bring-in re-points a location to the same folder and only reads
    the source.
- **The page, headless:** Move it re-points a location (the location test
  added to `move_it_brings_the_folders_in_and_opens`; since #386 it is
  `the_first_start_brings_the_old_folders_in_and_opens`).
- **xtask:** the dev run passes no library unless asked, and its line names
  the registered library, or says the window will ask.
- **Real exe, scratch only** (`target/m8-proof/`, a scratch `LOCALAPPDATA`):
  - a portable copy whose `roots.toml` links a scratch library opened it
    and put it on the scratch list;
  - an unzipped copy with no `roots.toml` opened the same library
    ("M8 drill library · on library") and wrote nothing beside itself;
  - with the scratch drive's library moved away, the copy showed "Your
    library 'M8 drill library' isn't connected", its last place, Locate…;
    back, it opened;
  - a run with a seam left the list byte for byte.
- **The operator's move, dry run on THE checkout:** content 68 files
  (156,601,738 bytes), assets 13 (3,785,775), .userdata 293 (15,441,043):
  374 files, 175,828,556 bytes, into `D:\projects\devpulselabs\library`.
- **The two locations** (`video`, `audio`) are recorded at
  `D:\webwork\themeforest\{video,audio}`, which isn't on this computer
  today, so they are waiting before any move. The bring-in keeps them
  pointing there; they reconnect when the folders come back, or by
  Locate… on each.
- **Full `cargo green` on Windows:** 1,642 passed, 0 failed.

## Decisions for the operator

1. **Next** — answered (R316, 2026-11-30): the components, M2 to M5.
2. **Analytics and sign-in sessions** stay in `.userdata` (reasons in 4.3).
   Say if either should move under `.userdata\.ai` too.
