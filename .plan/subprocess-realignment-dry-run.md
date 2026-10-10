# Subprocess realignment — dry-run execution map

Date: 2026-10-09  
Mode: DRY RUN (plan only; no runtime code changes in this document pass)

Execution status (after operator approval):
- 2026-10-09: **Phase A completed**
- 2026-10-09: **Phase B completed**

## 1) Why this pass exists

The current subprocess story is partially realigned (video/lottie/proc), but
the repo still has multiple direct subprocess ownership seams and inconsistent
lifecycle behavior. This plan defines a full, clean execution order so we edit
existing code surgically and converge on one honest model.

## 2) Ground truth inventory (existing code, already in repo)

### Core subprocess lifecycle surface
- [crates/proc/src/process_manager.rs](D:/localdev/devpulselabs/crates/proc/src/process_manager.rs)
- [crates/proc/src/lib.rs](D:/localdev/devpulselabs/crates/proc/src/lib.rs)

### Media/runtime ffmpeg seams
- [crates/video/src/lib.rs](D:/localdev/devpulselabs/crates/video/src/lib.rs)
- [crates/video/src/clip.rs](D:/localdev/devpulselabs/crates/video/src/clip.rs)
- [crates/engine-media/src/lib.rs](D:/localdev/devpulselabs/crates/engine-media/src/lib.rs)
- [crates/engine-capture/src/lib.rs](D:/localdev/devpulselabs/crates/engine-capture/src/lib.rs)
- [crates/app/src/main.rs](D:/localdev/devpulselabs/crates/app/src/main.rs)

### Lottie helper seam
- [crates/lottie/src/lib.rs](D:/localdev/devpulselabs/crates/lottie/src/lib.rs)

### Other process ownership seams (not all same lane, but must be explicitly classified)
- [crates/app/src/presence.rs](D:/localdev/devpulselabs/crates/app/src/presence.rs)
- [crates/chat/providers/codex/src/activation.rs](D:/localdev/devpulselabs/crates/chat/providers/codex/src/activation.rs)
- [crates/chat/providers/codex/src/runtime.rs](D:/localdev/devpulselabs/crates/chat/providers/codex/src/runtime.rs)
- [crates/chat/providers/grok/src/lib.rs](D:/localdev/devpulselabs/crates/chat/providers/grok/src/lib.rs)
- [crates/chat/providers/grok/src/runtime.rs](D:/localdev/devpulselabs/crates/chat/providers/grok/src/runtime.rs)
- [crates/coach-runtime/src/linux.rs](D:/localdev/devpulselabs/crates/coach-runtime/src/linux.rs)
- [crates/coach-runtime/src/linux_interact.rs](D:/localdev/devpulselabs/crates/coach-runtime/src/linux_interact.rs)
- [crates/coach-runtime/src/linux_lifecycle.rs](D:/localdev/devpulselabs/crates/coach-runtime/src/linux_lifecycle.rs)
- [crates/coach-daemon/src/main.rs](D:/localdev/devpulselabs/crates/coach-daemon/src/main.rs)

### Architecture law this pass must obey
- [docs/design/architecture.md](D:/localdev/devpulselabs/docs/design/architecture.md)

## 3) Scope boundary for this execution wave

### In scope (execute now)
1. Normalize capability lifecycle for **media + lottie + capture** seams.
2. Remove duplicated lifecycle behavior where multiple crates own ffmpeg in
   ad-hoc ways.
3. Keep errors explicit (no silent fallback shims).
4. Keep call-site behavior stable for UI/UX.

### Explicitly out of scope (separate lane unless operator requests)
1. Chat provider runtime transport redesign.
2. Coach daemon/runtime process protocol changes.
3. Any DataFusion/ledger schema changes.

## 4) Execution plan (file-by-file, existing-code first)

## Phase A — lock capability contract before more rewiring

Files to edit:
- [crates/proc/src/process_manager.rs](D:/localdev/devpulselabs/crates/proc/src/process_manager.rs)
- [crates/proc/src/lib.rs](D:/localdev/devpulselabs/crates/proc/src/lib.rs)

Planned edits:
1. Clarify lifecycle transitions for `activate/start/idle/stop` so state does
   not drift between `Ready` and `Idle`.
