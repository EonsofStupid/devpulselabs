# Portable, linked storage — the plan (ST)

**Status: APPROVED 2026-10-25** (the operator's answers, Claude Code session):
- Q1 "Everything, as one folder";
- Q2 "Local profiles";
- Q3 "AI vs app state";
- Q4 "Disconnected screen";
- **Q5 "Both"** — Locations (link folders in place) AND a clean move of the
  whole library to a bigger drive (§4.2: "Move it to a drive or folder"
  covers drive → drive too, copy → verify → label, never delete);
- Q6 "Link first, accounts last" — ST1 → ST2 → ST5 → ST3 → ST4.

**Amended 2026-10-26, after ST1 (#297):** with no parent walk and no
adoption of unmarked folders, the operator's exe no longer reached today's
folders. The operator ruled "Move them next", and, on where (R291):

> stored inside the project properly what part of portable? you let the
> person decide

then "Approve" for ST1b (§4.7). The order is now ST1 (done, #297) →
**ST1b** → ST2 → ST5 → ST3 → ST4 (accounts and the `.aidata` split).

**ST2 approved 2026-10-27** (§4e), as two PRs, ST2a then ST2b:
- Q-ST2-1, a new drive letter mid-session: "Save, then Restart now";
- Q-ST2-2, the heartbeat: "Only when something saves". Nothing runs while
  connected; an unplug is noticed at the next save or failed read under the
  root;
- Q-ST2-3, a temporary `subst` drive letter for ST2b's proof: "Yes, use
  subst".

**ST5 approved 2026-10-27** (§4f), as two PRs, ST5a then ST5b:
- Q-ST5-1, recognising a location on another drive letter: "By its files,
  write nothing". A sample of its file names and sizes is noted when it is
  added; nothing is ever written onto the drive, and the app asks when it is
  unsure;
- Q-ST5-2: "Use location links". A slide points at a file inside a
  location, and there are no per-file symlinks. This supersedes
  the 2026-10-12 one-truth plan's §4.3 (in git history)'s "Per-file links are real symlinks"; existing
  symlinks keep working;
- Q-ST5-3, an offline linked video during Run: "The poster, no label". The
  audience sees the cached still, and the note shows only on the presenter
  screen and while authoring.

**ST5a′ asked 2026-10-28** (§4f): locations stay aware while the app runs
and across restarts, on Linux (ARM too), Windows and macOS. Landed (#304).

**ST5b ruled 2026-10-29** (§4f B1–B5). Landed (#309):
- Q-ST5b-1, the pinned packs' files: "Put everything on the shelf";
- Q-ST5b-2, import by reference: "The whole folder".

**ST5c approved 2026-12-10** (§4h): a location follows its folder.
- Q-ST5c-1, where the drive and folder identity calls live: "New crate
  dpl-volume (Recommended)";
- Q-ST5c-2, the two `themeforest` locations: the operator's answer was that
  a linked folder must be re-pointable in the app, and follow by itself when
  its USB drive comes back on another letter. Every row gets Change folder….

**ST3 ruled 2026-10-31** (§4g):
- Q-ST3-1, where "Move my library…" lives: "A Library cell in the status
  bar";
- Q-ST3-2, when the copy runs: "Restart, copy, then open".

The question named the old copy as "kept, renamed and never deleted".

**§5b signed off, all four:** `roots.toml` beside the exe; the marker check
on each drive while disconnected; `library.json` written into a linked
library; and removing the parent walk, the CWD lookup and the OS temp use.
With it, the operator defined the word (R289, 2026-10-25):

> portable means just self-reliant while being able to attune to that space
> with the understanding it will likely be opened on different machines

The design rule that follows:
- **self-reliant:** the program folder plus its library carry everything
  they need — no install, no registry, no machine-wide state;
- **attunes:** on each machine it adapts — finds its library on whatever
  drive letter it got, picks up that machine's screens, notices the
  depot's tools — without writing anything machine-specific into the
  library.

Ruled 2026-10-24 (LS4 round 2): "Plan it now, build after LS4a". It is its
own program because it changes where every document lives.

The operator's words (R287, 2026-10-24, the storage part):

> we have it so the storage is linked and the portable app just disconnects
> if on another machine but can be reconnected i.e users plugs external and
> gets it connected again.  We want to also allow them to grow the portable
> folder cleanly and decide if its linked or improted and stored with the
> whole program but have our structure clean, .userdata .aidata and the
> common ones properly organized nested clean for each account.  devpulse.app
> and this will eventually be tied into my dev version of devpulse

**R288 (2026-10-24)** sharpens it: *"I can have an external plugin and have
it effortlessly link so i can have videos, and all link efficiently to
inside my slides"*. The external drive's videos must link into slides in
place: fast (a cached poster, never a re-copy), shown as offline when the
drive is away, never broken. That makes Locations (ST5) central, not
last — see Q6. An export copies linked media in (ruled 2026-10-24,
`docs/plans/export-player.md`).

It builds on what is already ruled:
- **ADR-014**, the three-ring root: `content\` (confirmed), `assets\`
  (working) and `.userdata\` (state) as siblings, root-relative paths,
  additive migrations;
- **R83 and the 2026-10-12 one-truth plan's §4.3 (in git history), Locations:** existing folders join the
  library in place, show as offline when missing, with Locate… / Remove;
- **D0 DQ1:** a `roots.toml` beside the exe, with no parent walk and no CWD.

Grounded 2026-10-24 by a read-only pass over `feat/ls4a-component-engine`.

## 1. Context

- **One owner resolves the root, once.** `dpl_engine_capture::content_root()`
  (`crates/engine-capture/src/lib.rs:93-131`) is cached in a `OnceLock`. The
  order is:
  1. `--content-root`;
  2. `CONTENT_ROOT`;
  3. the first of `<exe>/content`, `content/` up to four parents, or
     `./content` that exists;
  4. otherwise it creates `<exe>/content`.

  `assets_root()` and `userdata_root()` are its siblings (`:182-223`), and
  the rings are made only at boot (`:246-267`).
- **A missing drive is never noticed.** With no flag, an unplugged drive
  makes the search **silently pick another candidate, or create an empty
  library beside the exe**. With the flag, boot only logs a warning
  (`main.rs:110`). Mid-session there is no check at all: each save fails on
  its own IO error (`import.rs:170`).
- **State is spread out.**
  - Inside `content\`: the library (slides, lessons, looks), shows,
    elements, `inbox\`, and also `composer-state.json`, which is app state in
    the confirmed ring.
  - In `.userdata\`: the index, the estate, the analytics Parquet, chat
    (`accounts.db`, `provider-profiles.db`, roles and rooms), caches,
    policies, browser profiles.
  - In `assets\`: captures.
  - Beside the exe: the tool depot, the Lottie helper, seeds.
  - Elsewhere: OS temp (`composer`, `viziwiz`) and the CWD (the provider's
    working folder, `experiments\`).
- **There is no account or user** beyond each provider's own sign-in
  evidence. `.userdata` exists as a ruled layout; **`.aidata` does not
  exist**.
- **Nothing watches drives.** There is no watcher and no volume identity.
  The only "offline" idea is pinned pack sources (`packs.rs:21-24`).
- **Folder-finders disagree.** `status.md` known-broken records four of them.
  The capture engine reads `shows/<show>/episodes/<ep>` while `dpl-doc`
  writes `<show>/<episode>`.

## 2. Goal / non-goals

**Goal:** the operator's library goes where they choose:
- **with the program** (imported: inside the portable folder);
- **linked** (on an external drive or any folder), and then:
  - started on a machine without it, the app says so plainly and waits;
  - plugging the drive back in reconnects it, on any drive letter;
  - pulled out mid-session, nothing is lost and nothing is written to the
    wrong place.

The folder is laid out cleanly per account, with app state, AI data and
creative material each in its own place. It can be switched between linked
and imported, and grown by adding existing folders in place (Locations).

**Non-goals:** devpulse.app sync or sign-in, and any network (recorded as
the direction; nothing is built toward it until planned); cloud storage
providers; sharing a library between two machines at once.

## 3. Ground truth (read 2026-10-24)

The full report, with file:line for each claim, is the grounding pass in the
session of 2026-10-24. The points that shape the design:

- The `OnceLock` root makes reconnect-on-a-new-drive-letter impossible as
  it stands. The root has to become a **handle that can change state**
  (connected → disconnected → connected elsewhere), and every IO site asks
  it.
- **13 crates depend on `dpl-engine-capture`**, most only for the roots.
  Giving the roots their own engine crate frees them from `xcap`, `image`
  and `webp`.
- **The structure audit rejects `-sys` crates** (`xtask:1461,1490-1500`), so
  reading a Windows volume serial through `windows-sys` would fail the gate.
  Recognising the drive by a **marker file inside the root** needs no new
  dependency and works the same on Linux.
- **Writes outside the rings** are named in the external-reach inventory:
  #29 (the parent walk, then CWD), #30 (the provider CWD) and #31 (OS temp).
  ST1 closes #29 and #31; #30 is the chat plan's.

## 4. Design

### 4.1 The layout (ST1)

```
<library>\                      the portable data root
  library.json                  marker: its id, schema, label, created
  common\                       shared by every account on this library
    cache\  temp\               regenerable (the deletability contract)
  accounts\<account>\
    account.json                id, name, created (local; room for a
                                devpulse.app link later, nothing more)
    content\                    Ring 2 — confirmed (unchanged inside)
    assets\                     Ring 1 — working (captures)
    .userdata\                  Ring 0 — app state: index.db, estate\,
                                settings and policies, profiles\,
                                composer-state.json (moved out of content)
    .aidata\                    what AI made or learned: chat (rooms,
                                roles, provider profiles, activation
                                evidence — never credentials), the
                                analytics ledger and backfill, the imagine
                                cache, chat memory (R275) when it lands
```

The program folder (exe, `dptools-deps\`, the Lottie helper, `seeds\`)
holds no operator data. Seeds stay embedded material (DQ7).

### 4.2 Linked or imported (ST1 + ST3)

- **`roots.toml` beside the exe (DQ1)** says where the library is:
  - `mode = "imported"`: the library is the program folder's own
    `library\`;
  - `mode = "linked"`: it is anywhere else, recorded by the marker's
    `id`, the last path it was seen at, and its label.

  There is no parent walk and no CWD lookup. `--content-root` /
  `CONTENT_ROOT` stay as the drill seams, and a seam is never written to
  `roots.toml`.
- **This computer's libraries (M8, `organize-code-and-data.md` §4.4,
  approved 2026-12-08).** `libraries.json` in the machine-local state
  folder lists every library this computer has opened (id, label, account,
  last absolute path) and which was last.
  - A program folder with no `roots.toml` opens the last one, as linked:
    looked for on other drive letters, and named on the Disconnected page.
  - Every library that opens outside a seam is recorded and becomes the
    last. A seam never reads or writes the list.
  - A program folder's own `roots.toml` always wins, so a portable copy
    carries its choice with it. Locate… points a program folder without one
    through the list, never by making one.
- **First launch with no `roots.toml` and nothing on this computer's list:**
  no question (`open-and-browse`, #386, 2026-12-16): the app makes "My
  library" with the program, bringing in old-layout folders beside it
  first. It can go anywhere later, from the Library card.
- **Switching (ST3):**
  - **Bring it into the program folder:** copy, verify, switch, then label
    the source `…moved-to-program`, never deleted (ADR-014 law 4).
  - **Move it to a drive or folder:** the same steps the other way.

  Each step shows the plan as a sheet first, like LS3b2's move.

### 4.3 Disconnected, then reconnected (ST2)

- **At launch, a linked library that is not there** opens the
  **Disconnected** screen. It says "Your library 'DevPULSE drive' isn't
  connected. Plug it in and it reconnects by itself." It offers
  **Locate…** (point at where it is now), **Use a library on this
  machine** (imported, or another linked one) and **Quit**.

  Nothing else opens, so nothing is written into an empty stand-in. That is
  today's silent bug.
- **Recognising the drive:** every few seconds while disconnected, the app
  looks for `library.json` with the right id:
  1. at the last path;
  2. at the same path on every other drive letter (Windows) or mount point
     (`/media/<user>/*`, `/run/media/<user>/*`, `/mnt/*`).

  It only checks those exact places — no deep scan. A match reconnects and
  updates the last path.
- **Pulled out mid-session:** the roots handle checks the marker before
  writing, and an IO failure under the root triggers the same check.
  - Saves are refused in plain words ("Your library was unplugged — plug it
    back in to save"). What is open stays open, and typing is kept in
    memory.
  - The Disconnected banner appears, and on reconnect the kept edits save.

### 4.4 Accounts (ST4)

- An **account** is a local profile: a name and an id. There is one by
  default ("Me"). More can be added, one is active at a time, and switching
  reloads everything under it.
- `common\` holds only what is safe to share: regenerable cache and temp.
- No sign-in. `account.json` leaves room to be linked to a devpulse.app
  identity when that is planned.

### 4.5 Today's folders move once (ST4)

**Moved to ST1b (§4.7), ruled 2026-10-26.** ST4 keeps the split of
`.userdata\` into `.userdata\` and `.aidata\`.

- **A read-only dry run first** (`cargo xtask move-library --dry-run`, as
  in LS3b2). It lists every file and where it lands:
  `content\` → `accounts\me\content\`, and `.userdata\` splits into
  `.userdata\` and `.aidata\`.
- **Then the move,** shown as a sheet in the app and never at launch:
  copy, verify, label, never delete. THE checkout's
  `D:\projects\devpulselabs\{content,assets,.userdata}` is operator data,
  so it moves only on the operator's own tap.

### 4.6 Growing it: Locations (ST5)

- This is R83 as the 2026-10-12 one-truth plan's §4.3 (in git history) designed it. An existing folder joins
  the library in place: its path and its library-style marker are
  recorded, and it is indexed without copying.
- A missing location shows **offline**. Every location, online or not, has
  **Change folder…** and **Remove** (ST5c, §4h). Remove only removes the
  record.
- A location follows its folder (ST5c): by the drive's and the folder's
  identity, at the same path on another letter, or by a search near where
  it was.
- Locations replace pinned pack sources and Browse libraries (two lists
  become one).

### 4.7 Your library moves in (ST1b, ruled 2026-10-26)

After ST1 the app no longer finds today's folders, so the move comes next,
ahead of ST2.
- **The first start brings them in (R291; `open-and-browse`, #386,
  2026-12-16).** On a computer with no library, the program folder's own
  `content\`, `assets\` and `.userdata\` (for a build, the project's) are
  copied into its `library\` with no question, and the copy is shown. The
  library can go anywhere later from the Library card, chosen in the
  system's folder browser.
- **A build attunes to its project.** When the exe sits at
  `<project>\target\{release,debug}\` and `<project>\Cargo.toml` exists,
  the program folder is `<project>`: `roots.toml` and `library\` live
  there (both gitignored since #297), so `cargo clean` never reaches them.
  Exactly two fixed levels are checked; nothing walks. A release folder is
  unchanged.
- **The plan first.** Every top-level item, its size and where it lands:
  `content\` → `library\accounts\me\content\`, `assets\` →
  `…\assets\`, `.userdata\` → `…\.userdata\` whole (the `.aidata`
  split stays in ST4). `cargo xtask move-library --dry-run <source>` prints
  the same plan and touches nothing.
- **Move it:** copy, check each file byte for byte (stronger than a hash,
  and no new dependency), write `library.json` and `roots.toml`, open the
  app. The old folders are left untouched:
  sources are never mutated, which for ST1b replaces §4.5's "label".
  Deleting them is the operator's call. On any failure the new copy is
  removed and nothing else has changed.
- **Drills stay off the library:** the twelve EguiPilotAI fixtures with no
  scratch `CONTENT_ROOT` get one in this pass.

## 5. Wiring

### 4c. ST1 execution queue — grounded 2026-10-25

The operator authorized reading this untracked plan from
`D:/projects/devpulselabs` and implementing in an isolated checkout under
`D:/localdev/devpulselabs`. Base: `530dd17` (RL #296). The source checkout
and its operator data remain untouched. No open storage PR was found.

1. Add `dpl-roots`, with only serde/serde_json/toml. Versioned
   `roots.toml` and `library.json`, validated typed library/account ids,
   imported `<program>/library` and linked paths, final account layout,
   and a stateful `Roots` handle. Test identity rather than trusting a
   remembered path. Candidate checking takes explicit paths for tests;
   production enumeration checks only the same suffix under drive/mount
   roots. No recursive scan. Ambiguous duplicate ids must not pick one.
2. Preserve CLI then environment scratch-root overrides (including sibling
   ASSETS_ROOT/USERDATA_ROOT overrides); they never write roots.toml or
   markers. Move root helpers and every caller out of engine-capture,
   with no re-export. Video reads the same resolver, never parent/CWD
   discovery. Root paths are snapshots from the handle, not separately
   cached OnceLocks. ST2 owns live store teardown/reopen and guarding all
   previously opened IO handles; ST1 does not claim hot-unplug safety.
3. Gate startup before opening stores, upgrading slides or running drills.
   With no config, the first start makes a library by itself, with no
   question (since `open-and-browse`, #386; §4.2). Missing,
   mismatched, malformed or future-version configuration must leave data
   untouched and show a recoverable startup error; never an empty fallback.
   ST2 adds automatic polling, live disconnection and retained-edit saves.
4. New libraries use `accounts/me/{content,assets,.userdata,.aidata}` and
   `common/{cache,temp}`. Existing legacy trees are only opened via the
   explicit drill/dev seam until ST4's shown migration. Move composer
   state writes into .userdata, reading old state as a fallback without
   moving/deleting it. Composer render scratch and ViziWiz freeze output
   use the common temp root. Chat/analytics migration remains ST4.
5. Add `xtask stage-roots <program-dir> <existing-library>`: validate its
   marker and create configuration without clobbering any file. Never
   adopt or migrate an unmarked legacy library. Register the crate,
   dependency ceiling and egui-free census together; amend ADR-014.
6. Verify root/config/marker/layout round trips; wrong/missing/malformed
   markers; changed drive; duplicate ids; no-write failure; no-clobber;
   explicit overrides and shared video lookup. Run formatting, relevant
   tests, structure and app checks, then real native startup shots at
   1440x900 and 1100x700 where the build environment permits. Record exact
   failures rather than claiming unrun gates or later ST passes complete.

   The workspace test gate must supply private scratch CONTENT_ROOT,
   ASSETS_ROOT and USERDATA_ROOT values to its child test processes. Existing
   UI/default-store tests previously relied on ambient repo discovery;
   removing that discovery must not make tests read an operator library.
   Direct cargo-test invocations of those consumers use the same explicit
   scratch seams. Root-engine tests inject their own contexts.

### 4d. ST1b execution queue — grounded 2026-10-26

Read in THE checkout at `9ab0c8a` (#297): `crates/roots/src/{lib,setup,
model,disk,handle}.rs`, `crates/app/src/storage_startup.rs`,
`crates/xtask/src/main.rs` (`stage_roots`), `.eguipilotai.toml` and the
runner's environment merge (`egui-pilot-ai-runner/src/lib.rs:286-295`:
profile first, fixture wins). THE checkout's legacy rings hold 358 files
(content 156.6 MB, assets 3.8 MB, .userdata 14.4 MB) and no links.

1. **A build attunes to its project** (`dpl-roots`): `program_dir()` is the
   exe's folder, or `<project>` by `project_of_build` (two fixed levels).
2. **The move as engine code** (`dpl-roots`, `migrate.rs`; the ceiling stays
   serde, serde_json, toml): `has_legacy`, `plan_move` (read-only) and
   `move_in` (copy, byte-for-byte check, identity published last,
   `roots.toml` last of all; any failure removes what it made). `setup.rs`
   shares `create_layout`, `publish_identity` and `write_config` with it.
3. **The first start's page:** progress while the old folders are copied
   and checked, then the library opens (since `open-and-browse`; there is
   no first-launch question and no `--bring-in`).
4. **`cargo xtask move-library --dry-run <source> [<library>]`**; without
   `--dry-run` it refuses.
5. **Drills stay off the library:** each `.eguipilotai.toml` profile has
   `CONTENT_ROOT = "target/eguipilotai/default/content"`; a fixture's own
   wins.
6. **Docs:** ADR-014's amendment, this queue and §8, status, the journal.

Wire fields are implementation details within the approved design:
schema `v = 1`, `mode = "imported" | "linked"`, library identity and
label, linked `last_path`, and active account `me`. Marker fields are
`v`, `id`, `label`, `created`. New-file publication is exclusive; existing
operator data is never overwritten during initialization or staging.

### 4e. ST2 execution queue — grounded 2026-10-27

Read in THE checkout at `2d75c27` (#299): `crates/roots/src/{lib,handle,
discovery,disk,model}.rs`, `crates/app/src/{main,storage_startup}.rs`,
`crates/egui-pilot-ai-{transport,runtime}/src/lib.rs`,
`crates/estate/src/lib.rs`, `.eguipilotai.toml`, and a census of every
`dpl_roots::` call the app can reach (22 files).

What the reading found:
- **The startup screen is its own `eframe` run** (`run_and_return`) with its
  own `egui::Context`. The pilot runtime attaches only to the main app's
  (`main.rs:1321`), and a runtime's handshake belongs to one guard, so
  handing the stdio transport across would need a second handshake. One
  window removes the problem instead of working around it.
- **`last_path` is never written:** a reconnect updates it in memory
  (`handle.rs:155-159`), and `disk` can create `roots.toml` but never
  replace it.
- **Leaving Connected panics:** `content_root()` and its siblings `expect` a
  connected root (`lib.rs:192-195`). At least eight surfaces call them every
  frame: the author dashboard, lessons, the episode picker, the gallery, the
  Shows picker, slide media and backdrops.
- **There is no single save path.** The private crash-safe writers in
  `dpl-doc`, `dpl-comp` and `dpl-workflows` carry most saves, plus about a
  dozen one-off writers. The three document crates' ceilings forbid a
  `dpl-roots` edge.
- **About 25 struct fields cache library paths:** `Editor.dir`,
  `Composer.dir`, `SeamState.root`, `ShowsHub.content_root` and others.
- **The app can't be rebuilt in-process.** The seam thread has no shutdown
  and holds the estate `Arc`, so fjall's lock and port 7341 stay held — the
  shape of known-broken #13.
- **There is no banner or notice API.** The hooks are the status-bar cell
  registry (`shell/src/status.rs:94`) and `ShellEvent`
  (`fabric/src/lib.rs:43`).

**ST2a — at launch: not connected, then reconnected by itself** (one PR)

1. **`dpl-roots`: watch, locate and remember.** The ceiling is unchanged.
   - `disk::replace_config` creates `roots.toml.new` exclusively, syncs it,
     then renames it over `roots.toml`. It refuses links.
   - A reconnect at a new path writes the new `last_path`. This applies to
     linked libraries only: an imported library never rewrites, and a seam
     never writes.
   - `reconnect()` refreshes a clone of the handle outside the lock, then
     swaps it in only if the configuration is unchanged. A 26-letter probe
     never blocks a frame.
   - `watch(wake)` is one background thread (`dpl-roots-watch`) that probes
     every 2 s while the library is not connected; `wake` repaints. It never
     runs under a seam.
   - `locate(folder)` reads the marker there:
     - the same id connects and remembers the path;
     - another library returns `Located::Other { label }` for the screen to
       ask about;
     - nothing is written into the folder.
   - `status()` gives the screen the label, the last path and the reason.
2. **One window** (`main.rs`, `storage_startup.rs`).
   - `prepare()` and `run_and_return` go. `main()` asks `ready()` without a
     window.
   - The three headless drills (`--clone-seed`, `--export-guide`,
     `--brainstorm-drill`) refuse plainly without a library: exit 2, and no
     window.
   - The boot steps that need the library (the LS2 slide upgrade, the AI
     census, `--preset`) move into one `open_library()`. It runs before
     `App::new`, whether the library was ready at launch or opened on the
     screen.
   - There is one `eframe::run_native`. Its root app shows the library
     screens until a library opens, then `App` in the same window.
     `on_exit` is forwarded.
   - The pilot runtime attaches once, at creation, and is pumped every frame
     in both stages. `attach_pilot_runtime` splits in two: the transport and
     the renderer identity at creation; the coach catalog, the fabric tap
     and chat when `App` adopts it.
3. **The Disconnected screen.** The `unavailable` page grows.
   - It says "Your library 'DevPULSE drive' isn't connected." and "Plug it in and
     it reconnects by itself.", with where it was last seen and a quiet
     "Looking…". When the watch finds the library, the app opens with no
     tap.
   - **Locate…** opens the system's folder browser (since
     `open-and-browse`, #386). A different library asks "That's 'Spare
     library'. Open it instead?" before anything changes.
   - **Use a library on this machine** offers "Use the library with the
     program" and "Choose a folder…" (the folder browser). Finishing one
     replaces `roots.toml`, after a line saying the old
     library won't reconnect by itself any more and that Locate… brings it
     back.
   - **Quit.**
   - A broken configuration keeps the honest "couldn't be opened" page with
     Try again, and the watch retries it too. That covers a malformed file,
     a different library at the path, and two copies.
4. **Proof (ST2a).**
   - **Unit (`dpl-roots`):**
     - the watch step finds the library on another "drive" (temp folders
       standing in, through `refresh_with_candidates`) and writes the new
       `last_path`;
     - an imported library and a seam never write;
     - `replace_config` leaves the old file whole when it can't finish;
     - `locate` never silently adopts another library.
   - **Headless (`egui_kittest`):**
     - the page opens the library when its marker appears;
     - Locate… on another library asks first;
     - Use a library on this machine replaces `roots.toml` only once
       confirmed.
   - **EguiPilotAI on the real exe:**
     - Profile `st2-portable` launches a copy of the devtools exe in
       `target/st2-proof/portable/`. That is its own program folder, so it
       has no seam. It is linked to a library last seen at `P:\library`.
     - Scenario `tests/eguipilotai/st2-disconnected.toml`: with no `P:`, the
       page's nodes are present and Locate… opens its field.
     - While the page waits, the scratch drive folder comes back as `Q:`
       (`subst`, removed after the run). The app must open by itself, in
       the same window, and remember `Q:\library`. (Amended 2026-10-27:
       a new letter proves more than renaming the folder back; Locate…'s
       path is proven headless, since a typed path is machine-specific.)
   - **Shots** at 1440×900 and 1100×700.

**ST2b — mid-session: unplugged, nothing lost, nothing written to the wrong
place** (one PR, after ST2a)

5. **`dpl-roots`: the guard.**
   - A new state, `Unplugged { last, reason }`. The path functions keep
     returning `last`, so per-frame readers find nothing instead of
     panicking.
   - `writable(path)` checks the marker at the current library, at most
     every 500 ms. While unplugged it refuses with "Your library 'DevPULSE drive'
     was unplugged — plug it back in to save."
   - A failed check flips the state to Unplugged and wakes the watch. So
     does `io_failed(path, error)`, for an IO failure under the root: a save,
     or a listing that can't read the content folder.
   - No heartbeat (Q-ST2-2, ruled): nothing runs while connected.
6. **Every writer asks** (the census list).
   - **The three document writers** use an installed guard:
     `set_write_guard(fn(&Path) -> Result<PathBuf, String>)` in `dpl-doc`,
     `dpl-comp` and `dpl-workflows`. That adds no dependency, so the
     ceilings hold.
   - **`dpl-index`:** `Index::open_default`.
   - **App and chat:**
     - ChromeChoices (`main.rs:1719`) and the AI backfill
       (`ai_backfill.rs:80`);
     - the chat policies (`chat.rs:286`, `2387`, `2439`);
     - the room library folders (`chat.rs:4553`);
     - the chat brainstorm (`chat.rs:2665`);
     - the Imagine cache (`imagine` `lib.rs:170`, `206`);
     - the profile and account stores, on each operation.
   - **ViziWiz:**
     - the landing policy (`lib.rs:1466`, `1477`);
     - the start of a capture (`inbox()`, `298`);
     - the freeze file (`editor.rs:50`).
   - **Composer:**
     - its saved state and prefer-reference (`lib.rs:106`, `1611`);
     - the render's temp folder (`lib.rs:5847`);
     - import and promote (`import.rs:164`, `192`, `222`, `290`);
     - `libraries.json` (`browse.rs:308`, `322`).
   - **Present:** `present-screens.json` (`lib.rs:521`).
   - **Workbench:** moves and writes (`lib.rs:1001`, `studio.rs:217`,
     `author.rs:2081`, `2346`).
   - **The seam** refuses changes while unplugged.
   - **The ledger writer** holds its rows until the library is back.
7. **The banner** (`dpl-shell`).
   - `ShellEvent::Library(Unplugged | Reconnected)` drives a full-width
     ColdLight banner under the top bar: "Your library 'DevPULSE drive' was
     unplugged. Plug it back in to save — your open work is kept."
   - A Library status cell sits alongside it.
   - A recording running at the moment of the unplug ends as a failed job,
     with its reason.
8. **Kept edits.** A refused save keeps the work in memory: the card
   editor, lessons, the brainstorm and the comp autosave already hold it. On
   reconnect, each one whose save was refused saves again.
9. **Reconnect.**
   - **The same path** is the usual case, since Windows gives a replugged
     drive its letter back:
     - the estate reopens in place (`Estate::reopen` behind an inner lock,
       so chat, composer and the seam keep their `Arc`);
     - the ledger flushes, kept edits save, and the banner clears.
   - **A new path mid-session (Q-ST2-1, ruled):** kept edits save at the new path,
     because `writable` rebases a path under the earlier location. Then the
     banner offers **Restart now**, and the app restarts on the new letter.
     Carrying on without a restart would mean re-pointing about 25 cached
     paths and making the seam stoppable: a pass of its own, if wanted.
10. **Proof (ST2b).**
    - **Unit:**
      - `writable` refuses while unplugged, rebases, and never returns a
        path on another library;
      - each document crate's guard refuses;
      - the estate reopens.
    - **Real exe (Q-ST2-3, ruled):**
      - a scratch library on a temporary `subst` drive letter, linked;
      - with the app open, `subst /d`, then a typed card edit → the save is
        refused with those words and the banner appears;
      - the same letter back → the edit saves and the banner clears;
      - a different letter → the edit saves there and Restart now appears;
      - shots of the banner at both sizes.
    - **The operator's own USB check** comes last (§6).

**Amended while building ST2b (2026-10-27):**
- **The banner (step 7):** the app sets the shell's banner directly each
  frame, so there is no `ShellEvent::Library`. There is no Library status
  cell either, because it would only repeat the banner.
  - The banner's words and Restart now paint on the top layer, so a sheet
    never covers them.
  - Known limit: a sheet as tall as the window, like the card editor, has
    its top edge, including Done, under the strip. In the Moved state the
    strip is taller, for Restart now's touch height. Restart now is the
    tap expected there, and the work is already saved.
- **Reads (step 5):** a failed read reports itself (`io_failed`) only from
  the author dashboard, and only when its list comes back empty. A full
  library costs nothing, and nothing runs while connected.
- **Writers (step 6):**
  - `dpl-ledger` gets the same installed guard. Rows it can't write wait,
    up to one segment per domain; older ones are dropped and counted.
  - The seam asks `dpl_comp::writable` before a render, so it gains no
    new dependency.
  - The app gains a direct `dpl-comp` edge to install that crate's guard.
- **Kept edits (step 8):**
  - The card editor and lessons save again on reconnect, through the
    `Hub::library_back` hook.
  - The comp autosave retries by itself.
  - The chat brainstorm saves the whole board on its next change.
  - A card's words-to-say (script) are not saved again on reconnect; the
    next change to them saves them.

### 4f. ST5 execution queue — grounded 2026-10-27

Read in THE checkout at `050bdee` (#301), by a census of `crates/composer`
(`packs.rs`, `browse.rs`, `import.rs`), `crates/index`, `crates/roots`,
`crates/slides/src/elements/media.rs`, `crates/doc` and
`docs/plans/export-player.md`. The design is the 2026-10-12 one-truth plan's §4.3 (in git history) (R83) and
R288.

What the reading found:
- **Slides store media content-relative.** `dpl_doc` rejects absolute
  paths, drive letters and `..` in a media `src` (`doc/src/lib.rs:1029`).
  Every author writes the index's `rel_path`. A linked file needs a
  reference form that is itself content-relative.
- **Pinned packs** (`content/elements/sources.json`) are bare absolute
  paths: no identity, and no Remove. Offline shows as one row that does
  nothing.
- **Browse libraries** (`.userdata/libraries.json`) are bare absolute
  paths that **vanish** when missing (`browse.rs:227`). They are quick-jump
  chips only, not indexed.
- **Import by reference** makes a per-file symlink and **silently copies**
  when the link fails (`import.rs:230`), against "linking never silently
  copies".
- **The index:**
  - It keys rows by content-relative `rel_path`, but falls back to an
    absolute path outside content (`index/src/lib.rs:907`).
  - It marks every row `location: "inbox"`.
  - A rescan walks only the top of `inbox` (`:823`).
- **Posters** are written beside the media (`<stem>-poster.jpg`). For a
  linked folder that would write into the operator's own folder, against
  "sources are never mutated".
- **A missing file** draws "video · src · file not found". There is no
  offline state.

**The design, as built:**
- **A location** is a record in the account's `.userdata/locations.json`:
  an id, a label, where it was last seen, and a fingerprint (Q-ST5-1).
  - `dpl-roots` owns it, beside the library's own drive probe, with the
    same ceiling: serde, serde_json, toml.
  - A location on the library's own drive is stored relative to the
    library, so it follows the drive's letter by itself.
  - Elsewhere, when it isn't at its last path, the same path is checked on
    the other drive letters or mount points, as ST2 does for the library.
- **A linked file's reference is `locations/<id>/<path inside>`.** It is
  content-relative, so `dpl_doc`'s rules hold unchanged.
  - `dpl_roots::locate_asset` resolves it to wherever the location is now.
  - An export copies it into its own `content/locations/<id>/…`, where the
    same reference finds it with nothing plugged in (R288's "copied into
    the export").
- **Posters and thumbnails** for linked files are cached in
  `common/cache/locations/<id>/…` (regenerable). Nothing is ever written
  into the operator's folder.
- **Offline is never broken.**
  - Authoring shows the cached poster with "On 'Videos drive' — plug it in
    to play".
  - Run mode shows what Q-ST5-3 rules.

**ST5a — link a folder and use its videos in slides** (one PR)

1. **`dpl-roots` (`locations.rs`):**
   - `add` (refuses a folder inside the library, the library inside it, and
     links);
   - `list`, with online or offline per location;
   - `locate` (point at where it is now; the fingerprint must match, or the
     person confirms);
   - `remove` (the record only; no file is ever touched);
   - `resolve(locations/<id>/<rel>)`, wired into `locate_asset`.
   - The `.userdata` writes ask `writable` (ST2b).
2. **The index:**
   - Linked items are indexed by their `locations/<id>/…` reference, with
     `location = "linked:<id>"`.
   - A location's scan walks it, recursively, for images and videos. It
     never soft-clears rows of an offline location.
   - The absolute-path fallback goes: a file outside content and the
     locations is refused, not indexed by its absolute path.
3. **Posters** for linked videos are made by ffmpeg into the cache folder
   above. A missing poster is made again when the location is back.
4. **Slides:** `media.rs` tells "offline" from "missing". Offline draws the
   cached poster and the location's name, per Q-ST5-3. The editor's media
   picker lists linked items like any other.
5. **The surfaces:**
   - Browse's "★ Add as library" becomes **"Add as a location"**. The
     folder is fingerprinted, indexed and listed.
   - Composer's "ELEMENTS — your packs" becomes **Locations**, each
     location with online/offline, Locate… and Remove.
   - The new controls get pilot ids and tooltips.
6. **Proof:**
   - **Unit:** add, resolve, offline, Locate, Remove, the fingerprint
     surviving files added to the folder, the drive-letter probe, and
     nothing written into the folder.
   - **EguiPilotAI on the real exe:** a scratch "drive" folder of short
     videos mounted with `subst` (ruled Q-ST2-3), added as a location; a
     video picked into a card; the drive removed, so the card shows
     offline with its poster; the drive back on another letter, so it
     plays again.
   - **Shots** at 1440×900 and 1100×700.

**ST5b — one list, not three** (one PR, after ST5a)

7. **Migrate once,** then delete the old lists (pre-release, no
   compatibility shims):
   - pinned packs (`sources.json`) and Browse libraries
     (`libraries.json`) become locations;
   - the `--pin-pack` drill becomes `--add-location <dir>`.
8. **Import by reference** makes a location reference instead of a
   symlink (Q-ST5-2). The folder joins as a location if it isn't one
   already. The silent copy fallback is removed. Existing reference
   symlinks are left as they are.
9. **Proof:** the migration on scratch copies of both lists, then the same
   pilot scenario through the new single list.

**Amended while building ST5a (2026-10-27):**
- **Until ST5b moves the old lists in, there are two at once:**
  - Composer's Locations is a new section above "ELEMENTS — your packs";
    pinned packs stay where they are.
  - Browse's quick-jump chips list online locations first, then the old
    libraries.
  - Browse's library toggle is gone (`add_library` and `remove_library`
    were deleted), replaced by "Add as a location".
- **Locate…** opens a Browse window. Its bar offers "This is 'X'", which
  checks the files there. When they don't match, it arms a second tap: "Not
  the same files — use it as 'X'?".
- **`--add-location <dir>`** lands now, as a headless drill that prints the
  new location's id (it was planned for ST5b). `--pin-pack` goes in ST5b.
- **At launch** (`open_library`), offline locations are looked for once on
  the other drive letters before anything paints. After that, one app-wide
  watch (`watch_locations`) looks at every location every 2 s for as long
  as the library is open (ST5a′ below).
- **Posters are not stored in the index.** A linked row's poster is
  derived from its reference (`dpl_roots::location_poster`) and cached in
  `common/cache/locations/<id>/…jpg`. The media shelf shows that cached
  poster whether the location is online or offline, so it never reaches
  into the drive while it paints.
- **Each linked card on WiredFront's media shelf** shows "on 'X'", or "on
  'X' · offline — plug it in" in amber.
- **Composer's `resolve`** finds linked files, so linked footage previews.
- **`rel_path_of`'s absolute fallback is left as it is:** every path a scan
  hands it is already under the root.
- **The pickers** list linked items through the index's `recent`, so on a
  large drive the oldest files sit past a picker's first page.

**ST5a′ — aware while running and across restarts, on every OS** (one PR,
before ST5b). The operator, 2026-10-28, after hearing that a drive pulled
mid-session only showed on the shelf:

> it should be aware if its been started and stopped as well whether linux
> arm or windows or mac please

What the reading found (THE checkout, `e60c140`):
- **Mid-session, only Composer looked.** Its list was read once and kept
  (`composer/src/lib.rs:2215`). Its watch started only once that list
  already showed something offline (`:2219`), so a drive pulled while
  everything was online was never noticed. With the Editor closed, nothing
  watched at all.
- **macOS isn't searched.** `discovery.rs:45-50` lists `/media/<user>/*`,
  `/run/media/<user>/*` and `/mnt/*`, but not `/Volumes/*`.
- **Linux guesses each drive's root from the path's shape** (`:68`):
  two folders down under `/media`. usbmount's `/media/usb0` (common on a
  headless Raspberry Pi) is one folder down, so its root is read wrong and
  the drive is never found again.
- **Painters reach into the drive every frame.** The shelf and slides call
  `locate_asset` per card per frame, which stats the file. A dead Linux
  mount can stall that.

The steps:
- **L1 — `dpl-roots` keeps the last look.**
  - **The snapshot.** Where each location is now is published to a
    snapshot. `locations()`, `location_of` and the resolve behind
    `locate_asset` read it, so a frame never waits on a drive, and an
    offline location resolves to nothing without being touched.
    `locations_changed()` counts each change.
  - **Changes publish at once.** Add, Locate, Remove and a found-elsewhere
    publish immediately. The record's edits take one lock.
  - **Looking happens off the lock,** so a slow drive never holds up a tap.
- **L2 — one watch for the whole app.**
  - `watch_locations` looks every 2 s for as long as a library is open, in
    the same spot and on the other drives, and calls back on any change.
  - The app starts it once, when the library opens (`Root::open`), and a
    change repaints the window.
  - Composer's own watch is deleted. Its list follows `locations_changed()`,
    and its status line says "'videos' went offline — plug it in…" or
    "'videos' is back…".
  - At launch, `open_library` still looks once before anything paints.
    That covers a drive changed while the app was stopped.
- **L3 — where drives appear, per OS:**
  - **Windows:** the other drive letters, unchanged.
  - **Linux, any architecture (x86-64, ARM):** the kernel's mount table
    (`/proc/self/mounts`, with `\040` escapes decoded) lists the mounts
    under `/media`, `/run/media` and `/mnt`, exactly.
  - **macOS:** `/Volumes/<name>`.
  - **A drive that's away has no mount entry.** Its old root is guessed
    from the path's shape: one or two folders under the base. Each guess
    is checked by the location's files, as Q-ST5-1 rules.
  - **No mount table** (macOS): the folders under each base stand in.
- **L4 — proof:**
  - **Unit:**
    - the mount table parse;
    - drive roots for `/media/usb0`, `/media/<user>/<label>`,
      `/run/media/<user>/<label>`, `/mnt/<name>` and `/Volumes/<name>`,
      present and away;
    - the snapshot flipping offline, back, and to elsewhere, with the
      change count moving.
  - **Compile and lint for the other OSes:** `cargo clippy -p dpl-roots
    --all-targets` for `aarch64-unknown-linux-gnu` and
    `aarch64-apple-darwin`, through rustup's std for those targets. The
    Linux lane runs the tests on x86-64.
  - **Real exe** (Windows, `subst` as Q-ST2-3):
    - the drive pulled while the app runs: offline within seconds;
    - back on another letter while it runs: found;
    - pulled while the app is stopped: offline at launch.
  - Shots at 1440×900 and 1100×700.
  - **No Mac or ARM hardware is here.** Those builds are compiled and
    linted, not run.
- **Unchanged:** the library itself still checks only when something saves
  (Q-ST2-2).

**ST5b, grounded 2026-10-29 on `bfc8e33`.** The operator ruled on
2026-10-29:
- **Q-ST5b-1, the pinned packs' files: "Put everything on the shelf".** A
  pack folder that moves into Locations is indexed with posters, like "Add
  as a location", the first time its drive is seen;
- **Q-ST5b-2, import by reference: "The whole folder".** The file's folder
  joins Locations, and every video and picture in it is indexed.

What the reading found:
- **The operator's `content/elements/sources.json` pins two folders.**
  `D:\webwork\themeforest\video` and `…\audio` are on no drive letter
  today, so the move has to keep a folder that isn't there.
  `.userdata/libraries.json` doesn't exist.
- **The pack shelf (`packs.rs`)** lists each pinned folder's top-level
  folders live, with media counts. Browse's **Ingest pack** (copy a pack
  into `content/elements/`) uses `media_files`, `pack_size` and
  `ingest_copy`, which stay. The registry (`load_sources`, `add_source`)
  and the listing (`list_packs`, `Pack`) go.
- **Browse** has a "Pin pack" chip (`browse.rs:432`) and the libraries'
  quick-jump chips (`operator_libraries`, `read_libraries`). Composer
  drains the pins (`lib.rs:2368`) and warms its folder cache from the packs
  (`:2001`).
- **`--pin-pack`** runs through `main.rs:327-334, 1217`,
  `WiredFront::pin_pack`, `Composer::pin_pack` and `CLAUDE.md`.
- **`import_reference`** (`import.rs:207`) symlinks one file into
  `content/inbox` (or `elements/referenced`), and copies when the symlink
  fails. It is called from Composer's import (`lib.rs:2881`) and from
  adding a previewed loose file (`:1147`). The index's `kind_of` covers
  only pictures and videos. The record built for a reference covers every
  media kind.
- **Composer indexes a new location on a thread it owns** (`location_jobs`,
  `link_location`), so nothing indexes a location while the Editor is
  closed.

The steps:
- **B1 — `dpl-roots`:**
  - **A location can be waiting.** `Location.waiting` (serde default
    `false`) marks a location not indexed yet. `add` sets it.
  - **`adopt` records a folder that isn't there,** with no file sample
    yet, for the move.
  - **`location_indexed(id)`** clears `waiting` and, when it is empty,
    notes the sample. Locate… also notes a sample when there was none.
  - **`adopt_old_lists()`, at `open_library`,** moves
    `content/elements/sources.json` and `.userdata/libraries.json` into
    Locations:
    - each folder becomes a waiting location, offline or not;
    - folders already there are skipped;
    - each list is then kept in `.userdata/moved-to-locations/`, never
      deleted, and a list that isn't there means nothing to do.
  - **`location_containing(file)`** finds the online location a file sits
    in.
- **B2 — one indexer for the whole app:**
  - Composer's `index_waiting(done)` indexes every online waiting location
    on its own thread:
    - the index's scan;
    - posters into the cache, the pack's own preview first, as Ingest
      does;
    - then `location_indexed`.
  - The app calls it whenever the locations' change count moves, so a
    pack drive plugged in is indexed with the Editor closed. The result
    line shows in Composer's status, and a row says "indexing" while it
    runs.
  - Composer's `location_jobs` go. `link_location` stays as the
    synchronous path for the `--add-location` drill.
- **B3 — one list:**
  - The pack shelf ("ELEMENTS — your packs"), the "Pin pack" chip, the
    Browse libraries, `--pin-pack`, `WiredFront::pin_pack` and
    `Composer::pin_pack` are deleted.
  - Browse's quick-jump chips list online locations, then the home folders
    and drives.
  - The folder cache warms from online locations.
  - The census stops special-casing `sources.json`.
- **B4 — import by reference:**
  - `import_reference` links the file as `locations/<id>/<path inside>`:
    - in the location that holds it;
    - or else its folder is added as a location (waiting, so B2 indexes all
      of it, Q-ST5b-2).
  - The file itself is indexed at once, with its poster in the cache, so
    it lands on the timeline straight away.
  - No symlink, and no copy fallback. `symlink_file` and its test go.
  - Existing reference symlinks are left as they are.
- **B5 — proof:**
  - **Unit:**
    - `adopt`, offline and online;
    - `adopt_old_lists`: both lists, a duplicate, idempotent, the lists
      kept;
    - `location_indexed` notes a sample;
    - `location_containing`;
    - the index's single-file linked record.
  - **Real exe, on a scratch library:**
    - its `sources.json` pins an online pack folder and an offline one,
      and its `libraries.json` lists a third folder;
    - at launch: three locations, the online ones indexed onto the shelf
      with posters, and the lists moved;
    - the offline one's drive mounted with `subst`: found and indexed
      while running;
    - `--import-drill` with reference on: `locations/…` rows, nothing
      written into `content/inbox`;
    - `st5-live` passed again;
    - shots at 1440×900 and 1100×700.

### 4g. ST3 execution queue — grounded 2026-10-30

Read in THE checkout at `0dc211d` (ST5b, #309), by a census of `dpl-roots`
(model, setup, handle, discovery, migrate, guard, locations), the startup
pages, the shell's status bar and banner, and everything that holds the
library open while the app runs.

What the reading found:
- **There is no place in the running app to see or move the library.**
  - No settings or storage page exists. "Settings" is chat's own sidebar
    (`chat/window/src/lib.rs:2020`).
  - The library only appears on the startup pages
    (`app/src/storage_startup.rs`) and in the shell's banner when something
    is wrong (`shell/src/lib.rs:1134-1204`).
  - The status bar is a registry: one `CELLS` entry
    (`shell/src/status.rs:94`) plus a `StatusAction` and the popup pattern
    (`shell/src/lib.rs:161-360`). ST2b dropped a Library cell only because
    it would have repeated the banner.
- **ST1b's move can't copy an existing library as it is.**
  - `plan_move` maps only the old top-level `content`, `assets` and
    `.userdata` (`migrate.rs:58`).
  - `copy_and_publish` calls `publish_identity`, which mints a new id and
    refuses an `account.json` that is already there (`setup.rs:123`).
  - Reusable as they are: `walk` (refuses links), `same_bytes`, `landing`,
    `destination_free`, `inside`, `undo`, `MoveProgress`, the "changed while
    it was copied" count, `config_available`, `replace_config` (`.new`, then
    a rename) and `handle::validate_layout`.
- **An old copy with the same id can be picked up again.**
  - A linked library whose last path fails probes the same path on other
    drive letters. A match there connects and rewrites `last_path` with no
    prompt (`handle.rs:143-226`).
  - Locate… on an old copy returns `Same`, and `link_to` switches to it
    without asking (`lib.rs:468-489`; `storage_startup.rs:775-780`).
  - "My library is on a drive or folder…" adopts any folder with a marker
    (`setup.rs:82-83`).
  - The guard checks only the marker id (`guard.rs:167`).
- **Locations kept relative to the library break when it moves.** A
  location on the library's own drive is stored relative to it, with `..`
  (`locations.rs:145-147, 551-587`). At another depth or on another drive it
  resolves somewhere else. When the `..` climbs past the root, `full()`
  falls back to the raw relative path (`:139-141`).
- **Nothing else in the library stores an absolute path that a move would
  break.**
  - The index and Composer's state are content-relative.
  - Chat's project bindings are absolute but live outside the library
    (`app/src/chat/project.rs:58-71`).
- **Much holds the library open while the app runs:**
  - the estate's fjall lock (`main.rs:1172`) and the seam thread
    (`main.rs:1428`);
  - the ledger tap (`main.rs:1138`), which flushes on exit;
  - the location watch (`lib.rs:408`) and Composer's indexer;
  - per-operation index connections.
  
  `initialize` says it is "not for switching open stores mid-session"
  (`lib.rs:164`), and Windows can't rename a folder while files in it are
  open (§5b).
- **Restart now already exists** (ST2b): the app sets `RESTART`, closes, and
  relaunches with the same arguments (`main.rs:707-717, 1609-1612`).
- **What is regenerable:** `common/temp`. `common/cache` holds the linked
  posters (`common/cache/locations/<id>/`), which can't be rebuilt while a
  location is offline, so it is copied.

**The design** (ruled 2026-10-31: Q-ST3-1 "A Library cell in the status
bar", Q-ST3-2 "Restart, copy, then open"):
- **One switch, three directions:**
  - with the program → a drive or folder;
  - a drive or folder → with the program;
  - one drive or folder → another.
  
  The library keeps its id. It is the same library: the same index,
  comps, chats and locations.
- **Plan first.** "Move my library…" shows From, To, files and size before
  "Move it", like LS3b2's sheet. The destination must be empty or new, not
  inside the library, and the library must not be inside it.
- **Copy, check, publish last:**
  - every file is copied except `common/temp`, then checked byte for byte;
  - `library.json` is written last, so a half copy never looks like a
    library;
  - then `roots.toml` is replaced (`.new`, then a rename).
  - On any failure, what the copy made is removed and the old library opens
    as before, with the reason in plain words.
- **Locations are re-expressed for the new place.** Each one is resolved
  against the old library, then stored relative to the new one when it is on
  the same drive, otherwise as a full path.
- **The old copy is retired, never deleted** (ADR-014 law 4).
  - Its `library.json` is renamed `library.moved.json`, so no search,
    Locate… or setup can pick it up again.
  - Then the folder is labelled, for example `library.moved-to-<label>` or
    `DevPULSE.moved-to-program`.
  - If the folder can't be renamed, the app says where the old copy is and
    that it is no longer used.
- **Under a seam** (`--content-root` / `CONTENT_ROOT`), moving is off, with
  a tip saying why. A seam is never written to `roots.toml`.

**ST3 — your library moves where you choose** (one PR)

1. **Engine (`dpl-roots`):**
   - `plan_switch(program, to)`: what will be copied, counted, writing
     nothing.
   - `switch(program, to, progress)`: copy and check, rebase the locations,
     publish the marker last, replace the config, retire the old copy, and
     undo everything on a failure.
   - The shared copy helpers move out of `migrate.rs` into one place both
     moves use. They are moved, not re-exported.
2. **Locations:** a `rebase(old_library, new_library)` over
   `locations.json` in the copy, before the marker is published.
3. **The Library cell (Q-ST3-1):**
   - A `CELLS` entry in `shell/src/status.rs` shows the library's label and
     where it lives: "with the program", or "on 'DevPULSE drive'".
   - Tapping it opens a card with the label, the full path, and **Move my
     library…**. The card offers "Keep it with the program" when the library
     is elsewhere, and "Choose a folder…", which opens the system's folder
     browser. Since #386 it also offers "Open another library…" and "Add a
     folder…", both through the folder browser.
   - The plan card shows From, To, files and size, then **Move it** or
     **Not now**.
   - Every control has a tip, and the pilot ids are `shell.library.*`.
   - Under a seam the button is off, and its tip says why.
4. **Restart, copy, then open (Q-ST3-2):**
   - **Move it** writes `move.toml` beside `roots.toml` (`.new`, then a
     rename), naming the destination, then restarts (ST2b's Restart now).
   - At launch, a pending `move.toml` is read before anything opens the
     library. It routes to a "Moving your library" startup page, which
     shows the same progress as the first start's copy.
   - That page plans again, copies, checks, switches and retires the old
     copy, then opens the moved library.
   - **On a failure:**
     - what the copy made is removed;
     - `move.toml` is deleted;
     - the old library opens as before, with the reason in plain words.
   - **After a crash mid-copy**, the destination has no marker, because
     the marker is published last. The next launch refuses it as busy, in
     plain words, and opens the old library.
5. **Proof:**
   - **Unit:**
     - the plan counts everything except `common/temp` and writes nothing;
     - the switch copies exactly, publishes last, replaces the config and
       retires the old copy;
     - a failure leaves the config and the old library as they were;
     - a busy or nested destination is refused;
     - locations still resolve after a move to another depth and another
       "drive";
     - a retired copy is never found by the drive search, Locate… or setup.
   - **Real exe** (a scratch exe copy, `--no-seam`, like `st2-portable`):
     - a library with the program, with a comp and a location;
     - Move my library… to a scratch folder: after the move, the same comp
       and the location still online;
     - the old folder renamed, with its marker retired;
     - then moved back with the program.
   - **Shots** at 1440×900 and 1100×700.

| Where | Change | Pass |
|---|---|---|
| **new `crates/roots` (`dpl-roots`)** | ENGINE layer, egui-free: `roots.toml`, the marker, the layout, the `Roots` handle (connected/disconnected), the drive check; ceiling serde, serde_json, toml | ST1–ST2 |
| `crates/engine-capture` | `content_root()` / `assets_root()` / `userdata_root()` deleted; its callers move to `dpl-roots` in one pass (no re-export shim) | ST1 |
| the 13 dependents, `crates/app` (boot, the honesty log) | read the `Roots` handle; the Disconnected screen and banner | ST1–ST2 |
| `composer`, `viziwiz` | OS temp → `common\temp`; `composer-state.json` → `.userdata` | ST1 |
| `crates/app` `main.rs` | one window: the library screens and the app in one `eframe` run; the pilot runtime attaches once | ST2a |
| `dpl-doc`, `dpl-comp`, `dpl-workflows` | an installed write guard in each crash-safe writer (no new dependency) | ST2b |
| `dpl-estate` | `reopen` in place, so the `Arc` holders keep working | ST2b |
| `dpl-shell`, `dpl-fabric` | the library banner and status cell; `ShellEvent::Library` | ST2b |
| the census's one-off writers (§4e step 6) | ask `dpl_roots::writable` first | ST2b |
| `dpl-roots` (`migrate.rs`, a new switch module, `locations.rs`), `dpl-shell` (the Library cell and card), `crates/app` (`storage_startup.rs`'s Moving page, `move.toml` at launch) | move the whole library where the operator chooses | ST3 |
| chat, analytics, imagine | their files move to `.aidata` | ST4 |
| `crates/xtask` | `stage-roots` (THE checkout's `roots.toml`), `move-library [--dry-run]`; the structure audit's `EGUI_FREE` and `CEILINGS` rows | ST1, ST4 |
| docs | `architecture.md` (the new crate, same commit as the audit), ADR-014 amendment (the layout), requirements R287, status | each pass |

### 4h. ST5c — a location follows its folder (approved 2026-12-10)

**Why.** On 2026-12-08 the operator's two locations, `video` and `audio`,
were offline: the old pin list named `D:\webwork\themeforest\…`, and no
drive here holds it. The operator asked (2026-12-08, 2026-12-10) for nothing
hardcoded: a linked folder follows when it moves or its USB drive comes back
on another letter or name, and the person can point it somewhere new in the
app.

**Ground truth (read 2026-12-10 on `main` `55ff762`).**
- A location is a record in `.userdata/locations.json`: id, label, last path
  (relative to the library on the library's drive), a sample of file names
  and sizes, and `waiting`. Slides name `locations/<id>/…`, never a path.
- An offline location is looked for only at the same path on the other drive
  letters or mounts (`discovery::drive_candidates`): every two seconds on
  the watch thread (`watch_locations`), and once before the first paint
  (`crates/app/src/main.rs`, `refresh_locations`). A folder that was moved
  or renamed is never found.
- Locate… shows only on an offline row of Composer's LOCATIONS
  (`crates/composer/src/lib.rs`); an online location can't be re-pointed.
  Browse opens at the home folder, not near the folder. The offline tooltip
  promises it "comes back by itself, on any drive letter".
- The two `themeforest` records joined in ST5b (from
  `content/elements/sources.json`, 2026-07-25) while their folders were
  gone: `sample: []`. The app never saw them.
- `architecture.md` §2 keeps volume FFI out of `dpl-roots`; the workspace
  denies `unsafe`; `windows-sys` 0.61.2 is already in the lock through other
  crates. Rust's own file-ID accessors on Windows are unstable.

**Design.**
1. **`dpl-volume`** (`crates/volume`, new): drive and folder identity,
   read-only; nothing is written anywhere (Q-ST5-1).
   - `identify(folder)`: on Windows the drive's volume serial and the
     folder's 128-bit file ID (`GetFileInformationByHandleEx`, `FileIdInfo`);
     on Linux the filesystem UUID (`/dev/disk/by-uuid`) and the inode.
     Elsewhere, none.
   - `find(identity)`: on Windows, opens the folder by its ID on whichever
     drive has that serial now (`FindFirstVolumeW`, `OpenFileById`,
     `GetFinalPathNameByHandleW`). Instant; follows a rename or a move on
     that drive, under any letter or name. Elsewhere, none.
   - `mount_of(volume)`: where that drive is now.
   - `Probe`: whether a folder is the identified one (file ID on Windows;
     device and inode on Linux).
   - `search(start, budget, test)`: nearest first — the start folder, then
     the rest of its parent, up to the drive's root. It never follows a
     link, skips `$` folders, `System Volume Information`, trash folders and
     `lost+found`, and stops after `budget` folders.
   - The only `unsafe` is the Windows calls, under the crate's own lint
     override (a named exception, `architecture.md` §3).
2. **The record** gains an optional `identity` (volume, file). It is taken
   when a location is added, adopted, located, re-pointed or indexed, and
   the first time an older record's folder is seen. No migration.
3. **Finding an offline location**, in order. A candidate in a trash folder
   is refused, and every candidate must hold at least half of the files the
   location is known by (as today; a record with no sample takes a folder
   found by identity or at its old path).
   1. By identity (`find`).
   2. The same path on the other drive letters or mounts (today's).
   3. On the watch thread only, never before the first paint: a search near
      where it was, from the nearest folder of its last path that exists and
      from the same place on its drive's current mount, matching by identity
      or by its files. Each location and start is searched once per run, at
      most 20,000 folders.
   Found, the record is re-pointed and the status line says it turned up
   (`location_news`, as today).
4. **Change folder…** on every location row, online or offline, in place of
   the offline-only Locate…. Browse opens at the folder, or the nearest one
   that still exists, and "This is '<name>'" re-points it, checked by its
   files as today. Its id and its slides stay. A folder inside the library,
   holding it, or already another location is refused.
5. **The offline tooltip** says what now happens: plug its drive in, on any
   letter, and it comes back by itself even if its folder moved on that
   drive; or tap Change folder….

**Not in ST5c.** Exact identity on macOS (it gets 3.2 and 3.3). A folder
copied to another drive under another path is found only when it sits near
where it was; otherwise Change folder…. A record that joined unseen (the two
`themeforest` ones) comes back only at its old path or by Change folder….

**Wiring.** `architecture.md` §1 (engine list), §2 (ceilings: `dpl-roots`
gains `dpl-volume`; `dpl-volume` is `windows-sys` only), §3 (the named
exception); the `structure` audit (`CEILINGS`, `EGUI_FREE`, `SYS_ALLOWED`,
`LINTS_OVERRIDE_ALLOWED`); workspace members and dependencies;
`external-reach-inventory.md` row 72 (`windows-sys`).

**Tests.**
- `dpl-volume`: a folder renamed and moved on the same drive is found by
  `find` (Windows) and by `search` with its `Probe` (every OS); a deleted
  folder is not; the mount table is read with its escapes.
- `dpl-roots`: a moved location comes back by identity and by the search;
  a trash folder is refused; the identity is recorded on add, Change folder
  and first sight; the refresh before the first paint never searches;
  Change folder refuses another location's folder and the library's own.
- Composer has no headless harness; the LOCATIONS shot (Proof) shows
  Change folder… on every row.

**Proof.** A scratch real-exe drill under `target/st5c-proof`: add a location
(`--add-location`), quit, rename and move its folder on the same drive,
relaunch, and it is online at the new path; a `subst` letter for a second
location, the letter removed, and it is found on its real drive by identity.
LOCATIONS shot at 1280x800 with Change folder… on online and offline rows.

**Done when** the tests, the drill and the shot pass, the gate is green, the
PR is merged and the release exe is rebuilt. Then the operator plugs a USB
drive holding a linked folder in on another letter, and gives `video` and
`audio` Change folder… or Remove.

### 5b. Reach outside the repo — for sign-off (`external-reach-inventory.md`)

| What | Why | Proposed |
|---|---|---|
| Write `roots.toml` beside the exe | where the library is | Confirm |
| Read `library.json` at one path on each drive letter or mount point, every few seconds while disconnected | to recognise the drive | Confirm |
| Write `library.json` into a linked library (on an external drive) | the drive's identity, without `-sys` deps | Confirm |
| A linked library outside the program folder | the feature itself | Confirm |
| Remove the parent walk and CWD lookups (inventory #29), and OS temp (#31) | the portable folder never reaches outside itself | Fix (ST1) |
| A build's program folder is its project: an exe at `<project>\target\<profile>\` with `<project>\Cargo.toml` uses `<project>` for `roots.toml` and `library\` | the library stored inside the project (R291) | **Ruled** 2026-10-26 (ST1b) |
| Rewrite `roots.toml` (an exclusive `.new`, then a rename) when the library is found at a new path, Located, or replaced by Use a library on this machine | §4.3's "updates the last path"; the old file is never left half-written | Covered by row 1 (ST2a) |
| For ST2b's proof only: a temporary `subst` drive letter over a scratch folder, removed after each run | the only way to unplug and replug a drive letter under a running app without hardware or admin (Windows can't rename a folder while files in it are open) | **Ruled** 2026-10-27 (Q-ST2-3) |
| ST5a′: look at each location's folder every 2 s while a library is open; on Linux read the kernel's mount table (`/proc/self/mounts`), on macOS list `/Volumes` | to notice a drive pulled or plugged while running, on every OS | **Asked** 2026-10-28; read-only |
| ST3: write `move.toml` beside the exe for the length of one restart | the move runs before anything opens the library (Q-ST3-2) | Covered by row 1 (ST3) |
| ST3: copy the library into the folder or drive the operator picks; rename the old copy's `library.json` to `library.moved.json` and its folder to `…moved-to-…` | the move itself; the old copy can never be picked up again and is never deleted (ADR-014 law 4) | **Ruled** 2026-10-31 (Q-ST3-1's text: "kept, renamed and never deleted") |
| ST5a′ proof: rustup's std for `aarch64-unknown-linux-gnu` and `aarch64-apple-darwin` on this machine | to compile and lint `dpl-roots` for ARM Linux and macOS without that hardware | **Asked** 2026-10-28; dev machine only, removable with `rustup target remove` |

## 6. Proof

- **Unit:** layout and marker round-trips; `roots.toml` choosing
  imported/linked; the drive check finding a marker on a different "drive"
  (temp folders standing in); the handle's states; the dry-run plan touches
  nothing; the move is copy, verify, label, and puts everything back on a
  failure.
- **Real exe:** a scratch library on a temp folder linked by `roots.toml`;
  renamed away → the Disconnected screen; renamed back → reconnects with no
  restart; moved to another path with the same marker → found there. Shots
  at 1440×900 and 1100×700.
- **The operator's own drive:** one check on a real USB drive, on their
  machine and at their tap — unplug, plug into another port, reconnect.
- **Release:** `cargo green`, both lanes, the exe rebuilt from `main`.

## 7. Risks

- **Every IO site moves to the handle,** the widest change since the rings.
  Mitigated by one owner crate, a compile-time migration (the old functions
  deleted, so the compiler finds every caller), and ST1 changing no
  behaviour beyond the walk.
- **Operator data moves.** Only by a shown plan and a tap, copy before
  label, never delete, and a dry run first.
- **A second app instance** (known-broken #13, `FjallError: Locked`) gets
  worse on a slow drive. That needs its own fix first, or ST2 handles it
  plainly.
- **Polling cost:** a stat on each drive letter every few seconds while
  disconnected, and nothing while connected (Q-ST2-2, ruled).
- **An empty card reader or DVD drive** can make Windows show "There is no
  disk in the drive" when a letter is probed. The fix, `SetErrorMode`, is
  FFI, which the workspace denies outside `dpl-lottie-render`. The probe
  runs off the UI thread so it can never freeze the window. ST2a checks this
  on this machine. If a dialog appears, that is a question for the operator
  (an architecture amendment), not a quiet workaround.
- **fjall after a real unplug:** its background workers may fail on a dead
  handle. ST2b's `subst` proof shows whether the estate can be dropped and
  reopened cleanly; a panic there blocks ST2b until fixed.
- **The headless drills without a library** used to open the startup
  window. With one window they exit 2 and say why, which is more honest for
  a command that opens no window.

## 8. Evidence

**ST1 local verification, 2026-10-25:** implemented in the operator-authorized
isolated worktree, based on RL #296. Final `cargo green` passed: 1,187 tests,
zero failures, six existing live-tool drills ignored; release and renderer
smoke passed. The 20 root-engine tests cover marker/config resolution,
bounded drive recovery, refusal and no-clobber behavior. Twelve debug/release
captures were inspected at the two required sizes, and the release app's
actual imported-library button created the layout and opened the main app
in the same process. Details and boundaries:
`docs/proof/portable-storage-st1/REPORT.md`. No operator data was migrated.

**ST1b, 2026-10-27:**
- **Unit:** `dpl-roots` 27 tests (7 new): a build attunes to its project and
  test binaries, other folder names, a missing manifest and copied exes do
  not; the plan counts each ring and writes nothing; a busy destination, a
  library inside a ring, a ring inside the library and an empty source are
  refused; bringing in copies exactly (every ring's files and bytes equal,
  empty folders too), publishes last and leaves the source unchanged; beside
  the program it is imported; an existing `roots.toml` is never replaced; a
  copy that fails partway (a file held open without sharing, Windows) removes
  what it made, with or without a pre-made empty folder.
- **The page, headless** (`egui_kittest`, the app's tests): the card shows
  the plan, Move it copies into the program's library, writes `roots.toml`
  and opens, and the source is unchanged; a busy destination is named and
  nothing moves.
- **Real exe, scratch only:** a scratch project (`Cargo.toml` stub and the
  exe in its `target/debug/`) and a scratch portable folder, each with
  synthetic rings. Shots in `docs/proof/portable-storage-st1b/`: the first
  screen and the Bring in page at 1440×900 and 1100×700, and the portable
  folder's page ("with the program"). Move it is on screen at 1100×700. No
  file was written by those runs.
- **On THE checkout, read-only:** `cargo xtask move-library --dry-run
  D:/projects/devpulselabs` lists content 63 files (156,600,172 bytes),
  assets 13 (3,785,775), .userdata 282 (14,441,723): 358 files, 174.8 MB,
  into `D:\projects\devpulselabs\library`. Without `--dry-run` it refuses.
- **EguiPilotAI:** the first screen is not reachable — the pilot's runtime
  attaches only in the main app, and its stdio reader can't be handed from
  the startup window to the main one without losing a frame. ST2's
  Disconnected screen lives in the same window, so ST2 needs one
  process-wide transport across both. The `test-lab` fixture, which has no
  `CONTENT_ROOT` of its own, now runs in `target/eguipilotai/default`.
- **Since #386 (2026-12-16)** there is no Bring in page to tap: the first
  start on a computer with no library copies the old folders by itself and
  shows the copy. The page test is now
  `the_first_start_brings_the_old_folders_in_and_opens`.
- **The real move** was done on 2026-12-16 by the dev run's first start:
  the operator's library is in `D:\projects\devpulselabs\library`, and the
  old folders were left as they were.

**ST2a, 2026-10-27:**
- **Unit:** `dpl-roots` has 34 tests, 7 of them new:
  - a linked library found on another "drive" is written back to
    `roots.toml` once, and the next open finds it there;
  - an imported library and a seam never rewrite;
  - a replace finishes over an interrupted one's `.new`;
  - a replace that can't finish leaves the old file byte for byte
    (Windows, held open without sharing);
  - Locate names this library or another and writes nothing;
  - another library replaces `roots.toml` only with `Publish::Replace`;
  - a background reconnect installs its probe only if no `roots.toml` was
    written meanwhile. This is the one test that touches the process-wide
    handle; other tests' writes count against it too, so it retries.
- **The pages, headless** (`egui_kittest`, 5 tests): the two ST1b tests,
  plus:
  - the Disconnected page names the library and opens with no tap when the
    watch finds it;
  - Locate… on the library itself opens it where it is now, and on another
    library asks first, with `roots.toml` unchanged until the person taps
    Open;
  - Use a library on this machine replaces `roots.toml` only once a choice
    finishes, and the drive's library is left as it was.
- **One window, real exe:** the pilot now attaches at creation and reaches
  both stages.
  - `jobs-board` passes on the main app.
  - `shell-navigation` fails at its third step, on a "Test Lab" rail item
    that no longer exists. The scenario dates from the toolkit's first
    commit, so the failure isn't caused by this pass; it is left as
    found.
- **The Disconnected page, real exe, scratch only** (`target/st2-proof/`;
  prep in the session scratchpad, `st2a_prep.sh`):
  - shots at 1440×900 and 1100×700 in `docs/proof/portable-storage-st2a/`;
  - those runs wrote nothing to either folder.
- **EguiPilotAI `st2-disconnected`: pass, twice**, the second time on the
  final build. With no `P:`, the page's nodes are present and Locate…
  opens its field. Six seconds in, `subst Q: target\st2-proof\drive`; the
  app opened by itself in the same window and wrote
  `last_path = 'Q:\library'`. `Q:` was removed after each run.
  - Captures: `locate-1440x900.png`, `reconnected-on-q-1440x900.png`.
- **Headless drills:** `--clone-seed` without a library printed the reason
  and exited 2, with no window.
- **The empty-drive dialog (§7)** didn't appear in any run. This machine
  has only `C:` and `D:`, so a card reader is still unchecked: the
  operator's USB check covers it.

**ST2b, 2026-10-27:**
- **Unit:**
  - `dpl-roots` has 35 tests, 1 new: pulled out, a failed read notices it;
    writes are refused and readers keep their folders; another library in
    its place is never opened; back on a new letter, a path cached before
    lands there, and `roots.toml` remembers it.
  - `dpl-estate` has 5 tests, 1 new: after a reopen, every holder still
    reads and writes.
  - The tests touching the process-wide handle take turns on a mutex.
- **Real exe, scratch only** (`target/st2-proof/`; scenario
  `tests/eguipilotai/st2-unplugged.toml`, profile `st2-portable`, fixtures
  `st2-author` and `st2-author-1100`):
  - The library is linked as `Q:\library`.
  - A background timeline, counted from the app's start, runs
    `subst Q: /d` at 12 s and `subst Q:` again at 20 s, then `subst Q: /d`
    at 28 s and `subst R:` at 36 s.
  - Each run removed `R:` afterwards; `subst` lists nothing now.
  - The run changes a card's background three times.
- **Passed at both sizes**, the 1440×900 run on the final scenario. The log
  shows the whole sequence: unplugged → back (kept edits saving) →
  unplugged → back somewhere new (Restart now offered, `R:\library`).
- **On disk afterwards:**
  - rev 2 is orchid-haze, saved while connected;
  - rev 3 is deep-lagoon: refused while unplugged, saved when `Q:` came
    back;
  - rev 4 is solar-flare: refused, then saved on `R:` through the rebased
    path;
  - `roots.toml` says `last_path = 'R:\library'`.
- **Shots** in `docs/proof/portable-storage-st2b/`: unplugged, back and
  moved, at 1440×900 and 1100×700.
- **Found and fixed during the proof:**
  - The banner was first a plain top panel, and the card editor's sheet
    covered it (text cut, Restart now hidden). Its words now paint on the
    top layer.
  - A 30 s profile timeout ended the first run partway; `st2-portable` now
    allows 90 s.
  - The first 1100×700 run tapped before the second unplug; the scenario's
    margins were widened.

### ST2 follow-through — grounded 2026-10-27 on `050bdee`

The current execute instruction continues the approved ST2 safety contract.
Upstream #300 and #301 already delivered the two planned passes. This isolated
checkout therefore fixes only two code-grounded gaps, without repeating ST2
or advancing into ST5.

1. Chrome preset persistence must keep its last-successful snapshot unchanged
   after a refused save, so the current in-memory choice retries on reconnect.
2. The estate's existing open database must check an installed, per-instance
   write guard before opening, mutating or flushing. Keep the dependency ceiling
   unchanged. A guard that resolves to a different directory must refuse use of
   the old database handles until explicit reopen/restart; it must never merely
   validate the new directory and then write through old handles. Reopen checks
   the destination before closing the current store. Wire the app's shared
   estate to `dpl_roots::writable`.
3. Regression tests must prove failed preference saves retry, refused estate
   writes/removes/flushes leave stored values unchanged, and a rebased path
   cannot authorize an old open database. Existing startup/reconnect UI is
   unchanged; reuse its committed native proof, run the focused tests and
   full cargo green, then the usual double-green PR gate and isolated release
   rebuild. No operator library or primary checkout mutations.

The changes are additive guard wiring and successful-save bookkeeping;
rollback is reverting the code commit, with no data format migration.

Local evidence: all four new regressions passed in `cargo green` (1,212
tests passed, zero failures, six existing live-tool drills ignored). The
format, Clippy, architecture/contracts and release gates passed; smoke
rendered 16,616 shape pixels, 10,634 text pixels and 60 export frames.
This follow-through changes no pixels and makes no fresh USB drill claim.

**ST5a, 2026-10-27:**
- **Unit:**
  - `dpl-roots` has 37 tests, 2 new. A folder joins in place with nothing
    written inside it; it is stored relative to the library on the
    library's drive; references resolve and never climb out; it goes
    offline when away and is found elsewhere by its files, even with one
    added.
  - A different folder is never taken for a location without the person
    saying so, and Remove forgets only the record.
  - `dpl-index`, 1 new test: a location is indexed every level down by
    reference, a drive's own `$RECYCLE.BIN` is skipped, and Remove clears
    its rows while the files stay.
- **Real exe, scratch only** (`target/st5-proof/`, the debug exe with a
  scratch `--content-root`):
  - The test clips were made with the depot's ffmpeg and the drive mounted
    as `S:` with `subst`.
  - `--add-location S:\videos` printed "Linked 'videos' in place: 3
    file(s), 3 poster(s) cached — nothing copied". The posters landed in
    `common/cache/locations/<id>/`.
  - The drive's files were listed with their sizes before and after, and
    were the same.
  - `--make-slide locations/<id>/clip.mp4` minted a card whose `src` is the
    reference.
- **Shots** (`docs/proof/portable-storage-st5a/`):
  - **Online:** the media shelf shows the three files with their posters,
    each "on 'videos'".
  - **`S:` removed:** the same posters, "on 'videos' · offline — plug it
    in", and Composer's Locations showing videos offline with Locate… and
    Remove.
  - **Back as `T:`:** launch found it ("locations found on another drive
    letter back=1"), `locations.json` now says `T:\videos`, and the shelf
    is online again.
  - Shots at 1440×900 and 1100×700. `subst` lists nothing after the runs.
- **Not shown on screen:** a card painting its offline poster, and Run
  hiding the note (Q-ST5-3). Both are in the slide painter
  (`media.rs` `offline`, the deck's audience mark); this build has no
  harness route that opens a library card. The operator's own drive check
  covers it.

**ST5a′, 2026-10-28:**
- **Unit:**
  - `dpl-roots` has 39 tests, 2 new.
    - **The last look:** a location pulled stays as last seen until a look
      sees it gone, then resolves to nothing without its drive being asked.
      Back, or turned up somewhere new, it resolves again, and each look
      that saw a change is counted. A look that saw nothing new counts
      nothing.
    - **Where drives appear:** a mount table with a `\040` space decodes;
      `/proc`, `/` and the bare `/mnt` are left out. Roots are named
      exactly for `/media/<user>/<label>`, `/media/usb0`,
      `/run/media/<user>/<label>` and `/mnt/<name>`. A drive that's away
      is guessed from its path's shape, including `/Volumes/<name>`, and
      found again as `/media/usb1` or under a new label.
  - Composer: 1 new test, the status line's wording for offline, back and
    moved.
- **Other OSes:** `cargo clippy -p dpl-roots --all-targets -- -D warnings`
  is clean for `aarch64-unknown-linux-gnu` and `aarch64-apple-darwin`
  (rustup's std added on this machine), and for `wasm32-unknown-unknown`.
  The Linux lane runs the tests on x86-64. No Mac or ARM hardware is here,
  so those builds are compiled and linted, not run.
- **Real exe** (the devtools debug exe; the ST5a scratch library
  `target/st5-proof/lib`; `subst`):
  - **EguiPilotAI `tests/eguipilotai/st5-live.toml`, profile `st5-live`,
    passed** at 1440×900 (`st5-editor`) and 1100×700 (`st5-editor-1100`),
    33 s each. A timeline removed `T:` at 15 s and mounted the same folder
    as `U:` at 30 s, with no restart. The Locations row went online →
    offline → online. The status line said "'videos' went offline — plug
    it in to use its files.", then "'videos' is back — its files play
    again.". `locations.json` followed to `U:\videos`.
  - **The 1100×700 run started with the record at `U:\videos` and the drive
    mounted as `T:`.** Launch found it there before the first look.
  - **Pulled while stopped:** with no letter mounted, a fresh launch showed
    Locations offline (with Locate…) and the shelf's posters marked "on
    'videos' · offline — plug it in".
  - Shots in `docs/proof/portable-storage-st5a-live/`. `subst` lists
    nothing after the runs.
- **Landmine:** run `subst` proofs in the foreground. A scenario launched
  from a background shell didn't see the `subst` letter, and the location
  read offline from the start. The same script in the foreground passed.
- **Also fixed:** ST5a had left `section_header`'s doc line on top of
  `link_location` (Composer).

**ST5b, 2026-10-29:**
- **Unit:**
  - `dpl-roots`: 40 tests, 1 new. Both old lists move in:
    - a folder that's here, one that isn't, a duplicate, and the library's
      own folder (refused, with a note);
    - every new location waits, and both lists are kept in
      `moved-to-locations/`, byte for byte;
    - running it again does nothing;
    - the offline one, once its folder is back and indexed, stops waiting
      and notes its files;
    - `containing` finds a file's location.
  - `dpl-index`: 23 tests, 1 new, and 1 extended:
    - `linked_record` keys one file as the scan does, for kinds the scan
      leaves out too;
    - two writers at once both land and nothing is set aside (it failed
      "database is locked" before the fix).
  - Composer: the pack registry's and census's tests were deleted with
    their code; Ingest's test stays.
- **Found while proving, and fixed:**
  - **An index locked by another writer was set aside as corrupt.**
    `Index::open`'s migrate failed "database is locked" while another
    thread wrote, and the live `index.db` was renamed `.corrupt`. That
    happened on the first run, with two indexing threads. Now:
    - index operations in a process take one turn
      (`ONE_AT_A_TIME`);
    - a locked or busy open returns its error and never quarantines;
    - the indexer runs one location at a time, on one thread.
  - **Linked layers read by their raw id** (`locations/loc-…/x.mp4`) on the
    timeline, clip bars and INFO. They now read "x.mp4 · on 'refs'".
  - **A linked `.mogrt`'s thumbnail would have been written beside it.**
    `enrich_element` writes next to its file, so a linked template now
    reads only its name and tags (`template_facts`).
  - **Composer's FOOTAGE list** reloads when indexing finishes.
  - **Leftover "pin" wording** is gone from the shelf's ELEMENTS line.
  - **ST5a's misplaced doc line** on `open_browser` is fixed.
- **Real exe** (the devtools debug exe; a scratch library
  `target/st5b-proof/lib`; `subst`):
  - **EguiPilotAI `tests/eguipilotai/st5b-move.toml` passed** at 1440×900
    (`st5b-editor`) and 1100×700 (`st5b-editor-1100`).
    - **At launch:** `sources.json` (`packs-online`, plus `S:\packs` with S:
      not mounted) and `libraries.json` (`presets`) became three locations.
      packs-online and presets were indexed and online, and "packs" was
      offline with Locate….
    - **S: mounted while the app ran:** "packs" was found and indexed, with
      the status line "Linked 'packs' in place: 1 file(s), 1 poster(s)
      cached — nothing copied.".
    - **On disk:** no location waits, both lists are in
      `.userdata/moved-to-locations/`, `content/elements/` is empty, 4
      posters are cached, there is no `.corrupt` index, and the source
      folders hold only their own files.
  - **The media shelf:** 4 files from 3 locations. glitch-01 says "on
    'packs' · offline — plug it in" while S: is away.
  - **Import by reference** (`.userdata/prefer-reference`, `--import-drill
    target/st5b-proof/refs`):
    - both files landed on the timeline as `locations/<id>/…`, labelled
      "ref-clip.mp4 · on 'refs'";
    - "refs" joined Locations once, across two runs, and was indexed whole;
    - nothing was written into `content/` (0 files), and `refs/` is
      unchanged.
  - **`st5-live` (ST5a′) passed again.**
  - Shots in `docs/proof/portable-storage-st5b/`. `subst` lists nothing
    after the runs.
- **Timing note:** the app starts in 1–12 s, depending on how warm the
  build is. `st5b-move` therefore mounts S: 20 s after the lists move in
  and waits 20 s for it.

**ST5c, 2026-12-10** (branch `st5c-locations-follow`):
- **Unit:**
  - `dpl-volume`, 4 tests:
    - on Windows, an NTFS folder renamed and moved under another parent is
      opened by its identity where it went, its probe knows it, and its
      drive is found under its letter; deleted, it is gone;
    - on Linux, a folder renamed and moved is known by its inode and found
      by the search;
    - the mount table gives the whole drive, not a bind of one folder, with
      its escapes;
    - trash and system folders are never taken;
    - the search looks nearest first, stops at its budget, never enters the
      bin, and never follows a link.
  - `dpl-roots`, 64 tests, 4 new:
    - a location comes back by its identity, but never from a folder in the
      bin;
    - one renamed and moved on its drive is found by the search, by its
      files, after the refresh before the first paint found nothing;
    - Change folder takes a new folder (asking first when its files differ)
      and keeps its identity, but refuses another location's folder and the
      library's own;
    - an older record learns its identity when its folder is seen.
  - Composer, 1 new: Change folder… opens Browse beside an online folder,
    at the nearest folder still there for an offline one, and at home when
    the drive is gone.
- **Other OSes:** `cargo clippy --all-targets -D warnings` for `dpl-volume`
  and `dpl-roots` is clean for `aarch64-unknown-linux-gnu` and
  `aarch64-apple-darwin`. Composer can't be cross-checked here
  (`wayland-sys` needs the Linux toolchain); the hosted Linux lanes check
  it.
- **Real exe, scratch only** (`target/st5c-proof/`, the debug exe with a
  scratch `--content-root`, `subst` in the foreground):
  - `--add-location` linked `videos` (on D:), `clips` (on `S:`) and `gone`
    (on `T:`). Each record kept its drive's serial and its folder's file ID.
  - While the app was closed:
    - `videos` was renamed and moved to `drive\archive\2026\videos-renamed`;
    - `S:` and `T:` were removed;
    - `gone` was moved into a `$Recycle.Bin` folder.
  - The next launch logged "locations found where their folders are now
    back=2". The record followed `videos` to its new folder and `clips` to
    `drive2\clips` on its real drive; `gone` stayed at `T:\gone`, offline.
  - Shots `target/st5c-proof/locations-1280x800.png` and
    `locations-1100x700.png`: `videos` and `clips` online, `gone` offline,
    each row with Change folder… and Remove. At 1100×700 the list scrolls.
  - `subst` lists nothing after the runs.
- **Not driven on screen:** the tap from Change folder… into Browse.
  EguiPilotAI can't see the Browse window (status, known broken 3). The
  chip it lands on is ST5a's "This is '<name>'", unchanged, and the start
  folder is the tested `change_folder_start`.
- **Found while proving, and fixed:** a `--screenshot` run exited with
  `process::exit` and skipped the backend's shutdown, so every proof shot
  since BE-C left the app's Postgres running. It now runs the app's exit
  path first; the 1100×700 shot left no Postgres behind.
- **Gate:** the full `cargo green` on Windows passed: 1,651 tests passed, 0 failed, 6 ignored, with the structure audit, Clippy, the release build and smoke.
- **`main`'s hosted run after the merge** (48686150018): Windows green.
  Linux x86 and Linux ARM failed one test,
  `trash_and_system_folders_are_never_taken`. It fed Windows paths
  (`D:\$Recycle.Bin\…`), which Linux reads as a single folder name. Every
  other ST5c test passed on both, including the inode probe and the
  search. The follow-up fix tests `/` paths on every OS and `\` paths on
  Windows only.

## Questions for the operator

- **Q1. What moves together when the library is linked?** The whole thing —
  content, working files, app state and AI data — as one folder on the
  drive (recommended: the rings are one unit today), or only the content,
  with app state staying beside the program?
- **Q2. What is an account?** A local profile — a name, several allowed,
  one at a time, each with its own library inside the same portable folder
  (recommended) — or one person per library, with "accounts" meaning
  something else (devpulse.app sign-ins later)?
- **Q3. `.aidata` vs `.userdata`:** AI data = chat (rooms, roles, provider
  profiles, activation evidence — never logins), the analytics ledger, the
  imagine cache and chat memory; app state = the index, the estate,
  settings, browser profiles. Right split?
- **Q4. When the drive is missing at launch:** the Disconnected screen that
  waits and reconnects by itself, with Locate… and "Use a library on this
  machine" (recommended), or open the app read-only on what is cached?
- **Q5. "Grow the portable folder cleanly":** is that Locations — adding
  existing folders in place, offline when missing (R83) — or something
  else, like moving to a bigger drive?
- **Q6. Order:** ST1 the layout and `roots.toml` → ST2 disconnect and
  reconnect → **ST5 Locations (linked video folders on the drive, R288)**
  → ST3 linked ↔ imported → ST4 accounts, `.aidata`, and moving today's
  folders? Or ST4 earlier, so the layout is final before anything links?
