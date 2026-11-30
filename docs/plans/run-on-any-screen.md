# RS: run a show on any screen, and a clean second copy

**Status:** PROPOSED 2026-11-29. Waits on the operator's approval.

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
  two-display case only. Settings has a properly grouped place, reached by a
  deep link, to change or reset it.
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
- moving other settings into Settings. Each group arrives in its own pass;
  this plan builds the page and its first group.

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
| The `Hub` trait already carries an optional per-hub method | `crates/hub/src/lib.rs:71-79` (`library_back`) |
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

- **Where the list comes from:** `dpl-engine-capture` gains `displays()`.
  - It returns every display the system reports: id, friendly name, position,
    size, scale, primary, and built-in.
  - It is read from xcap (`EnumDisplayMonitors` on Windows, XRandR on Linux,
    CoreGraphics on macOS).
  - A display shows up however it is connected (HDMI, DisplayPort, USB-C, or
    a wireless display the system extends to).
  - The existing `list_monitors()` folds into it: one list, not two.
- **How it is read:**
  - once when Run is pressed;
  - every 2 seconds while a show runs, so a display that disappears is
    noticed.
  - It is never read in the background when no show is starting or running.
- **Each display's identity** for remembering is its friendly name, size and
  position, not the system's id, which can change between plugs.

### 4.2 Run

The show always has its own window. The app's main window never goes full
screen; it stays where it is and holds the app, with the teleprompter on the
Present page. This replaces the separate presenter window and the places file
(one truth: both are deleted).

| Displays | What Run does |
|---|---|
| 1 | The show window opens full screen on it. The teleprompter is in the app window under it: the show's **Script** button (today's Cue) brings it forward, and **Back to the show** returns. |
| 2 | The ask (below), unless an answer is remembered. |
| 3 or more | The picker (below). |

- **The ask (two displays).** A modal over the app, touch-sized, with a
  tooltip on every control:
  - **Show on "<friendly name>" (1920 × 1080)**: the other display, the
    default button;
  - **Show here**: this display;
  - **Remember my answer** (a checkbox): for two displays only;
  - a line: *You can change this in Settings › Presenting*, a link that
    opens that group.
- **The picker (three or more).** The displays are drawn as tiles, laid out
  the way the system arranges them and sized in proportion. Each tile shows
  its name and size, and "This screen" marks the app's own display. Tap a
  tile, then **Show here**. Nothing is remembered for three or more (R314).
- **While the show runs:**
  - **Swap** moves the show window to the other display, when there are two.
  - **If the show's display disappears**, the show comes back full screen to
    the app's display, never lost off screen, with a quiet note on the
    teleprompter: "The other screen went away — the show is here now."
  - **Leaving the show** closes its window and returns to the Present page.
- **Placing the window:**
  - It opens at the chosen display's position, then goes full screen. On
    Windows, borderless full screen fills the display the window is on.
  - Positions are converted from the system's pixels to egui points with that
    display's own scale, so mixed scales (a 4K laptop and a 1080p TV) land
    right.

### 4.3 Remembering, and Settings

- **What is remembered:**
  - the two-display answer ("the other display" or "this display");
  - the identity of the pair it was given for.
- **Where:** in `.userdata/present.json`, per machine (R289). A different
  pair of displays is asked again.
- **The Settings page.** It is the shell's, opened from a gear at the top
  right, with groups down its left side.
  - **Each hub contributes its own group** through a new optional
    `Hub::settings(&mut self, ui)`, the same pattern as `library_back`. So a
    group's controls and storage stay in the hub that owns them, and the
    shell only hosts them.
  - **Presenting is the first group:**
    - When two screens are connected: **Ask each time** · **Show on the other
      screen** · **Show on this screen**;
    - **Forget my answer**;
    - a live list of the displays the system reports right now, with
      **Identify**, which shows each display's number on it for 3 seconds.
  - **The deep link** is `NavigateRequest` to the Settings route with the
    group named.
  - **Later groups** (library, look, AI) move in one pass each, and their old
    places become links to them.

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
| Esc | leave ink; a second Esc asks to leave the show |
| **Left click** on the stage | forward |
| **Right click** on the stage | back |
| **Touch** (a tap on the touchscreen) | forward; the left edge goes back; swipes; a long press opens the navigator (R288, unchanged) |