2. Add tests for repeat activation, repeated idle, and failure-path cleanup.
3. Keep API shape stable to avoid broad churn in caller crates.

Done criteria:
- Proc tests fully describe intended idempotency and error behavior.

## Phase B — unify ffmpeg ownership across media crates

Files to edit:
- [crates/engine-media/src/lib.rs](D:/localdev/devpulselabs/crates/engine-media/src/lib.rs)
- [crates/engine-capture/src/lib.rs](D:/localdev/devpulselabs/crates/engine-capture/src/lib.rs)
- [crates/video/src/lib.rs](D:/localdev/devpulselabs/crates/video/src/lib.rs)
- [crates/video/src/clip.rs](D:/localdev/devpulselabs/crates/video/src/clip.rs)

Planned edits:
1. Ensure every ffmpeg spawn path activates capability before spawn attempt.
2. Ensure every terminal path idles capability (success, failure, early return).
3. Keep per-domain spawn arguments local; move only lifecycle ownership.
4. Remove lifecycle duplication where same behavior is open-coded in multiple
   places.

Done criteria:
- No ffmpeg spawn path in these files bypasses the capability lifecycle.

## Phase C — unify lottie helper behavior with same lifecycle guarantees

Files to edit:
- [crates/lottie/src/lib.rs](D:/localdev/devpulselabs/crates/lottie/src/lib.rs)

Planned edits:
1. Keep open/export on same activation/idle semantics.
2. Audit all early-error paths for child cleanup (READY parse, IO/read errors).
3. Preserve current caller API.

Done criteria:
- No orphaned helper child across error/early-return paths.

## Phase D — app-level domain intent wiring

Files to edit:
- [crates/app/src/main.rs](D:/localdev/devpulselabs/crates/app/src/main.rs)
- (only if required by call flow) relevant direct callers under
  [crates/composer/src/](D:/localdev/devpulselabs/crates/composer/src)
  and [crates/slides/src/](D:/localdev/devpulselabs/crates/slides/src)

Planned edits:
1. Keep init path as capability path injection only.
2. Move actual activation closer to domain entry points (preview/edit/render),
   rather than app boot.
3. Keep boot cheap and idle.

Done criteria:
- Dependencies are configured at boot but activated only by use.

## Phase E — hard audit pass (existing code, no hand-waving)

Files to inspect/edit only when failing:
- [crates/app/src/presence.rs](D:/localdev/devpulselabs/crates/app/src/presence.rs)
- [crates/chat/providers/](D:/localdev/devpulselabs/crates/chat/providers)
- [crates/coach-runtime/src/](D:/localdev/devpulselabs/crates/coach-runtime/src)
- [crates/coach-daemon/src/main.rs](D:/localdev/devpulselabs/crates/coach-daemon/src/main.rs)

Planned edits:
1. Classify each subprocess seam as either:
   - intentionally direct (session-specific command execution), or
   - capability-managed (longer-lived external capability).
2. For any misclassified seam, schedule follow-up migration in a separate,
   bounded cut.

Done criteria:
- Every remaining `Command::new` seam has an explicit ownership rationale.

## 5) Verification plan (after each phase)

Targeted checks after each phase:
1. `cargo test -p dpl-proc -p dpl-video -p dpl-lottie`
2. Add `-p dpl-engine-media -p dpl-engine-capture` when those phases land.

At end of wave:
1. `cargo green` once targeted tests are green.
2. If UI-facing behavior changed, run real screenshot harness for touched
   routes.

## 6) Risk controls

1. No broad catch/silent success fallbacks.
2. No dependency-graph broadening unless required.
3. No unrelated refactor in same commits.
4. Keep changes in coherent slices with reversible blast radius.

## 7) Commit slicing plan

1. Proc contract + tests
2. Engine-media/capture lifecycle alignment
3. Video/clip lifecycle alignment follow-up (if needed after phase B)
4. Lottie cleanup + lifecycle hardening
5. App/domain activation intent wiring
6. Audit-only classification commit (if no code change, docs/plan update only)

## 8) Definition of done for this wave

1. Media/lottie/capture subprocesses are lifecycle-managed with explicit
   activation + idle behavior.
2. Domain behavior stays stable.
3. Remaining direct process seams are classified and justified.
4. Plan log updated with exact file actions for every execution cut.
