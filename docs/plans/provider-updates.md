# Chat works again: Codex and Grok brought up to date (A3)

Pass of the chat program (`chat-native-program.md` §4.3.6, A3 "the update
path"; order R283 step 1). Operator rulings 2026-12-25: "Chat first" (ahead
of M5b; Claude, A4, is the next pass), "Official downloads" (the depot's
new Codex and Grok come from each vendor's official release), "Newest
stable" (the versions pinned) and "Yes, scratch library" (chat-window
captures, one at a time).

## 1. Context

On 2026-12-25 the operator reported "claude and codex are not working". A
real turn on this laptop showed the causes:

- **Codex.** The depot pins Codex 0.163.0. The operator's own Codex is
  0.177.4, and their `~/.codex/config.toml` chooses `gpt-6.2-astra`. Through
  the depot copy the server refuses that model: "The 'gpt-6.2-astra' model
  is not supported when using Codex with a ChatGPT account"
  (`model_not_found`, `model_not_in_accessible_catalog`). The local copy also
  warns "Model metadata for `gpt-6.2-astra` not found". The same turn through
  0.177.4, with the same settings and sign-in, answered "ok".
- **The offer to update never fires.** `plain_failure`
  (`crates/app/src/chat.rs:5011`) recognises only the older wording
  "requires a newer version of codex". This wording passes through as the
  chat's message, which blames the account and offers nothing.
- **Grok.** The depot pins 0.2.112; the operator's is 1.0.100 (stable is
  1.0.116). The activation gate admits only `>= 0.2.112, < 0.3.0`
  (`crates/ai/providers/grok/src/lib.rs:39-41`), so 1.0 is refused as is.
  1.0.100 still speaks ACP protocol 1 over `--no-auto-update agent stdio`
  (handshake checked). `grok models` says "You are not authenticated": the
  operator must sign in once.
- **Claude** has no live chat at all (A4, not built). Next pass.

Nothing tells the operator that a vendor copy has moved past the depot's.

## 2. Goal and non-goals

Goal: a real message works in the real app through Codex and through Grok,
and when the operator's installed copy moves ahead again, the app says so
and offers Update before a turn fails.

