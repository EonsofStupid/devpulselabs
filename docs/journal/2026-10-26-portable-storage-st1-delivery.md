# Portable storage ST1 — delivered

PR [#297](https://github.com/EonsofStupid/devpulselabs/pull/297) merged after
both required CI lanes completed successfully. Feature commit `0312847`;
merged main `9ab0c8abc0701d880ff382aab47f9076c5607b61`.

Product checkout: `D:/localdev/devpulselabs/.worktrees/portable-storage-st1`,
now detached at the merged-main commit. Its tracked files are clean; the
untracked `Microsoft/` directory is PowerShell's generated module cache and
was excluded from the commit. The parent stays on `wip/c1-paused` and holds
only session bookkeeping plus its pre-existing local settings. Do not stage
the parent's untracked `.worktrees/` entry or push that unrelated branch.

## Result

- `dpl-roots` owns executable-adjacent `roots.toml`, `library.json` identity,
  imported/linked library selection, bounded alternate-drive checks, typed
  account/library ids and the nested account/common layout.
- Native first launch offers the library choice before stores open. Invalid
  or unavailable configuration blocks startup with Retry/Quit; it never
  silently creates a replacement library.
- Consumers use the new owner. Composer state writes under `.userdata`,
  common cache/temp stays with the library, and `xtask stage-roots` is
  exclusive and does not mutate the linked library. Existing data migration
  was not performed.

## Evidence

Final local `cargo green` and the pre-push gate passed: 1,187 tests, zero
failures, six existing live-tool drills ignored; Clippy, architecture/docs
audits, release build and renderer smoke passed. Smoke produced 16,616 shape
pixels, 10,634 text pixels and all 60 export frames. The final root engine
has 20 passing Windows tests, including the Windows drive-prefix fix.

Twelve debug/release captures were inspected at logical 1440x900 and
1100x700. Native Windows accessibility invoked the actual imported-library
button, verified matching config/marker ids and the ring folders, and
proved startup handed off to the main app in the same process. Only test
processes were closed. The configured compact WiredFRONT control's existing
footer overflow is documented; its layout was not changed in ST1.

Report and images:
`.worktrees/portable-storage-st1/docs/proof/portable-storage-st1/REPORT.md`.
CI run `40326238132`: Linux passed in 2m5s; Windows passed in 12m7s.

After merge, the normal app and Lottie helper were rebuilt from merged main.
The executable's mtime advanced to **2026-10-26 13:18:33 UTC**; its build
stamp is **9ab0c8a · 2026-10-26 13:14z**. Final executable:
`D:/localdev/devpulselabs/.worktrees/portable-storage-st1/target/release/devpulselabs.exe`.
SHA-256: `F3FF3B7AEB00A3E4241751FC7DC1681904499BEC3D7FF0F91B05C672F35258B7`.
Build log: `target/st1-main-build.log` in that worktree. The merged source
tree is identical to the tested feature commit. No task processes remain.

The operator's `D:/projects/devpulselabs` checkout was read only for the
approved plan and instructions. Its executable and existing library remain
untouched. The user explicitly authorized the isolated implementation;
do not re-ask that approval.

## Next

ST1 is complete. ST2 owns live unplug detection, periodic reconnect, store
lifetimes and retained edits. Then ST5 Locations, ST3 relocation, and ST4
accounts/existing-data migration, following the approved storage plan.
