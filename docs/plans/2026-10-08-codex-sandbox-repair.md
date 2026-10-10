# Codex sandbox startup repair

Scope: restore command execution for this workspace; preserve project content and security boundaries.

Evidence: sandbox logs for October 7 and 8 report Windows error 32 opening the Codex cua_node runtime node_repl.exe for an ACL update. Elevated workspace reads succeed. Eight processes using that exact runtime were observed on October 8. Workspace write ACL application succeeded in the October 7 log.

Plan:
1. Stop only processes whose executable path matches the exact locked Codex node_repl.exe runtime. This resets those runtime sessions; do not terminate the app server or project processes.
2. Retry an ordinary sandboxed workspace read and a unique create/read probe without changing existing content.
3. Record results. If startup still fails, inspect the new log before any further repair. Do not disable the sandbox or broaden workspace ACLs.

Status: startup repair verified on 2026-10-08. Stopped eight processes using the exact locked runtime. Ordinary sandboxed PowerShell then exited successfully, read this plan, created and read a unique workspace probe, and ran git status. Probe: docs/proof/codex-sandbox-probe-74e01e7f-062b-4002-a229-b32199154dbc.txt.

Remaining observed configuration issue: git status warns that C:/Users/jessa/.config/git/ignore is permission denied under the sandbox. Git status still exits successfully. This repair does not claim that warning is fixed or that the Rust project builds.
