# External-reach inventory — everything this repo reaches outside itself for

**Status:** RECOMMENDATIONS ADOPTED, each revisitable — 2026-10-10 (operator,
asked for answers: *"what the fuck whatever fine"*). Rows are acted on only
inside the pass that owns them; rows whose recommendation is "Decide" stay
open until a pass needs them, then come back as a named question.
Authored 2026-10-10.
**Rule (operator, 2026-10-10):** *"every fucking thing you are reaching outside
of this repo for better be identified and I will confirm if wrong like chat"*.

Nothing below is relied on for new work until its row is marked **CONFIRMED**.
A row marked **REJECTED** becomes a removal item. Every row is ground-truthed
against `main` (`14d083d`) plus the uncommitted tree on 2026-10-10; "branch"
means the unmerged `origin/feat/providers-carousel`.

Answer by number: e.g. "confirm 11, 14; reject 1, 2, 3; 4 = D:\localdev\devpulse_alpha".

---

## A · Other repos / projects (dependencies or borrowed designs)

**2026-10-25 ST1 confirmation:** the operator authorized reading the approved
untracked `docs/plans/portable-storage.md` from `D:/projects/devpulselabs`
and implementing in an isolated checkout under `D:/localdev/devpulselabs`.
The source checkout's code and operator data are not modified by this cut.
This confirmation is scoped to that read and the isolated implementation.

**Portable-storage reach CONFIRMED** by the ST approval recorded in R289:
write executable-adjacent `roots.toml`; read `library.json` at the last path
and the same relative path on drive letters/mount points; create the marker
in an explicitly selected linked library; use a linked library outside the
program folder. ST1 implements the resolver and bounded checks; ST2 owns
periodic polling while disconnected. Parent/CWD discovery (row 29) and
composer/ViziWiz production OS-temp writes (row 31) are removed in ST1.

| # | Reach | Evidence | Today | Recommendation |
|---|---|---|---|---|
| 1 | **chatmaton** (formerly `automaton`, `mato-*` crates) as the AI "kernel" DevPULSE would depend on via git | `docs-history-2026-10-12:docs/plans/unified-ai-kernel-automaton-merge.md` (Decisions A/B/C), `docs-history-2026-10-12:docs/journal/2026-08-11-unified-ai-kernel.md` | Docs only — no Cargo dep, no code | **Rejected.** Both docs were deleted; the native chat plan replaced them. |
| 2 | **Shippin** control plane / entitlement contract; Shippin `NAMING-AND-SSOT` "seat" definition | merge plan §5.4, §6; branch `crates/seat/src/lib.rs:10,19,77` | Docs on main; code on branch | **Reject.** |
| 3 | Branch `feat/providers-carousel` (23 commits): `crates/seat`, `crates/ai-core`, kernel-boundary gate, chat-as-coworkspace, brainstorm-per-seat | `git log origin/main..origin/feat/providers-carousel` | **Merged** (R300, 2026-12-15): 10a #376, 10b #377, 10c #378 and the record merge 10d. `crates/seat` and `crates/ai-core` were not taken (row 2; A1). | Done. The retired merges closed on 2026-12-15 (#366–#383): all 16 `retired/*` tags are ancestors of main. The local tag `retired/providers-carousel` remains as the proof (`git merge-base --is-ancestor`). |
| 4 | The **old app** as read-only reference and source of law (ADR-009/010, signalkind) | `AGENTS.md` (the laws and the reference list), `.ai/skills/port-capture`, `slide-catalog-pass`, ~15 plans | Docs say `C:\localdev\devpulse labs` / `D:/localdev/devpulse labs` — neither exists. **Found by exact name at `D:\localdev\review-archive\devpulse labs`** (full TS/TanStack/Tauri source + `.git`, HEAD `98babf4`; skills wrongly call it "build output only"). Other look-alikes never named in docs: `devpulse_alpha`, `DEVPULSE-ALPHA-2026`, `platform_devpulse` | **Confirm** the review-archive path; fix CLAUDE.md, AGENTS.md and the skills. |
| 5 | **Clyffy** as an in-app persona: pinned "house session" chat row, provider id `"clyffy"` | `crates/app/src/chat.rs:164,1642-1664,2359-2435`; `crates/chat/window/src/lib.rs:163,701-712,2469-2524`; `crates/ai/profiles/src/lib.rs:17,181`; `docs-history-2026-10-12:docs/plans/providers-presence-and-the-brain.md:222-269` | In app; inert ("sends arrive with the next slice") | **Decide:** is Clyffy part of DevPULSE chat? |
| 6 | "DevPulse platform" capture-share spec: forks `EonsofStupid/{str0m,scap,cortex}`, Qortex, Council, Turso control layer | `docs/design/wiredfront-capture-share-spec.md:1-40,104-111,238-247` | DRAFT, "do not implement" | **Decide** (likely park). |
| 7 | A2UI / AG-UI message vocabulary (Google, CopilotKit) | `docs/plans/operator-coach-a2ui.md:19-25`; `docs-history-2026-10-12:docs/plans/brainstorm-and-clyffy-drive-capture.md:38-64` | Vocabulary only | **Decide.** |
| 8 | ComfyUI node-graph concepts | `docs/plans/wiredfront-workflows-program.md:158-169`; `docs-history-2026-10-12:docs/design/adr-010-workbench-assembly.md` | Program | Confirm (recorded as your directive). |
| 9 | Vendored INTO the repo: ColdLight tokens (from the prior repo), Lucide 1.27.0, 13 OFL fonts, Phosphor | `crates/coldlight/build.rs:4-6`; `assets/lucide/`, `assets/fonts/` | In-repo, embedded | Confirm (no runtime reach). |
| 10 | Vendored Codex app-server JSON schema (`codex-cli 0.146.0-alpha.3.1`) | `crates/ai/providers/codex/schema/` | Test-only | Confirm. Note the version gate rejects 0.146 (see 11). |

