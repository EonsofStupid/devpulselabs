# Project chat execution — 2026-10-28

The operator resumed the reviewed design, then explicitly requested push.
Implementation is in the authorized isolated worktree on
`feat/chat-project-storage` from `e60c140`. Parent remains bookkeeping only;
the operator's primary checkout and provider homes remain untouched.

PC1a now has a dedicated egui-free project owner, immutable delta/checkpoint
journal, marker checks, stale-writer refusal, copy-only recovery, runtime
archive and native project controls. Host wiring selects provider CWD from
the project, autosaves drafts/events, saves before switching/sending, refuses
unsafe close and keeps restored native sessions read-only. A std-only bounded
output helper now serves presence and named Codex/Grok discovery probes.

Focused logic tests passed. The full gate caught test-fixture child cleanup
lint, now fixed and rechecked. Real native setup exposed two additional bugs:
root-only IO polling froze setup when the main window was hidden; blocked
provider state hid saved conversations. Both fixes have source/regressions,
with window/host tests and the devtools debug rebuild running at handoff.
The task is not yet pushed; CURRENT.md holds exact sessions/logs and next steps.

Native fixture `target/pc1a-native-20261028` contains only synthetic data. A
draft was visibly entered and saved to revision2, and the app exited normally.
Continue with hidden-main setup, A/B/A, restart, two-size captures, then full
green/commit/push/PR/double-green merge and isolated release rebuild.

PC1b remains separately qualified: native list/resume, new machine-local
profiles with conversation-only links, and a named standalone launch entry.
Read-only review found rollout-path fields absent from the pinned request
schema despite descriptive prose, response schemas missing, unbounded runtime
line reads, incomplete process-tree cleanup and Linux adoption qualification
outstanding. These do not justify claiming standalone portability now.
