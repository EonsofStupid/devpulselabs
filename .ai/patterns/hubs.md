# Hubs, shell and app

**Truth:** `shell.md` (the zone contract and "Evolving it"), architecture §1
(the layer stack) and §6, `crates/hub/src/lib.rs` (the hub contract).
**Crates:**
- **The contract:** `crates/hub` (`dpl-hub`). It is the contract every hub
  signs, and it holds the shared, typed route-id constants.
- **Hubs:** `crates/hubs/<name>` → `dpl-hub-<name>`: home, shows, present,
  workbench, wiredfront, coach.
- **The shell:** `crates/shell` (`dpl-shell`), the app's frame and shared
  chrome.
- **The app:** `crates/app` (`devpulselabs`). It boots, registers and wires
  every domain.

**The dependency DAG:**
- `dpl-hub` is the contract.
- A hub depends on `dpl-hub`, and on surfaces and engines below it.
- `dpl-shell` depends on `dpl-hub`.
- Only `crates/app` depends on everything.
- A hub never depends on another hub, on `dpl-shell` or on `crates/app`.

## Kinds

- **A hub** implements the `Hub` trait. It declares
  `pub const HUB: HubId`, one `SubId` constant per subroute, and a
  `static SPEC: HubSpec`. The first subroute is the default route.
- **One registry:** one `vec!` of hubs in `crates/app/src/main.rs`, pinned
  by a census test. Every downstream route table derives from it, never
  from a second list: the chat routes, the seam's route registry and the
  coach signals.
- **Hub isolation and cross-hub routes.** A hub never depends on another
  hub; the gate enforces this. A route into another hub uses the shared,
  typed route-id constants in `dpl-hub`. That is safe to refactor and adds
  no coupling between hubs.
- **Platform and session awareness.** The shell and the app own the
  platform's awareness of the active projects. They manage each active
  project as its own session, alongside chat.
- **The approval and scoped-grant boundary.** Any action an AI performs in
  a hub (D1–D2: a click, a fill, a navigation) consumes the shared,
  cross-domain primitive: default block, then a UI interrupt, then a
  reversible, scoped grant. A hub never grants an AI anything on its own.
- **To add a hub:**
  1. create `crates/hubs/<name>` (`dpl-hub-<name>`);
  2. add its typed route-id constants to `dpl-hub`;
  3. add it as a workspace member, a workspace dependency and a dependency
     of `crates/app`;
  4. register it with one line in `crates/app/src/main.rs`.

## Instances

- **Hubs are stateless.** They keep no data of their own, and everything a
  hub shows is library data (`library.md`). Shows derives its subroutes
  from the show folders.
- **Each project's session and route persist.**
  - Each project keeps its own last route (`KEY_SHELL_ROUTE`) and its UI
    session state under `.userdata/projects/<id>/`.
  - Both are checked against the hub registry on load.
  - Closing and reopening DevPULSE, or restarting the machine, restores
    every project that was open to its last state, the way VS Code resumes
    a session.

## Folders and names

- **A hub crate's layout:** `lib.rs` defines the hub, plus one file per
  subroute, `<subroute>.rs`, named by its `SubId`. A tab inside a subroute
  is `<subroute>/<tab>.rs`.
- **Shared widgets** belong in `dpl-shell` or ColdLight, never copied
  between hubs.
- **App modules:** one per concern (`chat`, `screenshot` and so on). The
  bootstrap and the hub registry stay in `main.rs`.

## Tests

- **Colocated with what they verify:**
  - an inline `#[cfg(test)] mod tests` for a small module;
  - a colocated `tests.rs`, or a `tests/` submodule, for a larger one.
- **The shell's layout contract** runs with `egui_kittest`.
- **Routes and harness flags** are drilled through
  `tests/eguipilotai/*.toml` with `--route`.

## The golden-pattern gate

New hubs and routes ship with zero new exceptions. The existing debt stays
in the ledger below until each item closes.

## Exceptions owed

| What | Removed by |
|---|---|
| No census test pins the hub registry itself | unscheduled |
| Cross-hub routes use bare id strings, not typed route-id constants in `dpl-hub` | unscheduled |
| `KEY_SHELL_ROUTE` lives in the account's estate, not in each project's session state under `.userdata/projects/<id>/` | unscheduled |
| Reopening DevPULSE does not restore the open projects as sessions | unscheduled |
| Workbench subroutes without a file (editor, episodes, test-lab), and tabs as flat files | unscheduled |
| Wiredfront keeps all six subroutes in `lib.rs` | unscheduled |
| 52 harness flags are parsed inline, with no registry function (census law) | unscheduled |
| xtask's route sweep keeps its own list, including the unregistered `home/shows` | unscheduled |
| A new hub takes four edits, not the "one line" the app's comment claims | unscheduled |
| Shows builds its spec at boot with `Box::leak` | unscheduled |