## B · External programs the app launches

| # | Reach | Evidence | How it is found today | Recommendation |
|---|---|---|---|---|
| 11 | **codex** CLI | runtime/activation `codex/src/activation.rs:538-634`; presence `app/src/presence.rs:47` | Runtime: depot (SHA-verified). **Presence + sign-in: bare name on PATH, full env.** Version gate `>=0.145,<0.146` rejects 0.146 | Confirm as a subprocess; one resolution (depot) for every use. |
| 12 | **grok** CLI (ACP `agent stdio`) | `grok/src/lib.rs:568-731`; `grok/src/runtime.rs:98-139`; presence | Runtime: depot. Presence: PATH | Same as 11. |
| 13 | **grok agent → any program** it names (ACP `terminal/create`) | `grok/src/terminal.rs:74-90` | Agent-chosen command from PATH; env cleared to an allow-list, plus agent-supplied vars; cwd jailed | **Decide:** allow, gate behind approval, or disable. |
| 14 | **claude**, **cursor-agent**, **gemini** CLIs | specs in `providers/{claude,cursor,gemini}/src/lib.rs`; `presence.rs:47,165` | PATH only (presence + sign-in); no runtime | **Decide** which providers chat must support (feeds the chat plan). |
| 15 | **ffmpeg** | `engine-capture`, `engine-media`, `video`; injected `app/src/main.rs:1571-1592` | Depot; never PATH | Confirm. |
| 16 | **pdftoppm** (Poppler) | `composer/src/import.rs:91-99` | Depot, **falls back to PATH** | Confirm; remove the PATH fallback. |
| 17 | **dpl-lottie-render** (our own helper, ThorVG) | `lottie/src/lib.rs:56-68` | env `DPL_LOTTIE_RENDER` → beside exe → **PATH** | Confirm; drop PATH. |
| 18 | **dpl-coach-overlay** (our own helper) | `hubs/coach/src/lib.rs:72-90` | env → beside exe → **PATH** | Confirm; drop PATH. |
| 19 | **Chrome / Edge / Chromium** | `engine-browser/src/lib.rs:52-120` | System installs, ProgramFiles, PATH, `/snap` — **never the depot's chromium**. Not linked into the app (browser-cli + tests) | **Decide:** depot-only, or system browser allowed. |
| 20 | **After Effects** `aerender` / `AfterFX` | `engine-ae/src/lib.rs:145-193` | Located in ProgramFiles; never spawned; not in app | Decide (park?). |
| 21 | Linux coach: `xdotool`, `kill`, `.desktop` `Exec=` apps, hardcoded `gnome-calculator` fallback | `coach-runtime/src/linux_interact.rs:29,158`; `linux_lifecycle.rs:28-30,65,278-280` | PATH; linked into the app on Linux | Decide. |
| 22 | **Placebo spawns** (uncommitted 10-09 work): bare `ffmpeg` / `dpl-lottie-render` with no args on every "activate"; `cmd /C exit 0` fallback | `crates/proc/src/process_manager.rs:121,193,239-246` | Recorded on `main` by retired merge 11 (R300); the placebo code was not taken, and a real supervisor replaced it (`dpl_proc::supervised`, retired-merges §4d) | Done. |

