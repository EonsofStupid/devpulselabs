# Pass: files once — open, save and browse, built once, used everywhere

## 1. Context

The operator, 2026-12-16: file browse, open and save must be set up once
and reused everywhere; today Workbench, WiredFRONT, PixVix and ViziWiz
cannot easily save locally, browse or open. Ruled the same day (on the
card): this pass comes first, then the component library; the shared
service is a new crate, `dpl-files`; a save stays in the library by
default, and every place also offers Save as… to put a copy anywhere.

Their recorded words: "a simple browser add folder experience" (R77),
"browsing local video and image folders" (R86), "browse and link outside of
the app to shares/and drives" (R90), "not at all how after effects or any
common… editor works" (R94), "not hardcoded at source, properly able to
connect to folders, libraries once running" (R318).

## 2. Goal and non-goals

**Goal:** one crate holds the system's open, open-many, save-as and
choose-folder dialogs, show in folder, and the Browse panel; every surface
that opens, saves or browses uses it.

**Non-goals:** cloud drives (R86's Google Drive); what a provider does with
an attached file (chat Attach only picks and lists files here); the
component library (next pass).

## 3. Ground truth (read 2026-12-16 on `eebf0c69`)

- The system's folder dialog is `crates/app/src/folder_pick.rs` (`rfd`
  0.18, app only, inventory row 73); hubs can't reach the app.
- The Browse panel is `crates/composer/src/browse.rs` (924 lines), private
  to the editor; it uses three editor helpers: `import::media_kind`,
  `packs::pack_size`, `mogrt::read`.
- Saves go to fixed places: the editor's comp to `inbox/<name>`
  (`composer/src/lib.rs` `save`), its guide export to a new inbox folder,
  ViziWiz captures to `inbox` (`viziwiz/src/lib.rs` `inbox`, `land`), the
  chat's "Save to library".
- The editor's production intake has the last typed path
  (`composer/src/intake.rs`, "Full path to a bible or promoted board").
- Show in folder is written twice: `crates/app/src/chat.rs`
  (`reveal_folder`) and `crates/egui-pilot-ai-cli/src/main.rs`.
- Workbench brings pictures in only from the library's shelf, and cannot
  reach the editor's Browse (a hub never depends on another hub).

## 4. Steps

1. **`dpl-files`, a support crate** (architecture §1 SUPPORT, §5 checklist,
   an audit-table row in the same commit): `FilePick` for open one, open
   many (with kind filters), save-as (a suggested name) and choose folder,
   each on its own thread with the answer over a channel; `reveal` (show in
   folder) through `dpl-proc`; `folder_name`. In the devtools build,
   `DPL_PICK_FOLDER` and `DPL_PICK_FILE` answer for the dialog; under
   `cfg(test)` it closes unanswered. `rfd` moves here from the app
   (inventory row 73 amended).
2. **The app adopts it:** `folder_pick.rs` is deleted; the startup pages
   and the Library card use `dpl_files`; chat's show-in-folder uses
   `dpl_files::reveal`.
3. **Browse moves into `dpl-files`:** the panel and its state, with a small
   trait for what only the editor knows (pack size, template preview). The
   editor uses it from there; Workbench gains Browse to bring files into
   the library.
4. **Save as… everywhere:** the editor's comp and guide export, ViziWiz and
   PixVix captures, the chat's saved items: Save keeps the library place,
   Save as… writes a copy where the person browses to. The editor's intake
   field becomes Open…. Chat Attach opens the file dialog and lists the
   chosen files on the message.
5. **Proof:** unit tests for every pick and each Save as…; the real exe on
   a scratch library with `DPL_PICK_*` answers; shots of Browse in
   Workbench and the editor.

## 5. Wiring

`dpl-files` depends on `dpl-coldlight`, `dpl-proc`, `egui`, `rfd` and the
pilot crate. The app, the editor, ViziWiz, the chat window and the
Workbench hub depend on it. Nothing in it knows about a hub.

## 6. Proof

`cargo green`; the scenario `st3-ask` still picks through the devtools
answer; the release exe drill and shots; the operator's first look at the
system dialogs.

## 7. Risks

- Moving Browse out of the editor touches a 924-line panel: it moves whole,
  with its tests, and the editor-specific parts come in through the trait.
- A dialog on a thread: `rfd` supports it on Windows; the window keeps
  painting.
- Save as… writes outside the library: it writes a new file, never over one
  (never clobber; a taken name gets a number).

## 8. Evidence

To fill as steps land.