- Codex 0.163.0 → **0.180.0** and Grok 0.2.112 → **1.0.116**, the newest
  stable releases (operator's choice; installed are 0.177.4 and 1.0.100).
- The failure that means "this copy is too old" offers Update Codex.
- A provider whose installed copy is newer than the depot's shows
  "Update available" with an Update button, for Codex and Grok.
- Grok gets the same proven adoption path Codex has (`adopt-tool grok`, the
  in-app Update Grok).

Non-goals: Claude (A4, next pass); Gemini; in-app downloads from the
internet (the in-app Update adopts the operator's installed, signed copy, as
A3 rules; this pass's downloads are made once, by hand, for the depot);
native resume.

## 3. Ground truth (read 2026-12-25)

- Depot inputs: `dptools-deps/sources.local.toml` → the store at
  `D:\projects\dptools-deps\artifacts\windows-x86_64\{codex\0.163.0,grok\0.2.112}`.
  Staged copies: `target\debug`, `target\release`, `C:\DevPULSE Test`.
- Codex tooling that exists: `cargo xtask adopt-tool codex <exe>` (OpenAI
  signature on every file, version, the build's own schema covers
  `METHODS_USED`, `NOTIFICATIONS_MAPPED`, `SERVER_REQUESTS_HANDLED`),
  `cargo xtask vendor-schema codex <exe>`, `cargo xtask update-tool-deps
  <root>`; in the app, "Update Codex" (`chat.rs:5050`, `adoption::adopt`),
  reached only from `VersionUnsupported`.
- Official Codex: GitHub `openai/codex` releases (`rust-v0.180.0` is the
  latest stable, 2026-12-23), assets `codex-x86_64-pc-windows-msvc.exe`,
  `codex-code-mode-host-…exe`, `codex-exec-server-…exe`, each with a
  GitHub-published sha256 digest. The installed 0.177.4 `codex.exe` is
  byte-for-byte the release asset (same size). Signed "OpenAI OpCo, LLC".
- Official Grok: `https://x.ai/cli/grok-<version>-windows-x86_64.exe`;
  `https://x.ai/cli/stable` names 1.0.116. xAI publishes no `.sha256` for
  it (404). The installed 1.0.100 is signed "X Corp." (0.2.112 was signed
  "X.AI LLC").
- Pins to move: `PINNED_CLI_VERSION` / `MINIMUM_VERSION`
  (`codex/src/runtime.rs:44`, `activation.rs`), Grok `QUALIFIED_VERSION` and
  `EXCLUSIVE_MAXIMUM_VERSION`, presence words (`ai/host/src/presence.rs`),
  catalog notes (`ai/core/catalog/devpulse.json:12,139`).
- Also found: `run_ai_backfill` (`crates/app/src/main.rs:36`) reads only
  `HOME`, which Windows does not set, so the cost backfill finds nothing on
  a normal launch.

## 4. Design

### 4.1 Downloads, once, into the operator's store
- Codex: `gh release download rust-v0.180.0 -R openai/codex` for the three
  x86_64 Windows exes; each sha256 must equal GitHub's digest; renamed to
  the installed names (`codex.exe`, `codex-code-mode-host.exe`,
  `codex-exec-server.exe`) in a new folder, then `adopt-tool codex` proves
  it and writes `artifacts\…\codex\0.180.0` and the sources entry.
- Grok: download the 1.0.116 exe from x.ai; no vendor checksum exists, so
  it must carry a valid "X Corp." signature, report 1.0.116 and complete the
  ACP handshake; `adopt-tool grok` writes
  `artifacts\…\grok\1.0.116\grok.exe` and the sources entry.
- The old versions stay in the store (it is the operator's).
- `update-tool-deps` on all three staged depots.

### 4.2 Codex moves to 0.180.0
`vendor-schema codex`; bump the two pins; run the census tests; map or list
(Unused + reason) every new notification and server request they name.

### 4.3 Grok moves to 1.0
- `QUALIFIED_VERSION` 1.0.116, the range `>= 1.0.116, < 2.0.0`.
- Signatures: "X Corp." accepted, "X.AI LLC" kept (older builds).
- Presence words re-read from 1.0.116's `grok models` (signed out: "You are
  not authenticated."; signed in: read after the operator's sign-in).
- A Grok adoption module beside Codex's (`grok/src/adoption.rs`): signature,
  version, ACP handshake (protocol 1, `loadSession`); `adopt-tool grok`;
  "Update Grok" in the app.

### 4.4 Saying it before it fails
- `plain_failure`: a Codex `model_not_found` that follows the local warning
  "Model metadata for … not found", or arrives while a newer installed copy
  exists, becomes "This Codex is too old for the model your settings choose.
  Choose Update Codex, then try again." with the Update action.
- At presence time, an installed vendor copy newer than the depot's makes
  the provider "Update available: <installed> (DevPULSE has <depot>)" with
  Update. Reads the vendor's `--version` only.

### 4.5 Ride-along
`run_ai_backfill` uses `USERPROFILE` on Windows, as
`local_chat_history_catalog` does.

## 5. Wiring
`dptools-deps/sources.local.toml` (gitignored) · `crates/ai/providers/codex`
(schema, pins, census) · `crates/ai/providers/grok` (pins, adoption) ·
`crates/ai/host/src/presence.rs` · `crates/ai/core/catalog/devpulse.json` ·
`crates/app/src/chat.rs` (failure words, Update Grok, Update available) ·
`crates/app/src/main.rs` (backfill home) · `crates/xtask/src/main.rs`
(`adopt-tool grok`) · `docs/plans/external-reach-inventory.md` (rows for
the two official downloads and the installed Grok) · `docs/status.md`
(known broken 11 and 17 rewritten).

## 6. Proof
- Unit: census on 0.180.0; Grok version range; presence words; the new
  failure sentence from the real 2026-12-25 error JSON; Update available.
- Real turns on this laptop, in the dev run on a scratch library: Codex
  answers; Grok signs in (operator) and answers.
- Update proven end to end once: a scratch depot holding 0.163.0, Update
  Codex, the turn then works; a refusal against a deliberately wrong build.
- Shots of the chat window at 1100×700 and 1600×1000 (with the operator's
  OK for captures).
- `cargo green`; release exe rebuilt; `C:\DevPULSE Test` refreshed.

## 7. Risks
- Codex 0.177.4's protocol may have moved further than the census expects;
  the census names every change.
- Grok has no published checksum; its signature, its version and its
  handshake are the checks available.
- 0.180.0 and 1.0.116 are newer than the operator's installed copies, so
  the first real turn proves they read the operator's settings.
- `grok login` in 1.0 may have changed its device-code words
  (`grok/src/lib.rs:578`); checked during the sign-in.

## 8. Evidence
(filled at landing)