## C · Vendor-owned and user locations read or written

| # | Reach | Evidence | Today | Recommendation |
|---|---|---|---|---|
| 23 | Read `~/.codex/sessions` and `~/.claude/projects` at boot (history catalog) | `app/src/main.rs:1486-1530` | Read-only, jailed, size-limited | Decide (feeds chat plan). |
| 24 | `--ai-backfill` reads the same via `HOME` only | `app/src/main.rs:32-38` | **Finds nothing on Windows** (catalog uses `USERPROFILE`) | Fix or remove. |
| 25 | Provider CLI homes reached through env passthrough (`CODEX_HOME`, `GROK_HOME`, `APPDATA`, `USERPROFILE`, …) | `codex/src/activation.rs:636-670`; `grok/src/lib.rs:695-731` | Auth stays in the vendor's profile | Confirm (the app never holds the login). |
| 26 | `eguipilotai install-agent` **writes** into `~/.codex`, `~/.claude`, `~/.cursor` | `egui-pilot-ai-cli/src/main.rs:360-398` | CLI only | Decide. |
| 27 | `engine-ae` rewrites Adobe prefs in `%APPDATA%` (with backup) | `engine-ae/src/lib.rs:319-395` | Not in app | Decide (park?). |
| 28 | Composer Browse roots: every drive letter, `~/Videos`, `~/Downloads`, …; reference-mode imports create **symlinks** to outside files | `composer/src/browse.rs:225-300`; `composer/src/import.rs:185-231` | In app | Confirm or restrict. |
| 29 | Content/asset root search walks **up to 4 parent dirs, then CWD** | `engine-capture/src/lib.rs:196-229`; `video/src/lib.rs:324-365` | Can resolve outside the portable folder | **Fix:** beside-exe or explicit flag only. |
| 30 | Provider working directory and file-jail root = **process CWD** | `app/src/main.rs:990` | Varies with how the app is launched | Fix in the chat plan (explicit project root). |
| 31 | OS temp dir used (`dpl-comp-render-*`, `dpl-viziwiz-freeze.png`) despite the `.userdata/temp` rule | `composer/src/lib.rs:5782`; `viziwiz/src/editor.rs:50` | In app | Fix. |

## D · Network

| # | Reach | Evidence | Today | Recommendation |
|---|---|---|---|---|
| 32 | `https://api.x.ai/v1/images/generations` and `/v1/chat/completions` with `XAI_API_KEY` (imagine + brainstorm suggestions) | `chat/imagine/src/lib.rs:17-29,267-385`; ADR-011 | In app (ureq + rustls) — contradicts `README.md:25` "never holds an API key" | **Decide.** |
| 33 | Agent seam HTTP server **127.0.0.1:7341, on by default**, POST `/command`, `/comp` | `crates/seam/src/lib.rs` (`guard`); `crates/app/src/main.rs` (`dpl_seam::spawn`) | In app | **Decided 2026-12-06** (plan `ai-drives-the-app` D0): a token for each launch, written only to `.userdata/seam.json` with the bound port; a browser `Origin` or a non-loopback `Host` is refused. |
| 34 | Coach daemon 127.0.0.1:7843 | `coach-daemon/src/main.rs:150-231` | Separate binary | Decide. |
| 35 | System default browser opened for device login (`accounts.x.ai`) and setup docs | `chat/browser-auth/src/lib.rs:16,69`; `app/src/chat.rs:1475-1482` | In app | Confirm. |

## E · OS integration inside the app

