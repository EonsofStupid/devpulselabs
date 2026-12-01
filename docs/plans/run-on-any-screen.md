# RS: run a show on any screen, and a clean second copy

**Status:** APPROVED 2026-11-29 (R314): "Approve RS1 then RS2". The
teleprompter stays a separate window ("Keep a separate window"). There is no
new Settings page: the remembered answer lives on the Present page ("just
focus on the existing work and there is no need to overcomplicate this").

Two milestones, one PR each, merged on the local gate (R304):

- **RS1, run on any screen:** the app knows the displays the system has, asks
  where to show, and keeps itself on the main display. The keys and clicks
  work as R314 asks. The lesson crash is fixed, since it sits in Run's path.
- **RS2, a clean second copy, and the Providers list:** a second launch runs
  cleanly and says what it is, and the Providers list fits the window.

**Moments are not in this plan.** These are: a tap plays a moment, which then
opens into a modal to drill into; cues on the stage; drag and drop while the
show runs. They get their own plan next. Its rulings are already recorded:
cues advance with left and right clicks, and keys assigned to events come
later, with a separate OBS module (R314).

## 1. Context

R314 (2026-11-29) is the operator's description of the show, and its
rulings:

- **Displays come from the system.** Nothing is hardcoded, neither a "big
  screen" nor a connection type. A second display may be HDMI or wireless;
  the app goes by the system's hardware.
- **One display:** the show works on the default display, and the script is
  available for the teleprompter.
- **Two displays:** the app asks whether to launch the show on the second
  screen, and the app itself stays on the main display.
- **More than two:** the app shows a way to pick a display, then launches.
- **Remembering:** the ask has a checkbox to remember the answer, for the
  two-display case only, and a link to where it is changed or reset (the
  Present page, ruled at approval; no Settings page).
- **Keys:** W, A, S and D parallel the arrow keys.
- **Clicks:** a left click moves the active slide forward, a right click back.
- **A second launch** may run a second copy, provided it runs cleanly. This
  replaces R221.

R288's Run rulings stand:
- "Slides on 75", script on laptop", with one tap to swap the screens;
- "Tap anywhere + presenter drives": the left edge goes back, swipes work both
  ways, a long press opens the navigator, and the laptop has Next/Back.

What the code does today (verified 2026-11-29; §3 has the lines):

- **Displays are not detected at all.** Run puts the main window into full
  screen wherever it already is. The presenter opens as a 560×720 window
  beside it. Window places are remembered only after the operator has dragged
  them once and closed the show.
- **The presenter window reads no keys.** With the slides on the 75" and the
  laptop's window focused, the arrow keys do nothing.
- **W, S and D are unbound, and A toggles ink.**
- **Clicks:** a left click goes back on the left 15% of the stage and forward
  elsewhere. A right click opens the navigator.
- **A second copy collides on four shared resources, silently:**
  - the estate is locked, so it opens on the default page and remembers
    nothing;
  - port 7341 is taken;
  - both copies install the capture-shortcut hook;
  - both write the index with no coordination, and an unexpected error
    renames the live index to `.db.corrupt`.
  These were reproduced with two copies of the release exe on a scratch
  library: `FjallError: Locked` and `os error 10048 port=7341`.
- **The Providers list** (since #329) holds the whole AI catalog, about 40
  rows. It grows upward past the window's top and cannot scroll, so the AIs
  this computer has are off screen. Shot: the probe run
  `run-93808-18ecb36d8b6381f0`.
- **Lesson rows are identified by their title**, so two lessons with one
  title crash the debug app (`duplicate EguiPilotAI id`).

## 2. Goal and non-goals

**Goal (RS1).** The operator presses Run, and:
- with one display, the show fills it, and the script is one tap away;
- with two, a clear one-tap question puts the show on the other display,
  while the app, with the teleprompter, stays on the main one;
- with more, the operator picks the display from a picture of how the
  displays are arranged.

While the show runs:
- the keys work from either window;
- W, A, S and D match the arrow keys;
- a left click goes forward and a right click goes back.

**Goal (RS2).** A second copy:
- opens on the same library;
- says plainly that it is a second window;
- has its own memory and AI connection port;
- shares the index safely;
- leaves the capture shortcuts to the first copy.

The Providers list shows this computer's AIs first, and scrolls inside the
window.

**Non-goals:**
- moments, stage cues, and drag and drop on the live stage (the next plan);
- keys assigned to events, and OBS (later, R314);
- the export player (EX);
- a Settings page (ruled 2026-11-29: not needed).

## 3. Ground truth (read 2026-11-29 on `1b417d6`)

| Fact | Where |
|---|---|
| Run takes the main window full screen; the presenter is its own viewport | `crates/hubs/present/src/lib.rs:492-512`, `:553-584`, `:711-746` |
| Window places remembered per machine in a places file | `crates/hubs/present/src/lib.rs:505`, `:514-526` |
| Deck key map: ←/PgUp back, →/PgDn/Space next, ↑/↓ slides, G, H, A = ink | `crates/deck/src/lib.rs:252-262`, polled at `:280-296` |
| Tap zones: left 15% back; right click and long press open the navigator | `crates/deck/src/lib.rs:33-46`, `:338-395` |
| The presenter reads no keys | `crates/hubs/present/src/lib.rs` (no `key_pressed`) |
| The display list exists only for capture, without positions | `crates/engine-capture/src/lib.rs:590-628` |
| xcap 0.9.8 (already a dependency) gives each display's position, size, scale, friendly name, and whether it is primary or built in | `xcap-0.9.8/src/monitor.rs:21-84` |
| Hubs may depend on engines; a hub never depends on another hub | `docs/design/architecture.md` §1 |
| The shell navigates on `ShellEvent::NavigateRequest` (deep links) | `crates/fabric/src/lib.rs:59` |
| There is no Settings page; settings sit in the status bar (look, library, Providers) | `crates/shell/src/lib.rs` |
| Estate open failure: a warning and `None`; it opens on the default page | `crates/app/src/main.rs:1203-1226`, `:1452-1460` |
| The seam binds a fixed port 7341, and gives up on failure | `crates/app/src/main.rs:424-434`, `crates/seam/src/lib.rs:995-999` |
| Index: no lock between processes; it quarantines on an unexpected error | `crates/index/src/lib.rs:81-104`, `:166-177` |
| The global capture-shortcut hook | `crates/engine-steps/src/lib.rs:271-328`, `crates/viziwiz/src/lib.rs:1154-1167` |
| The Providers popup: an `Area` pivoted at its bottom, with no scroll | `crates/shell/src/lib.rs:161-204`, `crates/shell/src/providers.rs:93-117` |
| Lesson rows keyed by title | `crates/hubs/workbench/src/lessons.rs:582-590`; 10 scenarios use the title id |

## 4. Design

### 4.1 Displays, from the system

- **Where the list comes from:** `dpl-engine-capture`'s one display list,
  `list_monitors()`, gains each display's position, friendly name and
  built-in flag (built: one list, not a second function beside it).
  - It returns every display the system reports, in the system's order, and
    never drops one whose field fails to read (a gap would shift every index
    after it).
  - It is read from xcap (`EnumDisplayMonitors` on Windows, XRandR on Linux,
    CoreGraphics on macOS).
  - A display shows up however it is connected (HDMI, DisplayPort, USB-C, or
    a wireless display the system extends to).
- **How it is read:**
  - once when Run is pressed;
  - every 2 seconds while a show runs, so a display that disappears is
    noticed.
  - It is never read in the background when no show is starting or running.
- **Each display's identity** for remembering is its friendly name and size,
  not the system's id, which can change between plugs, nor its position,
  which changes when the displays are rearranged.

### 4.2 Run

The show always has its own window. The app's main window never goes full
screen; it stays where it is. The teleprompter stays its own window, as today
(ruled 2026-11-29). The places file is deleted (one truth): where the show
goes is decided by the displays, and the teleprompter opens beside the app.

| Displays | What Run does |
|---|---|
| 1 | The show window opens full screen on it. The teleprompter does not open over the show; the show's **Cue** button opens it, as today. |
| 2 | The ask (below), unless an answer is remembered. The teleprompter opens at once on the app's display. |
| 3 or more | The picker (below). |

- **The ask (two displays).** A modal over the app, touch-sized, with a
  tooltip on every control:
  - **Show on "<friendly name>" (1920 × 1080)**: the other display, the
    default button;
  - **Show here**: this display;
  - **Remember my answer** (a checkbox): for two displays only;
  - a line: *You can change this on the Present page*, a link that opens
    it.
- **The picker (three or more).** The displays are drawn as tiles, laid out
  the way the system arranges them and sized in proportion. Each tile shows
  its name and size, and "This screen" marks the app's own display. Tap a
  tile, then **Show here**. Nothing is remembered for three or more (R314).
- **While the show runs:**
  - **Swap** moves the show window to the other display, when there are two.
  - **If the show's display disappears**, the show comes back full screen to
    the app's display, never lost off screen, with a quiet note on the
    teleprompter: "The other screen went away — the show is here now."
  - **Leaving the show** closes its window and the teleprompter's.
- **Placing the window (as built):** egui-winit 0.36 puts a window full
  screen on a display by its index (`ViewportBuilder::with_monitor`, and
  `ViewportCommand::SetMonitor` when the index changes). winit and xcap both
  number displays in `EnumDisplayMonitors` order on Windows, so the list's
  index is the window's display. No position is converted, so mixed scales
  (a 4K laptop and a 1080p TV) cannot misplace it; Swap and a display going
  away are one index change.
- **Every frame, whatever the route.** The app draws only the active hub, so
  a new optional `Hub::windows(ctx)` (the `library_back` pattern) runs every
  hub's own windows each frame. The Present hub drains Run asks, asks its
  question, watches the displays, and draws the show and the teleprompter
  there, so the show keeps running while the operator works elsewhere.

### 4.3 Remembering

- **What is remembered:**
  - the two-display answer ("the other display" or "this display");
  - the identity of the pair it was given for.
- **Where:** in `.userdata/present.json`, per machine (R289). A different
  pair of displays is asked again.
- **Where it is changed (no Settings page, ruled 2026-11-29):** the Present
  page, above the shows, has one quiet line:
  - "With two screens: Run asks where to show it";
  - or "With two screens: Run always shows on <name>", with **Ask each time**
    to forget it. Remembering again is the next ask's checkbox.
  - The ask's link opens this page.

### 4.4 Keys and clicks: one map, both windows

| Input | Does |
|---|---|
| → · D · PgDn · Space | next beat |
| ← · A · PgUp | previous beat |
| ↓ · S | next slide |
| ↑ · W | previous slide |
| G | navigator |
| H | hide or show the show's controls |
| **P** | ink on or off (moved from A, which is now "back") |
| Esc | leave ink; else close the navigator |
| **Left click** on the stage | forward; on the left edge's "‹" zone, back (as built, see below) |
| **Right click** on the stage | back, anywhere |
| **Touch** (a tap on the touchscreen) | forward; the left edge goes back; swipes; a long press opens the navigator (R288, unchanged) |

- **One map serves both windows.** The deck's keys are one table
  (`dpl_deck::KEYS`, read by `pressed_keys`). The show's window and the
  teleprompter's both feed it, so the keys work whichever window has focus.
  A key held with Ctrl, Alt or the command key is never a show key.
- **The teleprompter is a remote, not a form:** no button there keeps the
  keyboard's focus, so Space never presses a focused Next a second time.
- **Mouse and touch share the left edge (as built).** The left edge shows a
  "‹" back arrow; a left click there going forward would contradict what is
  on screen, so a left click there goes back, as a tap does. Everywhere else
  a left click goes forward, and a right click goes back anywhere.
- **The navigator** stays on long press and G. A right click no longer opens
  it.

### 4.5 The lesson crash (RS1)

- Lesson rows are identified by the lesson's folder id, not its title.
- Lesson ids are random, so the 10 scenarios that pointed at a title now
  find the row by its role and visible name (`role = "button"`,
  `name = "<title>"`).
- A unit test makes two lessons with one title and builds the page.

### 4.6 A clean second copy (RS2)

| Shared resource | What the second copy does (as built) |
|---|---|
| Estate (locked) | `Estate::open` now says why it failed (`OpenError::InUse` for fjall's `Locked`). The second copy opens an estate of its own in the system temp folder (not kept), and the library banner says: "Another DevPULSE window has this library open. This one works fully, but won't remember where you were, and the Snip shortcuts stay with the other window." A library reconnect keeps that state. |
| Seam port 7341 | Binds a free port, and logs which one; 7341 stays the first copy's, so an AI using the usual port reaches the first window. The shell shows no seam port, so nothing on screen changes. |
| Index | Every operation takes the database's turn (`dpl_roots::turn`): an exclusive lock on `index.db.lock`, waited for up to 3 s, then "busy". A busy index is never set aside as `.corrupt`. |
| AI stores (`accounts.db`, `provider-profiles.db`) | The same turn, taken in their `connect`. |
| Capture shortcuts | Every window installs the hook (Steps recording needs the clicks), but the chords belong to the first window to claim `devpulselabs-shortcuts.lock` in the system temp folder. When it closes, the next chord pressed in another window claims them. |
| Signal ledger | Each segment is claimed with `create_new`, so a name another writer took moves on to the next number; the naming readers expect is kept. |

### 4.6b Windows and ARM Linux (R315, RS2)

- **A `green-linux-arm` lane:** `cargo green` on the hosted
  `ubuntu-24.04-arm` runner, the same steps as `green-linux`, on every PR and
  every `main` commit. Merges still go on the local gate (R304); a red ARM
  lane is the next work.
- **The show finds its display on Linux.** On Windows, winit and xcap both
  number displays in `EnumDisplayMonitors` order. On Linux they do not: xcap
  lists `RRGetMonitors`, winit lists CRTCs (`GetScreenResources`), or Wayland
  outputs.
  - So after the show window opens, the app reads where it landed: the
    display's size from the window's `monitor_size` and scale, and its
    position when the system reports one.
  - If that is not the chosen display, it steps to the next winit index, and
    so on through every display, then keeps the best match.
  - On Windows the first index is right, so nothing moves.
  - Two identical displays with no position reported (Wayland) cannot be
    told apart; the app keeps the first match.
- **Locks between copies** use the standard library's file locks
  (`File::try_lock`), which behave the same on Windows and Linux.

### 4.7 The Providers list (RS2)

- **Order:** signed in, signing in, signed out, unavailable; then every AI
  not installed here under **More AIs (N)**, folded. Catalog order within
  each.
- **Scrolling:** the list scrolls, its height capped at the room above the
  status bar. An `Area`'s content only gets last frame's size, so the list
  uses `min_scrolled_height`, or it would clamp and never grow (found by a
  scenario: the fold was clipped).

## 5. Wiring

- **RS1:**
  - `crates/engine-capture`: `list_monitors()` gains position, friendly
    name and built-in, and keeps every display in order;
  - `crates/hub`: the optional `Hub::windows(ctx)`; `crates/shell` calls it
    for every hub each frame;
  - `crates/deck`:
    - the one key table (`KEYS`, `pressed_keys`), WASD, Esc;
    - a right click goes back;
    - ink on P;
  - `crates/hubs/present`:
    - the show window;
    - the ask and the picker;
    - display watching (`screens.rs`, pure and unit-tested);
    - the teleprompter keyed from its window too;
    - `present.json` and its line on the Present page;
    - deletion of the places file;
  - `crates/app/src/main.rs`: the harness flag `--displays`;
  - `crates/hubs/workbench/src/lessons.rs`: ids;
  - the scenarios;
  - `docs/requirements.md` (R314);
  - `docs/status.md`.
- **RS2:**
  - `crates/app/src/main.rs` (estate fallback, notice);
  - `crates/seam` (free port);
  - `crates/index` and the AI stores (lock, no quarantine while busy);
  - `crates/engine-steps` or `crates/viziwiz` (shortcut ownership);
  - `crates/ledger` (segment names);
  - `crates/shell` (Providers list);
  - `.github/workflows/green.yml` (the `green-linux-arm` lane, R315);
  - `crates/hubs/present` (the show finds its display on Linux, R315).
- **`docs/design/architecture.md`:**
  - `dpl-hub-present → dpl-engine-capture` is a hub-to-engine edge, which is
    allowed;
  - no new crate.

## 6. Proof

- **Unit tests:**
  - the input table (every row above, mouse against touch);
  - the display choice (1, 2, 3 displays; remembered and not; a different
    pair asks again);
  - points-from-pixels with mixed scales;
  - a display disappearing mid-show brings the show home;
  - two lessons with one title;
  - RS2: the index lock between two processes, a second estate, a second
    seam port.
- **Scenarios (EguiPilotAI)**, with the display list injected through a
  harness flag, because the hosted lanes have one display:
  - one display;
  - two (the ask, Remember, the link to the Present page);
  - three (the picker);
  - keys from the teleprompter's window move the show;
  - a right click goes back.
  - **As found:** eframe 0.35 delivers no screenshot for any child viewport,
    immediate or deferred, so the show's and the teleprompter's windows are
    proven through their nodes, and the photos are of the app's window.
- **Real runs, at real window sizes:**
  - on this laptop alone;
  - with a second display, if one is attached here;
  - two copies on one scratch library (RS2), both logs clean.
- **Owed on the operator's own setup:** Run on the 75" with the laptop beside
  it: the ask, Remember, Swap, unplugging mid-show, the keys from the laptop,
  and both clicks.

## 7. Risks

- **Full screen on another display.** Placed by index (§4.2), not by
  position. The index matches on Windows (both walk `EnumDisplayMonitors`);
  on Linux and macOS, winit's and xcap's orders are not proven to match, and
  the operator's own check is on Windows.
- **Wireless displays** can appear a few seconds after connecting; the ask
  reads the list when Run is pressed. If one is missed, pressing Run again
  sees it.
- **Mixed DPI between the two windows**; proven by the real-run drill.
- **Linux and macOS:** `list_monitors()` is cross-platform through xcap. The
  hosted Linux lane proves it compiles and the unit tests; the platform-only
  care in CLAUDE.md applies.

## 8. Evidence

**RS1 (2026-11-29, `feat/present-big-screen`):**
- **`cargo green`:** 1,500 passed, 0 failed, 6 skipped by design; the
  release exe built, and the smoke test passed.
- **Unit tests:**
  - `dpl-deck`: `wasd_walks_exactly_like_the_arrows`, plus the existing key
    and ink tests on P;
  - `dpl-hub-present`: one, two and three displays, the answer, a lost
    display, Swap;
  - `screens.rs`: parsing, the app's display, the remembered answer per pair
    and machine, and following a display;
  - `dpl-hub-workbench`: `two_lessons_with_one_title_keep_their_own_keys`.
- **Scenarios (EguiPilotAI, fresh scratch libraries, documented order),
  19 of 19 pass:**
  - **New:** `rs-two-screens` (the ask, Remember, the show's own window, an
    arrow pressed on the script's window moving the show, a right click
    going back, Stop, Ask each time) and `rs-three-screens` (the picker).
  - **Run a lesson:** `rl-make`, `rl-run`, `rl-run-1100`.
  - **Lessons:** `lessons-author`, `lessons-page`, `lessons-page-1100`,
    `lessons-edit`, `lessons-update`, `layout-make`, `lessons-layout`,
    `lessons-layout-1100`. The `lessons-layout` pair crashed before this
    milestone.
  - **Episodes:** `episodes-clone`, `episodes-edit`, `episodes-lessons`.
- **Not proven here (RS1):** this laptop reports one display (`\\.\DISPLAY5`,
  2560 × 1440), and a real Run takes its whole screen. The real-display check
  is owed on the operator's setup (§6).

**RS2 (2026-11-30, `feat/rs2-clean-second-copy`):**
- **Two copies of the release exe on one scratch library:** the second
  logged no warning and no error. It kept its own estate
  (`devpulselabs-second-window/estate-40684`), and its seam took port 5391
  while 7341 stayed with the first. Its window showed the banner, and the
  first copy kept running.
- **Unit tests:**
  - `a_second_opener_hears_in_use` (estate);
  - `a_taken_port_falls_back_to_a_free_one` (seam);
  - `one_window_at_a_time` (`dpl_roots::turn`);
  - `another_windows_turn_is_busy_never_corrupt` (index);
  - `the_chords_belong_to_one_window_at_a_time` (steps);
  - `two_writers_never_share_a_segment` (ledger);
  - `the_roster_shows_this_computers_ais_first` (shell);
  - `a_window_knows_which_display_it_landed_on` and
    `the_show_finds_its_display_by_looking` (R315).
- **Scenarios:** `providers-modal` passes, with the fold visible. It had
  failed since #329, and moved to a chat-free setup. `rs-two-screens`,
  `rs-three-screens`, `rl-make`, `rl-run` (+1100) still pass.
- **ARM:** the `green-linux-arm` lane's first run is on this PR.
