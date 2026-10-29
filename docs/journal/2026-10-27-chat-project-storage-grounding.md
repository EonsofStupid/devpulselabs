# R292 resume — project chat implementation proposal ready

The user said resume after confirming standalone AI apps where supported and
automatic project organization as the default setup offer. Scope was not
asked again. The saved three canonical drafts were preserved.

Fetched main: ST5a Locations landed as `e60c140` (#303). No open chat-storage
PR exists. Created `feat/chat-project-storage` from main in the authorized
isolated worktree `.worktrees/portable-storage-st1`, carrying the drafts.
No product code, provider process, host profile, credentials or links changed.
The primary checkout remains untouched.

## Deliverable

Worktree `docs/plans/chat-project-storage.md` is a complete eight-section
proposal, linked from the canonical chat program and doc map. R292 is quoted
only in requirements. External-reach rows 62–64 identify the proposed scope
and exact new profile bases. Documentation status audit passed (21 rows), as
did `git diff --check`. No build or native feature proof is claimed.

The first two cuts are PC1a (typed project owner/archive, honest machine/setup
UI, durable drafts and project binding) and PC1b (Codex list/resume, qualified
standalone project entry, native Windows/Linux proof). Codex is first because
its live adapter already exists; Claude Code and other clients qualify later.

The new design proposes `<workspace>/.devpulse/chat` for portable conversation
data and `%LOCALAPPDATA%/DevPULSE/chat` or XDG state `devpulse/chat` for local
bindings and provider profiles. Each project has stable conversation links;
active selection never retargets a running client's data. Generic existing
desktop shortcuts are not claimed to use the new binding. Providers perform
their own sign-in in the machine profile; no auth files are read/copied/linked.

## Grounding/review

Read local provider/host/runtime/storage code and official Codex, Claude Code,
Gemini CLI and Grok Build session documentation. Source links are in plan §8.
Latest docs are not proof of the pinned Codex 0.163.0 schema. The grounded
code gaps include CWD-based workspace selection, in-memory drafts/events,
ignored SessionsPage, new-session-on-connect and missing Codex list/resume.

Session-os ground/gap-close used inherited-model agents because its named
model roles are unavailable. Final review found no blocking contradiction.
Review added complete native-artifact inventory, archive handling, fresh-local-
profile resume, exact-CWD/path rebasing, consistent profile selection for every
vendor operation, leases, named launcher lifetime and real offline behavior.
Standalone clients do not inherit dpl-roots guards; support cannot be declared
from a synthetic test or launch-time marker check alone.

## Handoff

The concrete new profile/link implementation is ready for operator review.
Session-os explicitly says halt for approval before execute. R292 product
scope is already confirmed; do not re-ask standalone scope. No code was started.
Storage-first R290 ordering is retained; ST5b is the next storage cut.

Uncommitted worktree docs: requirements, chat-native-program, external-reach
inventory, README, status, and new chat-project-storage plan. Preserve these.
Pre-existing untracked `Microsoft/` remains excluded. Parent remains
`wip/c1-paused`, bookkeeping only; do not stage `.worktrees/` or push that branch.
