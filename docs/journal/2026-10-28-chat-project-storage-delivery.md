# PC1a verification and delivery

The operator requested resume and push. The authorized isolated worktree
`.worktrees/portable-storage-st1` now contains commit `0b0468a` on
`feat/chat-project-storage`. Full `cargo green` passed (1,265 passed, zero
failed, six existing ignored), plus feature suites: window53 and host11.
The four final native baselines and detailed test evidence are committed in
`docs/proof/chat-project-storage/` in that worktree.

Native operation at 1440×900 and1100×700 verified project A/B/A, independent
drafts, restart and archived conversation reading while the provider is blocked.
Testing found two genuine problems: hidden main windows stopped servicing the
project worker, and provider activation hid read-only transcripts. Both were
fixed before final tests/captures. All task-owned UI processes exited gracefully.

Source ownership is split across the project archive crate, runtime archive,
native window project controls and app host coordinator. Immutable records,
checksummed commits, stale-writer detection and Save a copy preserve prior work.
Discovery uses bounded process output. Provider-native resume and standalone
profile links remain PC1b qualification; no support is claimed prematurely.

Push is running through the required pre-push gate. Next: remote verification,
PR, completed-success Windows and Linux lanes before merge, then rebuild only
the authorized isolated release. The primary checkout, library, provider homes
and credentials remain unchanged. Unrelated Microsoft/ and the earlier provisional
setup PNG remain untracked and unstaged; nothing was deleted.

## Delivery result

Main advanced to `855f674` (#304) during the pass. The status header was the
only textual conflict; it was reconciled preserving both PC1a and ST5a′. Merge
commit `0015536` passed the full local pre-push gate (1,268 passed, zero failed,
six ignored), then pushed successfully. PR305's exact-head run40787504593
completed SUCCESS for both green-windows and green-linux. PR305 was squash
merged as `bfc8e33dc45bd20c063506619f9fe40bc89b48a0` at 2026-10-29 01:11:09 UTC.

The isolated worktree is detached at that merged commit. Release app and Lottie
helper rebuild exited0 in2m36s; exe mtime2026-10-29T01:14:10.5416911Z and
embedded stamp `bfc8e33 · 2026-10-29 01:11z` verified directly. No other checkout
was switched or rebuilt. Product tracked files are clean; no task builds or UI
processes remain. PC1a is delivered; standalone/native-resume PC1b remains next.