| # | Reach | Evidence | Recommendation |
|---|---|---|---|
| 36 | **System-wide input hook** (`rdev::listen`) installed on the first ViziWiz frame, plus a synthetic Ctrl+Shift+9 (`rdev::simulate`) | `engine-steps/src/lib.rs:529-600`; `viziwiz/src/lib.rs:1063-1078`; `app/src/main.rs:1800,1816` | Decide. |
| 37 | Screen capture (xcap/DXGI) and audio devices (ffmpeg dshow/pulse) | `engine-capture/src/lib.rs` | Confirm (core feature). |
| 38 | AT-SPI / X11 (Linux coach crates linked into the app) | coach-inventory/fabric/runtime | Decide. |

## F · Heavy engines running in-process (vs. "deps as subprocesses")

| # | Engine | Pulled by | Recommendation |
|---|---|---|---|
| 39 | turso 0.7 (SQLite-compatible + tantivy + mimalloc; **sync-engine crates in the graph**) | `dpl-index`, `ai/accounts`, `ai/profiles` | Decide. |
| 40 | fjall (estate), parquet/arrow (ledger) | `dpl-estate`, `dpl-ledger` | Decide. |
| 41 | rav1e (AVIF), libwebp (C) | `engine-media`, `engine-capture` | Decide (ffmpeg could own encoding). |
| 42 | agent-client-protocol + async stack (~99 crates) | `dpl-ai-grok` only | Decided by the chat plan. |
| 43 | ureq + rustls + ring | `dpl-ai-imagine` only | Follows 32. |

## G · Build, CI, depot, infrastructure

