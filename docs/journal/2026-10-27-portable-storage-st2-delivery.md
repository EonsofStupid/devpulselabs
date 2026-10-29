# Portable storage ST2 follow-through — delivered

The user's execute instruction initially resumed from ST1. Refreshing
upstream showed ST1b (#299), ST2a (#300) and ST2b (#301) already merged.
Both ST2 PRs had completed Windows/Linux SUCCESS checks. The pass therefore
reviewed the landed work and fixed two concrete persistence gaps.

PR [#302](https://github.com/EonsofStupid/devpulselabs/pull/302) merged as
`45ac4f2f99044da5aaaa5e4e5891e6eac24d1427` after both required CI lanes
completed successfully. Reviewed feature commit:
`87e767ca9332b379bd49f0e5922bff9c624b0658`. The merged source tree is identical.

## Result

- Failed Chrome preset persistence keeps the saved snapshot unchanged;
  the current choice retries when storage returns. Repeated attempts are
  skipped while roots already reports unplugged.
- The app's shared estate receives a per-instance library write guard.
  Open, mutations, explicit flushes and reopen check it. A newly resolved
  directory cannot authorize old database handles; a refused reopen keeps
  the current handles/cache. No dependencies or data formats changed.
- Four regression tests cover preference retry, denied estate creation,
  preserved state on refusal, and rebased paths refusing old handles.

The guard covers estate API calls and explicit flushes, not Fjall background
work already accepted. Existing documented ST2 limits remain unchanged.
No new physical USB or native reconnect drill is claimed; this follow-through
changes persistence logic, with no UI layout change. Existing ST2 native
proof remains committed in the product checkout.

## Evidence and artifact

Local cargo green and the mandatory pre-push gate passed: **1,212 tests,
zero failures, six existing live-tool drills ignored**. Formatting, Clippy,
docs/status, structure and contracts passed. Release smoke rendered 16,616
shape pixels, 10,634 text pixels and all 60 export frames.

CI run `40538948499`: Linux passed in **1m32s**; Windows in **6m16s**.
The merge command rechecked both COMPLETED SUCCESS states and matched the
reviewed head before merging.

The authorized isolated checkout
`D:/localdev/devpulselabs/.worktrees/portable-storage-st1` is detached at
merged `45ac4f2`. Normal app and Lottie helper release rebuild passed.
The exe's timestamp advanced to **2026-10-27 17:35:22.7842784 UTC**;
its embedded build stamp was verified as **45ac4f2 · 2026-10-27 17:33z**.

Executable: `.worktrees/portable-storage-st1/target/release/devpulselabs.exe`
(69,344,256 bytes). SHA-256:
`CFA74264898F8D1F0703F09C76700752F2C568DE93D0335EF8DC2FBC05F55BC3`.
Logs in that worktree's target: `st2-followthrough-green.log`,
`st2-followthrough-push.log`, `st2-followthrough-ci.log`, `st2-main-build.log`.

Tracked worktree files are clean. Pre-existing untracked `Microsoft/` remains
excluded. No task build or watch process remains active. The original
checkout remains `wip/c1-paused`, holding bookkeeping only; never stage its
untracked `.worktrees/` directory or push that unrelated branch. The primary
checkout, operator library and primary release were untouched by this pass.

## Next

ST5 Locations is the next approved product pass. The operator's migration
and physical USB check remain their own actions. Do not repeat ST1/ST2.