- **One map serves both windows.** The deck's key list is one table, read
  once. The show window and the app window (the teleprompter) both feed it,
  so the keys work whichever window has focus.
- **Touch and mouse are told apart** by the frame's touch events. Only a
  mouse gets "left anywhere forward, right back"; touch keeps R288's left
  edge.
- **The navigator** stays on long press and G. A right click no longer opens
  it.

### 4.5 The lesson crash (RS1)

- Lesson rows are identified by the lesson's folder id, not its title.
- The 10 scenarios that point at a title are updated to the id.
- A unit test makes two lessons with one title and builds the page.

### 4.6 A clean second copy (RS2)

| Shared resource | What the second copy does |
|---|---|
| Estate (locked) | Opens a temporary estate of its own, so everything works but nothing is kept, and shows a quiet bar: "Another DevPULSE window has this library open. This window won't remember its place." |
| Seam port 7341 | Binds a free port, and the status shows which one. 7341 stays the first copy's. |
| Index | Every write takes a lock shared between processes, in the same style as the chat projects' leases (`crates/chat/projects/src/disk.rs`). An index another copy is using is never quarantined: a busy or locked error waits and retries, briefly. |
| AI stores (`accounts.db`, `provider-profiles.db`) | The same lock. |
| Capture shortcuts | One copy owns them, decided by a lock file. The other says: "Snip shortcuts are active in the other window." |
| Signal ledger | Segment files carry the copy's id, so two copies never write the same file. |

### 4.7 The Providers list (RS2)

- **Order:** signed in first, then installed, then the rest under **More AIs
  (N)**, folded.
- **Scrolling:** the list scrolls, with its height capped at the space above
  the status bar, so it never leaves the window.

## 5. Wiring

- **RS1:**
  - `crates/engine-capture`: `displays()`, which replaces `list_monitors()`;
    every caller is moved;
  - `crates/deck`:
    - the one input table;
    - input fed in from outside, for the app window;
    - the mouse and touch split;
    - ink on P;
  - `crates/hubs/present`:
    - the show window;
    - the ask and the picker;
    - display watching;
    - the teleprompter on the Present page;
    - `present.json`;
    - deletion of the presenter viewport and the places file;
  - `crates/hub`: `Hub::settings`;
  - `crates/shell`: the Settings page, the gear and the route;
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
  - `crates/shell` (Providers list).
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
  - two (the ask, Remember, the Settings link);
  - three (the picker);
  - keys from the app window move the show;
  - a right click goes back.
  - The show window is an immediate viewport, so it can be captured.
- **Real runs, at real window sizes:**
  - on this laptop alone;
  - with a second display, if one is attached here;
  - two copies on one scratch library (RS2), both logs clean.
- **Owed on the operator's own setup:** Run on the 75" with the laptop beside
  it: the ask, Remember, Swap, unplugging mid-show, the keys from the laptop,
  and both clicks.

## 7. Risks

- **Full screen on another display.** egui places by position and winit's
  borderless full screen fills the current display. A wrong-scale position
  could land on the wrong display; §4.2's conversion and a test pin it.
- **Wireless displays** can appear a few seconds after connecting; the ask
  reads the list when Run is pressed. If one is missed, Settings shows the
  live list, and Run again sees it.
- **Mixed DPI between the two windows**; proven by the real-run drill.
- **Linux and macOS:** `displays()` is cross-platform through xcap. The
  hosted Linux lane proves it compiles and the unit tests; the platform-only
  care in CLAUDE.md applies.
- **Moving the teleprompter into the app window** changes R288's "script on
  laptop" from its own window to the app's window on the laptop. That is the
  same place, one window fewer. Named here so the operator can refuse it.

## 8. Evidence

(Filled as each milestone lands.)