| # | Reach | Evidence | Recommendation |
|---|---|---|---|
| 44 | Estate runners: Proxmox VM 119 `dpl-win`, LXC 121 `dpl-linux` on **server1** (`ssh.clyffy.ai`) | `.github/workflows/green.yml:64,118`; `docs/runbook/ci-runners.md` | Confirm (both online 2026-10-10). |
| 45 | **Nightly runs on GitHub-HOSTED runners** (`windows-latest`, `ubuntu-latest`, `ubuntu-24.04-arm`) — metered on a private repo | `.github/workflows/nightly.yml:29,97,184` | Decide (move to estate or keep). |
| 46 | Tool depot source: `C:\localdev\dptools-deps` and `sources.local.toml` | `dptools-deps/README.md:20`; `sources.example.toml` (`C:/private-tools/...`) | **RESOLVED in C0:** the depot is at `D:\projects\dptools-deps` (row 56). Staged into `target/release/dptools-deps`; the exe logs `verified embedded ffmpeg/pdftoppm resolved`. |
| 47 | sccache `D:\sccache` (absent) and `/root/.cache/sccache` on server1 | `docs/runbook/sccache-shared-build-cache.md` | Decide. |
| 48 | **Repo visibility contradiction**: CLAUDE.md says PRIVATE (2026-08-07); README, product-vision, nightly.yml, release-contract §5.4 say PUBLIC | `CLAUDE.md:80-91`; `README.md:148-170`; `release-contract.md` §5.4 | Confirm PRIVATE; fix the docs. |
| 49 | EguiPilot CI Dockerfile pins Rust 1.92.0; repo pins 1.97.1 | `ci/`; `rust-toolchain.toml` | Fix. |
| 67 | **The private forge lane on the platinum server.** The Incus container `dpl-ci-linux` runs `cargo green` for pushes to the private Forgejo repo `hades/devpulselabs` (in the VM `forge-ci`), reached over the tailnet. THE checkout pushes there through its `forge` remote and `.githooks/pre-push`, with a repository-scoped token in Windows Credential Manager. The container downloads apt packages, rustup and the Forgejo runner (sha256-checked from code.forgejo.org). The VM `dpl-ci-windows` (Windows 11 Pro from the operator's ISO on platinum) runs the Windows lane. Its installers come from GitHub (Git for Windows, LLVM), static.rust-lang.org (rustup) and aka.ms (VS Build Tools), and its runner is built from the Forgejo runner's tagged source with go.dev's Go, each pinned or signature-checked. | `docs/plans/forge-ci.md`; `.forgejo/workflows/green.yml`; `docs/runbook/forge-runner-bootstrap.sh`; `docs/runbook/ci-runners.md` "Forge CI" | **Approved 2026-12-03 by prompt.** Push-only, never a GitHub mirror. |

## H · Agent tooling and stale paths

| # | Reach | Evidence | Recommendation |
|---|---|---|---|
| 50 | **SessionStart hook injects an outside transcript**: `.claude/ledger/last-session.txt` points at a **GitHub Copilot** session file under `C:\Users\jessa\.copilot\session-state\…` | `crates/xtask/src/ai/hook.rs` (since A1, `plans/ai-folder.md`) | **Confirm**: since A1 the start feed reads only a transcript that the same host's own hooks recorded in `.ai/ledger/`, and `.claude/settings.json` runs no hooks, so another tool can no longer record one. |
| 51 | Codex sandbox repair notes, probe file, and a second plan ledger `.plan/` (untracked) | the untracked `2026-10-08-codex-sandbox-repair.md` plan note (no longer on disk in either clone, checked 2026-10-12); `docs/proof/codex-sandbox-probe-*.txt`; `.plan/` | Reject (not product); remove with 22. |
| 52 | Agent definitions/skills naming external models and missing skills (`clyffy-plan`, `clyffy-verify` not present) | `.ai/agents/*.md` (Claude's models); `.ai/cursor.json` (Cursor's models). Since A1 no skill names `clyffy-plan` or `clyffy-verify`. | Decide the models. |
| 53 | **Stale absolute paths**: the checkout is `D:\localdev\devpulselabs`, but docs say `C:\localdev\devpulselabs`; sibling worktrees `C:\localdev\{dpl-main,devpulselabs-fx,dpl-lane-lucide,automaton}`; `/home/hades/…`, `/home/wardenop/…`, `/root/dev/devpulselabs` | `CLAUDE.md:11`; `AGENTS.md:81`; ~12 plans; journals | Fix CLAUDE.md/AGENTS.md now; historical journals stay as history. |
| 54 | Tests that assert on machine-local vendor history (`~/.claude/projects`, `~/.codex/sessions`) | `tests/eguipilotai/chat-local-histories.toml:13`; `platform-sees-providers.toml:9` | Decide (feeds chat plan). |

## I · Found during C0 (2026-10-10, drive-wide search)

| # | Reach | Evidence | Recommendation |
|---|---|---|---|
| 55 | **A second clone of this repo at `D:\projects\devpulselabs`.** Same origin, on `main` at `14d083d`. Its exe was built **Oct 2**, newer than this clone's Sep 27 exe before C0. It has its own staged depot and a `sources.local.toml` still pointing at the dead `C:/localdev/dptools-deps`. CLAUDE.md says "There is no other worktree"; that is false. | `D:\projects\devpulselabs\target\release\devpulselabs.exe`; `…\dptools-deps\sources.local.toml` | **RESOLVED 2026-10-10 — operator: `D:\projects\devpulselabs` IS THE checkout.** It holds the operator's library (`content/`, 62 files / 150 MB). The `D:\localdev\devpulselabs` clone (empty library) is not used; C0's first PR was authored there and is corrected here. This clone's `sources.local.toml` now points at `D:/projects/dptools-deps`. |
| 56 | **The operator's Central Supply Depot is at `D:\projects\dptools-deps`** (`artifacts/windows-x86_64/`: chromium 150.0.7871.129, codex 0.145.0-alpha.18, ffmpeg 8.1.2, gemini 0.54.4, grok 0.2.112, pdftoppm 26.02.0). It moved from `C:\localdev\dptools-deps`. | this clone's `dptools-deps/sources.local.toml` (gitignored) now points here; staged into `target/release/dptools-deps` and SHA-verified | Confirm. Resolves row 46. |
| 57 | gemini 0.54.4 in the depot is a **Node.js bundle** (`bundle/*.js`). Running it means a Node runtime, which is not a DevPULSE tool id. | `D:\projects\dptools-deps\artifacts\windows-x86_64\gemini\0.54.4\` | Decide in chat pass C5 (bundle Node in the depot, or not). |
| 58 | Another copy of the old app at `D:\projects\devpulse labs` (origin `EonsofStupid/vibe-flow`, HEAD `98babf4`, the same commit as the review-archive copy in row 4). | `git -C "D:\projects\devpulse labs" log -1` | Decide which copy is the read-only reference (C0 points docs at the review-archive copy). |
| 59 | Your OpenAI Codex desktop app runs its own `codex app-server` daemons (0.162.1, `~/.codex/packages/…`). These are separate from DevPULSE's depot codex. "ChatGPT is open" (R21) means *that* app is signed in, not necessarily the depot CLI. | process list 2026-10-10 | Informs C2's plain-words sign-in states. |
| 60 | **Google's Antigravity CLI (`agy`)**, the default Gemini participant (R281). It is sourced into the depot as the unmodified binary and driven in Google's documented headless mode (`-p`, stream-json) on the operator's AI Pro/Ultra quota. Its credentials stay in `agy`'s own cache, from the operator's interactive sign-in. Also its fallback: **Gemini CLI on a paid Gemini API key** funded by Developer Program credits. | [headless docs](https://antigravity.google/docs/cli/headless/); [terms §6](https://antigravity.google/terms); `docs/requirements.md` R279–R281 | **Confirmed by the operator 2026-10-18** ("Both, subscription first"). The residual risk under §6's broad wording is disclosed in the provider panel. |
| 61 | **A build's program folder is its project** (ST1b): an exe at `<project>\target\{release,debug}\` whose `<project>\Cargo.toml` exists keeps `roots.toml` and `library\` in `<project>` | `docs/plans/portable-storage.md` §4.7 | Two fixed levels, no walk | **Ruled** 2026-10-26 (R291: "stored inside the project properly"). |
| 61 | **The operator's own Codex install, `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`** (`codex.exe` + `codex-code-mode-host.exe`, 0.163.0 on 2026-10-20). CW1 READS it only to offer "Update Codex": nothing runs from there. Adoption first has Windows verify OpenAI's Authenticode signature on every file ("OpenAI OpCo, LLC"), probes the version, and checks the build's own protocol schema, then copies it into the depot. | `Get-AuthenticodeSignature` (Valid, OpenAI OpCo); SHA-256 equal to GitHub's published `rust-v0.163.0` digests (`2692c8c7…`, `07f3869f…`); `crates/ai/providers/codex/src/adoption.rs` | Adopted 0.163.0 into the central depot (row 56: `artifacts/windows-x86_64/codex/0.163.0`) and into `target/debug` and `target/release` | Confirm: adopting from the vendor's own install, signature-checked, is the update path (R278). |

---

## Project chat activation — R292 (grounded 2026-10-27)

These implementation reaches were authorized when the operator resumed the
reviewed design. The operator confirmed that the normal setup offer includes
supported standalone AI apps and automatic project-based organization (R292).
Exact provider paths and link ownership still need qualification.

| # | Reach | Evidence | Status |
|---|---|---|---|
| 62 | Read supported AI installation/version/status evidence on the current Windows or Linux computer and associate the result with qualified adapters | R290/R292; `chat-native-program.md` §4.7; existing `app/src/presence.rs` status probes | Requirement recorded. Exact new discovery locations and probes must be enumerated in the execution plan; existing launch qualification still applies. |
| 63 | Persist chat data in an operator-selected working project and create/switch an owned activation link, including supported standalone AI session storage outside DevPULSE | R292; `chat-native-program.md` §4.7 | Standalone-client scope and automatic project organization confirmed by the operator. Exact paths, link ownership, concurrent writers and restoration must be specified per supported client before execution; no host links or provider folders changed. |
| 64 | New machine-local project bindings/provider profiles under `%LOCALAPPDATA%/DevPULSE/chat` or `${XDG_STATE_HOME:-~/.local/state}/devpulse/chat`; new conversation-only links into `<workspace>/.devpulse/chat/providers/`; project-bound named Codex launch entry | `chat-project-storage.md` §§3–5 | Authorized reviewed design. PC1a implements bindings and project archives; PC1b qualifies provider profiles/links and the standalone entry. Existing provider homes remain intact. Provider owns login/auth in the local profile; no credential read/copy/link. All native conversation artifacts, leases, fresh-profile resume and offline behavior must qualify before support is advertised. |

## GF0 standards mapping — authorized execute, 2026-11-02

| # | Reach | Evidence | Status |
|---|---|---|---|
| 65 | Read pinned Open Workflow1.0.3 and Arazzo1.1.0 specification/schema files from their official hosts and vendor schemas for offline local mapping tests | the GF0 mapping pass (its plan is in git history); R296 adoption assessment | Authorized as necessary grounding for the operator's execute instruction. Source URLs, hashes and licenses retained with vendored schema data. No runtime fetching, new service, host recording, outbound messages or standards submission. |
| 66 | PostgreSQL 18.7 Windows x64 binaries from the official download host (`get.enterprisedb.com/postgresql/postgresql-18.7-1-windows-x64-binaries.zip`, 389,515,503 bytes, sha256 `ead0bbc27fb678fa24dcf86b738981323042abd073c744103bf7f3aed23f9a33`, PostgreSQL Licence), and pgvector 0.8.7 source (`github.com/pgvector/pgvector`, PostgreSQL Licence) to be built against it. Runs as a subprocess of the app, listening on this computer only | R312; `internal-build.md` §3.6 | **Retired 2026-12-08** by BE-C: replaced by Postgres 19.0 (row 70) in the app, the hosted Windows lane and the forge. The zip stays in the depot's artifacts store, which is the operator's. |

## The backbone — signed off 2026-12-06

Signed off through the approval card with the backbone plan
([`backend-postgres.md`](backend-postgres.md) §7, round
`question-1796594574496-91396`). BE3's Dragonfly image and `redis` crate
are signed off the same way and get their rows when BE3 brings them in.

| # | Reach | Evidence | Status |
|---|---|---|---|
| 67 | The `pgvector/pgvector:pg18` container image from Docker Hub (Postgres 18.7 with pgvector 0.8.7; PostgreSQL Licence), pinned by its index digest `sha256:38681dc6eaf55308e2a4c6de392d131652dcfac70e1263e35cd9b5ea3fe39782` (linux/amd64 and linux/arm64) | `backend-postgres.md` §3.1, §3.8 (BE0, BE1) | **Retired 2026-12-08** by BE-C: DevPULSE runs its own Postgres 19 (row 70), and the hosted Linux lanes use the official `postgres:19` image. The records moved off the `devpulselabs-pg` container once and were checked; the container is left for the operator to remove. |
| 68 | The `postgres` crate 0.19 (rust-postgres, MIT or Apache-2.0) and the 16 packages it brings: `tokio-postgres`, `postgres-protocol`, `postgres-types`, `fallible-iterator`, `hmac`, `md-5`, `stringprep`, `unicode-bidi`, `unicode-normalization`, `unicode-properties`, `whoami`, `wasite`, `wasi`, `cmov`, `ctutils`, `objc2-system-configuration` | `crates/backend/Cargo.toml`; `Cargo.lock` | In use, by `dpl-backend` only (the ceiling in architecture §2). No TLS feature: the backend is reached on this computer only. Its `with-uuid-1` feature (BE2) maps the records' ids. |
| 69 | The `uuid` crate 1 with its `v7` feature (MIT or Apache-2.0), already in the lock through other crates | `Cargo.toml` (workspace); `crates/backend/Cargo.toml` | In use, by `dpl-backend` (BE2): every record's id is a UUIDv7 made by the app. |
| 70 | PostgreSQL 19.0 for Windows x64 from the official download host (`get.enterprisedb.com/postgresql/postgresql-19.0-1-windows-x64-binaries.zip`, 68,546,993 bytes, sha256 `bc397f1e58f018e364262074c2e9d960f6169e7436892dbe6e73313d1bb201ff`, PostgreSQL Licence), staged as the depot tool `postgres` (only `bin`, `lib`, `share` and the licence); and the official `postgres:19` image (`sha256:4ea94de574c17f0372722806c949757050fbb1cd7648410fe45d6bba275cc00e`, amd64 and arm64) for the hosted Linux lanes | `backend-postgres.md` §3.9 (BE-C, approved 2026-12-08, round `question-1796771571835-55380`) | In use. The app starts it from the depot on `127.0.0.1` only; upgrades go through `sources.local.toml` and `update-tool-deps`. The hosted Windows lane and the forge's Windows runner fetch the same zip by its sha256. |
| 71 | This computer's list of libraries: `%LOCALAPPDATA%\DevPULSE\libraries.json` (Linux: `$XDG_STATE_HOME/devpulse/libraries.json`) | `organize-code-and-data.md` §4.4 (M8, approved 2026-12-08, round `question-1796775325960-60332`) | In use since M8 (#356). The app writes it each time a library opens outside a seam: ids, names, accounts and paths only, no secrets. It never travels with the library and is never in git. |
| 72 | The `windows-sys` crate 0.101 (MIT or Apache-2.0; 0.61 until the 2026-12 dependency refresh), with its `Win32_Foundation`, `Win32_Security`, `Win32_Storage_FileSystem` and `Win32_System_Diagnostics_Debug` features | `portable-storage.md` §4h (ST5c, approved 2026-12-10); `crates/volume/Cargo.toml`; `architecture.md` §2, §3 | In use once ST5c lands, by `dpl-volume` alone and only on Windows: it reads a folder's file ID and its drive's serial, lists this computer's drives, and opens a folder by its ID. Nothing is written and nothing leaves this computer. The audit allows `-sys` links only in the named FFI crates. |
| 73 | The `rfd` crate 0.18 (Rust File Dialogs, MIT), with `default-features = false` and its `xdg-portal` feature: the operating system's own open, save and folder dialogs | pass `open-and-browse`, #386 (approved by the operator 2026-12-16, "yes"); `crates/app/Cargo.toml` | In use by `dpl-files` only (since pass `files-once`; the app and every surface reach it through that crate), to let a person open, save a copy as or choose a folder instead of typing a path. On Windows it opens the system's folder dialog through the `windows-sys` 0.61 the lock already had; on Linux it asks the desktop portal, so no GTK is linked. It reads nothing itself: it returns the folder the person chose. |
| 74 | **Codex 0.180.0 from OpenAI's official GitHub release** (`openai/codex` `rust-v0.180.0`, the latest stable on 2026-12-23): `codex-x86_64-pc-windows-msvc.exe` (sha256 `1ced3037c27ab68bd7e53e7ef5801293fea743ec7474b6318d2788c8d0bbf9a2`), `codex-code-mode-host-…exe` (`117cfe45…`), `codex-exec-server-…exe` (`967a30b8…`), downloaded once by hand with `gh release download` | Each sha256 equal to GitHub's published digest; Windows: Valid, "OpenAI OpCo, LLC"; `cargo xtask adopt-tool codex` (signature, version, the build's own protocol) | In use (A3, operator rulings "Official downloads" and "Newest stable", 2026-12-25): `artifacts/windows-x86_64/codex/0.180.0` in the central depot (row 56), staged into `target/debug`, `target/release` and `C:\DevPULSE Test`. |
| 75 | **Grok Build 1.0.116 from xAI's official download** (`https://x.ai/cli/grok-1.0.116-windows-x86_64.exe`, the build `https://x.ai/cli/stable` names; 196,649,616 bytes, sha256 `e99f48bc783ee5e0e1f07bb8be2b2501b95f51a877d8b62f21669f4a05940310` computed here). xAI publishes no checksum for it (`.sha256` answers 404) | Windows: Valid, "X Corp."; `grok version` 1.0.116; `agent stdio` answers `initialize` with ACP protocol 1; `cargo xtask adopt-tool grok` | In use (A3, the same rulings): `artifacts/windows-x86_64/grok/1.0.116/grok.exe`, staged into the same three depots. The installer scripts `x.ai/cli/install.ps1` and `x.ai/cli/unified/install.ps1` were read to find the download, never run. |
| 76 | **The operator's own Grok install, `%USERPROFILE%\.grok\bin\grok.exe`** (or `GROK_BIN_DIR`; 1.0.100 on 2026-12-25), and again row 61's Codex install: each is asked `version` once at startup to offer "Update to <version>" when it is newer than the depot's, and adopted only through "Update Grok" / "Update Codex" | `dpl_ai_grok::adoption` and `dpl_ai_codex::adoption` (`newer_installed`, `installed_grok`, `installed_codex`); the catalog's Grok `installs` entry | In use (A3). Nothing else runs from either folder. |

The one-time YAML-to-JSON conversion used the official `nodeca/js-yaml` 4.1.0
distribution in ignored `target/`; its source and checksum are recorded with the
schemas. It is a preparation tool, not an application or Cargo dependency.

## Log

- 2026-10-10 — authored from three read-only sweeps (code, docs/CI, chat code)
  plus in-session spot checks of rows 11, 13, 30, 33.
