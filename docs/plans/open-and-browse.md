# Pass: open without asking, browse like any app

## 1. Context

The operator, 2026-12-16, on the first-launch library page: a normal app
like After Effects opens, and lets you browse and open files and folders;
it does not ask a question first or make you type paths. They approved
this pass and the `rfd` crate the same day ("yes").

Their recorded words point the same way: "a simple browser add folder
experience" (R297), "browse and link outside of the app to shares/and
drives" (R381), "not at all how after effects or any common gimp even
editor works" (R409). R291 ("you let the person decide") stays true: the
person can still put the library anywhere, from inside the app.

## 2. Goal and non-goals

**Goal:**
- The app opens straight away. A computer with no library opens one in
  the program's own `library\` (the project's, for a build).
- Old-layout folders beside the program are brought in at that first
  start, by themselves: a copy, never a move, with progress shown.
- Every place that asked for a typed path opens the system's own folder
  browser instead.
- Inside the app, the Library cell offers Open another library… and Add
  a folder….

**Non-goals:** the editor's own Browse window (its egui file list), and
how added folders are shown in the library (their existing views stay).

## 3. Ground truth (read 2026-12-16 on `e798b7a1`)

- `crates/roots/src/handle.rs:119`: an unregistered computer is
  `State::Unconfigured`, and `layout()` answers "Choose where to keep
  your library".
- `crates/app/src/main.rs:101,752-762`: `storage_startup::ready()` fails,
  and the window opens on `storage_startup::Startup`.
- `crates/app/src/storage_startup.rs`:
  - `choice` (508): a name field, then Keep my library in this project,
    My library is on a drive or folder… (a typed path), and Bring in my
    existing library…;
  - `BringIn` (75): From and destination fields, then Check what moves
    and Move it;
  - `disconnected` (892): Locate… with a typed path, and Use a library on
    this machine, which shows `choice` again.
- `crates/roots/src/migrate.rs:51,124`: Bring in needs a destination that
  is empty or absent, and no `roots.toml` yet. So it can only happen
  before a library first opens.
- `crates/shell/src/lib.rs:579-680`: the Library card's "Or move it to a
  drive or folder" is a typed path.
- No crate in the workspace opens the system's file or folder dialog.
- The operator's old folders: 374 files, 0.1 GB; D: has 266 GB free.

## 4. Steps

1. **The folder browser** (`crates/app/src/folder_pick.rs`): `rfd` opens
   the system's folder dialog on its own thread, so the window keeps
   painting, and its answer comes back over a channel. Windows uses its
   own dialog; Linux uses the desktop portal, so no GTK is needed. In the
   devtools build only, `DPL_PICK_FOLDER` answers instead, so a scenario
   can pick without a dialog. Inventory row 73.
2. **First start opens a library.**
   - No old folders: `ready()` makes "My library" in the program's
     `library\` and opens it. No page is shown.
   - Old folders beside the program: the page brings them into that
     `library\` at once and shows the copy's progress; then the library
     opens.
   - If that cannot happen (the copy is refused, or the folder cannot be
     written), the page says why and offers Open an empty library here
     and Choose a folder….
   - Deleted: the first screen's question, its name field, the typed-path
     fields, Bring in's From and destination fields, and `--bring-in`.
3. **The Disconnected page picks.** Locate… opens the browser. Use a
   library on this machine offers Use the library with the program and
   Choose a folder…. A new library in a chosen folder takes the folder's
   name.
4. **The Library cell.** Move to a drive or folder becomes Choose a
   folder…. New: Open another library… (browse, check it is a library,
   point the program at it, restart) and Add a folder… (browse, add it as
   a Location named after the folder, and say so).
5. **Proof.** Unit tests for the first start's three cases and each pick;
   the startup page's window tests rewritten; scenarios `st2-disconnected`
   and `st3-ask` pick through `DPL_PICK_FOLDER`; the release exe started
   from a scratch program folder that holds old-layout folders: it opens
   with them brought in, with no question, and a shot of the page and of
   the opened app.

## 5. Wiring

- `dpl-roots` is unchanged in shape: `setup_imported`, `bring_in`,
  `setup_linked`, `locate`, `link_to`, `add_location` and `plan_switch`
  are used as they are.
- The shell never opens a dialog: its Library card sends
  `LibraryRequest::ChooseMove`, `OpenLibrary` and `AddFolder`, and the
  app runs the browser.
- `rfd` is a dependency of the app crate only.

## 6. Proof

- `cargo green`.
- The release exe on a scratch program folder, `LOCALAPPDATA` relative, so
  this computer's list of libraries is never written.
- The operator's own first start happens on their dev run or release exe,
  after the merge.

## 7. Risks

- **A first start that copies:** only the program folder's own old-layout
  folders are read; nothing is deleted; a failed copy, a full drive
  included, removes only what it made (`copy::undo`) and the page says
  why. Nothing checks free space beforehand (no such call exists today).
- **A dialog on another thread:** `rfd` supports it on Windows; the
  window keeps painting and polls the channel.
- **Linux lanes:** the portal feature has no system libraries to install.
- **AGENTS.md** says a computer that has opened none "asks where the
  library should live", and lists `--bring-in`; both are amended in this
  pass.

## 8. Evidence

To fill as steps land.
