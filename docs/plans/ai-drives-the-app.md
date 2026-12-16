# AI drives the app: the approval primitive, one app-control server, and the AI views

**Status:** APPROVED 2026-12-06 through the approval card (round
`question-1796578697953-6968`), as written, with its three decisions: the
names (`dpl-grant`, a `grant` module in ColdLight's patterns,
`dpl-dev-drive`), the four scopes, and D0 before D1. Ruled order
2026-12-04: after A3, D1 then D2 then D3 then D4. Built on the golden
patterns (`.ai/patterns/`). Decisions for the work, not requirements.

## 1. Context

The operator wants to use DevPULSE through chat:
- Claude Code (through the devpulse plugin) and their own in-app chat should
  perform the app's actions, each approved;
- they want to see which AI subscriptions they have and what each can do;
- they want to dogfood DevPULSE to develop DevPULSE, code first, then video
  content;
- the UI should guide the AI with schemas for the minimal requirements, and
  with pre-mapped workflows for it to fill.

Decided 2026-12-01: the in-app AI may drive the app in the internal build
only, with each action approved. The customer build never has it.

## 2. Goal and non-goals

**Goal.** Every AI (Claude Code, Codex and Grok in the app's chat, and
later any AI) drives the operator's running app through one set of tools.
- Every action passes one approval and scoped-grant primitive: default
  block, then a UI interrupt, then a reversible, scoped grant.
- One view shows each AI the operator has and what it can do.
- Workflows carry schema'd minimal inputs that an AI fills and the operator
  approves.

**Non-goals.**
- The customer build. It never links any of this (the devtools gate proves
  it).
- Driving other desktop apps (F4: Windows UI Automation).
- New providers. AH2 owns "add any AI".
- Video workflows. D4 delivers code first; video follows on the same
  pattern.

## 3. Ground truth (read 2026-12-06 on `46ebef6`)

**The UI is already described in every build.**
- `egui_pilot_ai::install` runs in every build (`crates/app/src/main.rs:679`).
  It records every tagged widget as a semantic node: id, role, label,
  value, state, rect and actions (`crates/egui-pilot-ai/src/lib.rs:840-1036`).
- There are 268 `pilot_track` sites (chat 121, hubs 61, composer 31, shell
  23, others 32).

**Actions run in-process, in the devtools build only.**
- `egui-pilot-ai-runtime` turns each action into real egui input:
  - the executor is `action_batches` (`crates/egui-pilot-ai-runtime/src/lib.rs:2180-2346`);
  - it queues input through `queue_input`.
- Its only transport is stdio, to an app the runner launched itself
  (`crates/egui-pilot-ai-transport/src/lib.rs:146-276`). It cannot attach
  to a running app.
- Synthetic input is detectable, and privileged commands already refuse it
  (`crates/shell/src/lib.rs:2025`, `crates/chat/window/src/lib.rs:5188`).

**The seam runs in every build on `127.0.0.1:7341`, with no request check
at all** (`crates/seam/src/lib.rs:502-511`; then Known broken 19).
- It serves `/state`, `/command` (navigate, summon, render), `/signals`
  (SSE), `/comps`, `/comp` and `/render`. There are no widget commands.
- A navigate is drained by the shell each frame, but `publish_shell` never
  wakes the UI (`crates/fabric/src/lib.rs:1236`).

**The providers take no app tools today.**
- **Codex:**
  - It answers `item/tool/call` with "not supported"
    (`crates/ai/providers/codex/src/runtime.rs:1062-1091`).
  - `dynamicTools` is experimental: it is missing from the vendored
    schema's `ThreadStartParams`, and `initialize` sends no capabilities.
  - Its approvals reach the chat overlay already (allow once, allow for
    this chat, deny), through `register_provider_permission`
    (`crates/chat/window/src/lib.rs:2195-2272`).
- **Grok:**
  - It speaks ACP, and starts sessions with no MCP servers
    (`crates/ai/providers/grok/src/runtime.rs:970`).
  - Its permission requests reach the same overlay.
