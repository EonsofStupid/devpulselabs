# Plan ledger

This folder tracks the active engineering plan for the current workstream.

Principles:
- Plan before code.
- Author the real system, not a temporary shortcut.
- Keep one source of truth for the plan.
- Record every file created, moved, renamed, or directly edited.
- Prefer clean structure and obvious boundaries over hidden compatibility layers.
- Surface import and lifecycle errors early during pre-release.

Workflow:
1. Capture the real subsystem and current evidence.
2. Write a concrete plan here with scope, deliverables, and risks.
3. Execute the smallest approved slice.
4. Update this folder as the plan changes.
5. Record every file action in the changelog below.

## Current focus

This pass focuses on the subprocess and dependency lifecycle for external tools, especially media/render helpers, and on authoring the architecture so capability ownership, lazy startup, and process supervision are obvious and maintainable.

## File action log

- 2026-10-09: created [.plan/README.md](.plan/README.md)
- 2026-10-09: created [.plan/subprocess-lifecycle-plan.md](.plan/subprocess-lifecycle-plan.md)
- 2026-10-09: updated [docs/design/architecture.md](docs/design/architecture.md) to state the pre-release boundary and error-surfacing rule.
- 2026-10-09: added the first execution slice in [crates/proc/src/process_manager.rs](crates/proc/src/process_manager.rs) and exposed it via [crates/proc/src/lib.rs](crates/proc/src/lib.rs).
- 2026-10-09: wired domain lifecycle activation/idle through [crates/video/src/lib.rs](crates/video/src/lib.rs), [crates/video/src/clip.rs](crates/video/src/clip.rs), and [crates/lottie/src/lib.rs](crates/lottie/src/lib.rs) and fixed the helper READY-header failure cleanup path.
- 2026-10-09: added dry-run execution map in [.plan/subprocess-realignment-dry-run.md](.plan/subprocess-realignment-dry-run.md) covering full existing-code subprocess alignment before further runtime edits.
- 2026-10-09: executed Phase A+B from the dry-run map across existing code in [crates/proc/src/process_manager.rs](crates/proc/src/process_manager.rs), [crates/engine-media/src/lib.rs](crates/engine-media/src/lib.rs), and [crates/engine-capture/src/lib.rs](crates/engine-capture/src/lib.rs).
