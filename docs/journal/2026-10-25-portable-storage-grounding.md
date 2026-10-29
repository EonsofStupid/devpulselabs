# Portable storage ST1 — grounding, 2026-10-25

Operator: "Next in your order is portable storage. Its plan is approved,
so I'm grounding its first step now: where your library lives, the
roots.toml beside the exe, and recognising your drive by its marker file."

## Ground truth

Assigned workspace: `D:/localdev/devpulselabs`, branch `wip/c1-paused`,
HEAD `118d8b8`. Initial dirt: untracked `.claude/settings.local.json`,
untouched. Its resume pack describes October 18/19 chat work.

Cached `origin/main` is `530dd17`, including RL #296. Read directly from
Git without switching branches or changing the operator's files:

- `docs/requirements.md:1129` records the approved storage rulings: one
  folder carries content, working files, app state and AI data; local
  profiles; separate `.aidata` and `.userdata`; disconnected waiting and
  automatic reconnection; linked Locations and whole-library relocation.
- `docs/requirements.md:1137` signs off executable-adjacent `roots.toml`,
  the drive marker and disconnected drive checks, removal of parent/CWD
  discovery, and removal of OS-temp use.
- `docs/journal/2026-10-25-run-a-lesson.md:50` gives the approved order:
  ST1 -> ST2 -> ST5 -> ST3 -> ST4; ground plan section 4c first.
- `docs/journal/2026-10-24-components-ls4.md:58` explicitly identifies
  `docs/plans/portable-storage.md` as untracked. The journals name the
  working checkout as `D:/projects/devpulselabs`.
- The plan is absent from this working tree and cached origin/main;
  `git log --all -- docs/plans/portable-storage.md` finds no history.

## Implementation surfaces identified on cached origin/main

- `crates/engine-capture/src/lib.rs`: `content_root()` caches CLI/env/
  executable-adjacent/parent/CWD resolution; `assets_root()` and
  `userdata_root()` derive siblings; `ensure_rings()` creates directories.
- `crates/video/src/lib.rs`: `locate_asset()` separately parses root
  overrides and walks executable parents/CWD. It must not disagree with
  the library resolver.
- `crates/app/src/main.rs`: startup logs the chosen content root and
  creates rings, before downstream storage consumers open their stores.

The historical `p1-data-root.md` and `three-ring-root.md` do not specify
ST1. The approved ST1 schema, marker filename/identity contract and
implementation queue cannot be inferred as settled decisions from them.

## Pending input and continuation

Asked whether to read the untracked plan in `D:/projects/devpulselabs`
and implement in an isolated checkout under this workspace, or work in
that checkout. This is an external-reach/workspace clarification, not a
request to approve ST again. AGENTS.md requires confirmation for outside
reach; inventory row 55 names that checkout but leaves its use undecided
on this branch. No outside-checkout access occurred.

After the answer: read the actual plan and applicable instructions,
ground section 4c against the intended base, implement only ST1, and run
its specified verification. Preserve this branch's existing work.

No product code changed. No builds, tests, native screenshots, commit,
push or PR were performed. Read-only grounding subagent corroborated the
missing-plan finding and root surfaces; requested Session OS model roles
are unavailable, so it used the inherited model.