- `ProviderRuntime` (`crates/ai/core/src/adapter.rs:259`) has no tool,
  tool-call or tool-result type.

**Approvals today are scattered.** Each surface has its own approval:
- the chat overlay;
- the trust dialog (Read, Change and Run, kept in the project registry);
- per-provider permission modes (`chat/accounts.db`);
- two "never ask again" policy files;
- the coding AIs' card (`dpl-dev-fold`);
- two-tap confirms in the library, where "Dump" deletes.

No reversible, scoped grant exists, and "always" is passed straight to the
provider.

**Subscriptions are shown in four places, none of them whole** (five when
this was read; CS1, #385, deleted chat's More AIs tab on 2026-12-15):
- the shell's chip and Providers popup;
- the chat rail;
- the provider catalog (AI Providers), opened by the rail's Add an AI;
- the new-chat popup.

None shows installed, running and usage together, and usage reaches the
operator only as a card for each turn.

**Workflow intake is defined but never drawn.**
- `IntakeSpec` and `IntakeFieldKind` (`crates/workflows/src/lib.rs:59-101`)
  exist, and only `explainer()` has an intake.
- Nothing renders it (EX1-M3 is owed). The AI fills brainstorm items,
  never intake fields.

## 4. Design

### 4.1 D0: the foundations

1. **One AI home for the app.** The app's AI data moves from `.usr/.ai/`
   to `<account>/.userdata/.ai/` (decided 2026-12-06), in one migration:
   - copy, check, then rename (library pattern);
   - `Layout` gains it once;
   - `.usr` is retired.

   New AI data (grants, below) is written to the new home from day one, so
   D adds no new debt.
2. **The approval and scoped-grant primitive.** A new domain crate,
   egui-free (name proposed: `crates/grant`, `dpl-grant`):
   - **A request:** who asks (the AI and its host), the action, and what it
     touches.
   - **A decision:** allow once, or allow within a scope:
     - this chat session;
     - this project;
     - this action kind always.

     Or deny, with a note. The default is block.
   - **A grant** is a versioned document (`dpl.grant/1`) in
     `<account>/.userdata/.ai/grants/`. It is listed and revocable in one
     place, so every grant is reversible.
   - The fold round (`dpl.fold-round/1`) moves here from
     `dpl-chat-interactions`: a question with an example is one kind of
     request.
   - **The card painter** moves out of `dpl-chat-renderers` to a shared
     surface. Proposed: a `grant` module in `dpl-coldlight`'s patterns,
     the one support crate that chat, the hubs and the devtools all reach.
   - **Every approval surface consumes it:** the chat overlay, the trust
     dialog, the provider modes, the policy files and the coding AIs' card.
     Each move is listed in §5.
3. **The seam's request check** (closed the then Known broken 19):
   - a token per launch, written only to `<account>/.userdata/seam.json`;
   - a request without it is refused, and so is an Origin or Host that is
     not local;
   - `publish_shell` wakes the UI.

### 4.2 D1: Claude Code drives the app

- **One new seam route, `POST /pilot`, in the internal build only** (the
  devtools feature, until R312's `internal` lands). It carries a pilot
  command to the app's driver (`crates/app/src/drive.rs`):
  - a read (a snapshot in the pilot's agent projection, or the status)
    answers at once, even while a card is open;
  - a run of actions (click, fill, type, press, scroll, drag) is a grant
    request.
- **Every action is a grant request.**
  - The app shows the card, and nothing runs until it is allowed or a kept
    grant covers it.
  - Then the in-process runtime executes it through the same executor the
    tests use.
  - Input stays marked synthetic, so privileged commands keep refusing an
    AI.
  - The seam stamps each request with its deadline (15 minutes). The card
    shows the time left, flashes the window when it opens, and closes
    itself when the asker stops waiting.
- **One app-control MCP server**, a developer program (`crates/devtools/drive`,
  `dpl-dev-drive`). Its tools are `app_status`, `app_snapshot`, `app_act`
  and `app_navigate`. It speaks to the seam with the token. The plugin
  registers it (`.ai/.mcp.json`), and Cursor too.
- **The approval card for the coding AIs** (`dpl-dev-fold`) stays. The app's
  own card covers actions inside the app.

### 4.3 D2: the operator's own chat drives the app

- The same app-control server is handed to the chat's AIs as an MCP server:
  - **Codex:** through the `config` it already sends on resume, and on
    `thread/start`;
  - **Grok:** through ACP's `mcp_servers` on `NewSessionRequest`.
- Codex and Grok call the tools themselves, so no experimental
  `dynamicTools` is needed. Their own approval requests and the app's grant
  requests meet in one primitive.
- **Codex first, then Grok.** The fold round joins `InteractionContent` here
  (the owed row in `chat.md`).

### 4.4 D3: every AI the operator has, in one view

- **One "Your AIs" view.** It replaces the scattered partial views over
  the same data. For each AI it shows:
  - installed, running;
  - signed in (account and plan);
  - usage and limits;
  - can chat in DevPULSE;
  - can drive DevPULSE.
- It is built from the existing scan, presence, usage and roster.
  `ProviderCapability` gains installed, running and usage.
- **Where it lives:** the shell's Providers popup grows into it. The chat
  rail and the provider catalog link to it.

### 4.5 D4: pre-mapped workflows the AI fills

- **The intake form is drawn** (EX1-M3): each `IntakeField` is a schema'd
  minimal requirement (`IntakeFieldKind`).
- **The AI fills it** through one app tool (`workflow_fill`). Each fill is
  a grant request, and the operator approves before the run.
- **The first workflow is developing DevPULSE:** a milestone from plan to
  approval to build to gate. Video content follows on the same pattern.
- **Stages gain AI, app-driving and tools** (the owed row in
  `workflows.md`), each through the primitive.

## 5. Wiring (one milestone, one PR each)

**D0:**
1. **The `.userdata/.ai` migration:** `Layout`, copy, check, rename, then
   retire `.usr`. Update the patterns' owed rows.
2. **`dpl-grant`:**
   - the request, decision and grant documents;
   - its store in `.userdata/.ai/grants/`;
   - the fold round moved in, with the new-crate checklist.
3. **The card painter** in its shared home. `dpl-dev-fold` consumes it.
   (Amended 2026-12-06: the chat's approval overlay moves onto the card in
   D2, together with the provider approvals it shows (§4.3). Reworking it
   twice would cost the chat's UI two rounds of proof.)
4. **The seam's token and Origin check,** and the `publish_shell` wake.

**D1:**
1. The seam's `/ui` and `/act`, internal build only. `/act` goes through
   `dpl-grant` and the in-process executor.
2. `dpl-dev-drive`, the MCP server, registered for Claude and Cursor.
3. **Proof:** Claude reads the screen, asks, the operator allows, and the
   app acts.

**D2:**
1. Hand the server to Codex (`thread/start`, resume `config`), then to Grok
   (ACP `mcp_servers`).
2. The provider approvals meet the grant primitive.
3. The fold round joins `InteractionContent`.

**D3:** the "Your AIs" view, and `ProviderCapability`'s new fields.

**D4:** the intake form; `workflow_fill`; the DevPULSE-development workflow.

**The other approval surfaces move onto `dpl-grant`** one at a time, each
removing its old path in the same PR (one truth): the trust dialog, the
provider modes and the two policy files.

## 6. Proof (every milestone)

- **Unit tests:** colocated, on stand-ins. A stand-in seam, a stand-in
  provider and a stand-in operator, as in `dpl-dev-fold`'s tests.
- **The gate:**
  - the devtools gate proves the release build links none of D1–D2's
    internal code;
  - `cargo green` passes.
- **The real exe:** screenshots of every card and view at real `--window`
  sizes.
- **One live drill per milestone, with the operator:**
  - D1: Claude navigates and fills a field, each allowed in the app's card;
  - D2: Codex in the chat does the same;
  - D3: the view lists this machine's AIs truthfully;
  - D4: an AI fills an intake, the operator approves, and the run starts.

## 7. Risks

- **An AI acting on the operator's real library.** Default block, every
  action through the card, and grants listed and revocable in one place.
  Sources are never mutated, and a delete stays a two-tap confirm that
  synthetic input cannot complete.
- **The seam is open today.** D0 closes it before D1 adds anything to it.
- **The pilot runtime is a test harness.** It moves into the internal build
  as the executor, through its existing API. Its capture and baseline
  parts stay developer-only.
- **Codex's MCP config may change between CLI versions.** It is pinned
  (`PINNED_CLI_VERSION`), and the schema test fails on drift.
- **The migration touches real data.** It copies, checks, then renames, and
  is drilled on a copy of the operator's library before their own.

## 8. Evidence

- 2026-12-06: three read-only surveys:
  - the app-driving mechanics (the pilot runtime, the seam);
  - the provider tools and approvals (Codex, Grok, `ProviderRuntime`);
  - the subscription, approval and intake surfaces.

  Their file:line findings are in §3.
- 2026-12-06: Cursor's hooks docs (docs.grok.com), read for A3's guard.
- 2026-12-06, D0:
  - **The migration:** `Layout.ai` is `<userdata>/.ai` for a library and
    for drill roots alike. `ai_carry` copies each folder of an older home
    newest first (`.usr/.ai/<name>`, then `.userdata/chat`), checking byte
    for byte. The sources are untouched. Two `dpl-roots` tests cover it:
    the newer home wins a clash, and a later open never copies over.
  - **`dpl-grant`:** grants, scopes and the default-block gate (6 tests),
    and the fold round moved in with the `"schema"` form and offered
    scopes (9 tests). Its ceiling and census entries are in the audit.
  - **The card** moved to ColdLight's `patterns/grant.rs`, with scope
    buttons and "Approve with my changes", which the operator asked for
    2026-12-06. A live test card returned ask, answer, approve, with the
    operator's edited text as the approved answer (round
    `question-1796581364130-88256`).
  - **The seam:**
    - a token for each launch is written only to `.userdata/seam.json`;
    - a browser `Origin` or a non-loopback `Host` is refused;
    - `publish_shell` wakes the UI;
    - 3 new tests cover it.

- 2026-12-06, D1, on the dev run of `feat/d1-claude-drives`:
  - **Reads through the MCP server** (`dpl-dev-drive`): `app_status`
    returned the route and every hub; `app_snapshot` returned every tagged
    control with its id (the Shows rail, Coach, Home, Present).
  - **An action opened the in-app card** and nothing ran. Two live asks (a
    click on "DevPulse News", then on "Shows") went unanswered for 15
    minutes each. The first exposed a defect: the card stayed open after
    the asker gave up, so a late allow would have acted for no one. Fixed:
    each request carries its deadline, the card shows the time left,
    flashes the window, and closes at the deadline. The second ask closed
    itself on time ("the approval card expired before a decision").
  - **A second defect:** while a card was open, every other call waited
    behind it. Fixed: reads pass an open card; actions keep their order.
    Live, with a card open, `app_snapshot` answered in 0.2 seconds.
  - **Tests** (7 in the driver, 28 in the seam, 5 in the server, 8 in the
    transport): an allow sends exactly the asked run to the runtime; a
    refusal sends nothing and returns the operator's note; an expired call
    is dropped unanswered; a read passes an open card.

## Decisions for the operator (through the card)

1. **The names:** `dpl-grant` for the primitive, a `grant` module in
   ColdLight's patterns for its card, and `dpl-dev-drive` for the app-control
   server.
2. **The scopes offered:** once, this chat session, this project, and this
   action kind always.
3. **D0 before D1.** The migration and the seam check come first.
