# AI: one home for the coding AIs, golden patterns, and the fold dialog

**Status:** APPROVED 2026-12-02 by prompt. Decision (a) of 2026-12-01 (see
`status.md`). The operator's answers:
- the split A1 → A2 → A3 and the §4.1 layout;
- `AGENTS.md` is the one contract;
- the dialog is a chat card plus a small window;
- the ledgers are an overview plus one per group (§4.2b), instead of the
  single ledger first proposed;
- a live view of them is added as A4, after the dialog.

**Amended 2026-12-03 by prompt** ("do it", to the devtools proposal): the
devtools boundary in §4.0. Developer-only code lives in `crates/devtools/`,
is shaken out of release builds, and the gate proves it. That moves the fold
dialog's program to `crates/devtools/fold` and adds A5.

**Amended 2026-12-04 by prompt** (the operator asked for the approval card
first: whenever the coding AI needs approval, a separate visual card opens to
review and approve). The card moves ahead of the patterns, so the ten pattern
approvals run through it:
- A2 is now the devtools gate and the approval card. The card's program is
  the first devtools crate, and the gate is what proves it stays out of the
  release build.
- A3 is now the golden patterns, approved through the card, then the
  requirements guard.
- The card also answers Claude Code's own permission prompts (§4.5b).

**Amended 2026-12-14 by prompt** (the operator: the hooks are slow, and each
AI subscription should have its own; answered "right after #366, before
merge 2"). **A1b** fixes A1's hooks (§4.2c):
- every hook calls the built program, not cargo;
- Codex becomes the third host, with its own `.codex/hooks.json`.

These are decisions for the work, not requirements; nothing here adds to
`requirements.md`.

Six milestones, one PR each, merged on the local gate (R296, R304):

- **A1, one home.** Claude Code and Cursor load the project's AI setup from
  `.ai/`: one copy of each skill, agent and hook, and one loop. The ledgers
  are an overview plus one per group. Chats are saved by code into
  `.ai/chat/`.
- **A1b, hooks at the program's speed, and Codex as the third host.** Every
  hook of every host calls the built program directly. Claude Code
  (terminal and VS Code), Cursor and Codex each get their own hook file,
  generated from `.ai/`.
- **A2, the devtools gate and the approval card.** The devtools boundary
  (§4.0) lands with its gate. The fold dialog (§4.5) is the first crate in
  `crates/devtools/`, and it also answers the host's permission prompts
  (§4.5b).
- **A3, golden patterns, then the requirements guard.** One short pattern
  per major boundary, built on the adopted rule *code defines kinds, data
  declares instances*, each approved through the card. The census law in
  `design/architecture.md` is amended to match. The guard closes the PR and
  never lands without the card.
- **A4, the ledger view.** A live window, built from the same chat cards,
  shows what the AIs are doing:
  - an overview, plus one tab per group;
  - AI-to-AI exchanges as threads.
- **A5, devtools in one place.** The developer-only crates that exist today
  move into `crates/devtools/` (§4.0). Nothing changes behaviour.

`.ai/` at the repo root is the coding AIs' setup for this codebase. It is
not the app's own AI data, which lives in each account's `.userdata/.ai/`
(the operator's ruling of 2026-12-06; still `.usr/.ai/` from R311 M7 until
its migration pass). The two are never mixed.

## 1. Context

On 2026-12-01 the operator decided that everything to do with the coding AIs
lives under `.ai/`, and loads from there:
- the Claude and Cursor setup;
- the golden patterns, one per major boundary, written so that new files and
  folders land in boring, predictable places;
- the saved chats, which code names and saves automatically. Saving costs no
  tokens, and git ignores the chats.

The same decision adds two pieces:
- **an edit-and-fold dialog.** It shows the question and choices on the left
  and an editable example on the right. The AI folds the operator's edits
  into one version, then executes. Every round is kept as data.
- **a deterministic guard.** It refuses a requirements edit unless a
  confirmed "Record this as a requirement?" step carries the exact text. The
  guard never ships before the dialog.

Also decided that day:
- the pattern rule is adopted (`status.md`, "The pattern rule");
- a throwaway proof comes first. It passed on 2026-12-02 (§3).

## 2. Goal and non-goals

**Goal.** One folder holds every instruction, skill, agent and hook the
coding AIs use. Claude Code loads it as a plugin. Cursor reaches it through
thin pointers that code generates and the gate checks. Both hosts run one
loop and write the same ledgers, which a live view shows. Patterns say where
each new kind or instance goes. A requirements edit needs proof that only
the operator can produce.

**Non-goals.**
- **Moving the hardcoded instances to data.** A2 lists them as standing
  exceptions; each is removed by its own pass:
  - the AI catalog, by AH2;
  - the painters, by M3–M5;
  - the workflows, the depot ids and the pinned test lists, each by its own
    plan.
- **The AGENTS.md change that lets the in-app AI drive the app** (internal
  build only, each action approved). It lands with the internal build (R313),
  where the seam gets its request check.
- **Splitting `requirements.md`.** That is (c). The guard covers the file and
  the folder that (c) will make.
- **The app's own chat and its library data** (`.userdata/.ai/`), and the
  EguiPilotAI agent installer, which writes into the user's home folders.
- **Pruning old plans and journals** (Known broken 20).

## 3. Ground truth (read 2026-12-02 on `b9370fe`)

**Today's setup is two copies of one loop.**
- `.claude/`:
  - `settings.json` registers SessionStart, PreCompact and SessionEnd, which
    run `.claude/ledger/*.sh` (sh, using jq when present);
  - 8 skills, 3 agents;
  - the ledger `ledger.jsonl`, ignored by git.
- `.cursor/`:
  - `hooks.json` runs sessionStart, preCompact and stop through
    `.cursor/hooks/*.sh` (bash calling python3);
  - the signals go to `docs/ops/signals.jsonl`, which **is committed**;
  - 2 rules, which already point at docs;
  - the `session-os` skill;
  - the same 3 agents.
- The two copies of each agent differ only in model. The two `session-os`
  skills differ only in their description and agent paths.

**Cursor already runs both copies.** Per Cursor's docs (cursor.com/docs
308-redirects to docs.grok.com, read 2026-12-02):
- every matching hook from `.cursor/hooks.json` and `.claude/settings.json`
  runs, with nothing de-duplicated. So each Cursor session runs the baseline
  check twice and writes two ledgers;
- Cursor also loads skills from `.claude/skills/` and agents from
  `.claude/agents/`, so it sees `session-os` twice;
- the Claude import can be turned off only per user, not per project;
- imported hooks map Edit and Write to Write, and Bash to Shell. Exit 2
  blocks;
- every hook receives `transcript_path`;
- a rule's `@file` mention is read on demand, not inlined.

**Throwaway proof (2026-12-02, scratchpad; the user's plugin config was
restored).**
- `.ai/` worked as a Claude Code plugin root holding its own marketplace
  (`.ai/.claude-plugin/`).
- The committed settings reached it by a relative path (`extraKnownMarketplaces`
  `./.ai`, plus `enabledPlugins`). The first session registers it; it loads
  from the second, in place.
- The plain project-settings route needs each person to trust the folder
  once. That is documented, not run.
- Cursor cannot load `.ai/` as a plugin. It reads plugins only from the
  user's home or a git marketplace.

**Claude Code facts used here** (official docs, 2026-12-01):
- a plugin carries `skills/`, `agents/`, `hooks/hooks.json` and `.mcp.json`;
- `${CLAUDE_PLUGIN_ROOT}` is its folder;
- PreToolUse can return allow, deny or ask, and "ask" still prompts in auto
  mode. A per-hook `if` takes one permission rule;
- SessionEnd's budget is 1.5 s by default, configurable up to 60 s;
- an MCP tool call may wait for a person for 30 minutes, and progress
  notifications reset that clock;
- a plugin's skills are named `<plugin>:<skill>`.

**Code to reuse.**
- **The MCP shape.** `crates/egui-pilot-ai-cli/src/main.rs:407` is a
  hand-rolled MCP stdio server (protocol `2025-06-18`), with a test that
  pins its bounded tool list. The fold dialog's server copies that shape. No
  MCP crate is in the workspace.
- **The interaction cards.** `dpl-chat-interactions`
  (`crates/chat/interactions/src/lib.rs:60`) holds the declarative card
  kinds: Notice, Approval, RouteResult and ArtifactPreview. There is no
  question-with-example kind yet.
- **Timing.** A warm `cargo xtask baseline check` takes 1.35 s on this
  machine.

**What else names these folders.**
- `AGENTS.md:55-56` and `:84`;
- `CLAUDE.md` (its "Default ops" line);
- `docs/ops/definition-of-done.md:79-82`, which names a `.claude/hooks/` that
  does not exist;
- `.gitignore:26-30`, whose `.chat/` line is for a tool that no longer
  exists;
- the milestone-loop skill's `emit.sh` paths;
- four plans: docs-one-truth, external-reach-inventory, internal-build and
  recording-for-ai.

Two places point into the user's home folder rather than the repo, so they
are untouched: `crates/app/src/main.rs:40` (`~/.claude/projects`) and the
EguiPilotAI installer.

## 4. Design

### 4.0 The devtools boundary (A2, A3, A5)

**Three homes, one rule each.**
- `crates/` holds what ships.
- `crates/devtools/` holds what only developers run: the test harness, the
  overlay, the test kits, and the programs behind `.ai/`. A crate there is
  `dpl-dev-<tool>` in `crates/devtools/<tool>`. The `egui-pilot-ai*`
  tooling keeps its ratified name (architecture §4, ruling 2026-07-30).
- `.ai/` holds the coding AIs' setup and data, and no source code. Its hooks
  call `xtask` and the devtools programs.

**One direction.** A devtools crate may depend on product crates. A product
crate never depends on a devtools crate, with one exception: the app, through
one optional feature that release builds leave off.

**Shaken out, and proven.** "Not in the release build" is checked, not
trusted. The gate:
- resolves what the release build links (`devpulselabs` and
  `dpl-lottie-render`, default features, normal dependencies) and fails if
  any devtools crate is in it;
- fails if a product crate lists a devtools crate as a dependency (the app's
  optional edge is the one exception);
- checks the app with its devtools feature on (clippy, every target), so
  developer code cannot rot unseen. A check, not a build:
  a release build with the feature on would replace the exe the operator
  runs.

Dev-dependencies are allowed in every direction: a test kit exists to be
used by product tests, and a test build never ships.

**What exists today, classified** (read 2026-12-03, corrected 2026-12-04):
- **Ships.** `egui-pilot-ai` and `egui-pilot-ai-protocol` are the widget
  tags that product UI writes, like accessibility ids. They hold no process
  or network transport (`crates/egui-pilot-ai/src/lib.rs:1-4`), and about 28
  product files use them.
- **Ships: `egui-pilot-ai-lab`.** The 2026-12-03 list called it
  developer-only, but the Workbench hub's Test Lab and Experiments views
  link it as a plain dependency (`crates/hubs/workbench/src/lib.rs:148`,
  `experiments.rs:15`), so the release exe carries it. Ruled 2026-12-04
  through the approval card (round `question-1796413460942-104012`): the
  Test Lab ships, and A5 does not move the lab.
- **Developer-only.** These move in A5:
  - the harness tools: `egui-pilot-ai-runtime`, `-transport`, `-runner` and
    `-cli`;
  - `dpl-chat-testkit`;
  - `dpl-coach-overlay`, already ruled devtools-only (architecture §3);
  - `dpl-desktop-spike`, an orphan the operator may delete.
- **`xtask`** stays at `crates/xtask`, as cargo's convention, and is a
  developer rail.
- **The coach engines** (`coach-daemon`, `-inventory`, `-fabric`,
  `-runtime`, `-pack`) serve the coach hub and are not reclassified here.

**Until A5 moves them,** the gate's devtools set is the named list above,
recorded in architecture §3 as an exception owed. After A5 it is the folder.

**Where each piece lands.**
- **A2:** the architecture amendment and the gate, with the audit table in
  the same commit; the fold dialog's program is the first crate built in
  the folder.
- **A3:** the devtools pattern (pattern 10, §4.4).
- **A4:** the ledger view goes there too.
- **A5:**
  - the existing crates move;
  - the app's feature `eguipilotai-devtools` becomes `devtools`;
  - the gate switches from the list to the folder.

### 4.1 The layout (A1)

```text
.ai/                        one home for the coding AIs (committed)
├─ README.md                what lives here, and how each host loads it
├─ .claude-plugin/          plugin.json + marketplace.json, both "devpulse"
├─ .mcp.json                the fold dialog's server (A2)
├─ skills/<name>/SKILL.md   every skill, once
├─ agents/*.md              grounder, gap-closer, executor, once
├─ hooks/hooks.json         Claude's hooks → cargo xtask ai hook …
├─ cursor.json              Cursor-only choices (each agent's model)
├─ ledger/README.md         the event shape and the vocabulary
├─ ledger/groups.json       the groups, as data (§4.2b)
├─ patterns/                golden patterns (A3)
├─ chat/                    saved chats            (ignored by git)
├─ fold/                    the dialog's rounds    (ignored by git, A2)
└─ ledger/*.jsonl           overview + one per group (ignored by git)
.claude/settings.json       enables the plugin, and nothing else
.cursor/                    generated pointers into .ai/, plus hooks.json
```

- **Claude Code** loads `.ai/` through `.claude/settings.json`
  (`extraKnownMarketplaces` `./.ai`, `enabledPlugins`
  `devpulse@devpulse`). Skills are then named `devpulse:<skill>`.
- **`.claude/settings.json` holds nothing that runs.** Cursor imports its
  hooks, and that import cannot be turned off per project. With no hooks in
  that file, nothing runs twice.
- **Cursor** gets `.cursor/skills/<name>/SKILL.md` and
  `.cursor/agents/<name>.md`. Each is a pointer: the frontmatter, plus one
  line saying which `.ai/` file to follow.
  - `cargo xtask ai sync` writes them from `.ai/` and `.ai/cursor.json`.
  - The `structure` phase of `cargo green` fails when they drift.
  - The two rules stay as they are; they already point at docs.
- **One loop.** `session-os` folds into `milestone-loop`, so both hosts use
  one skill.
  - The two ledgers become the ledgers in §4.2b.
  - `docs/ops/signals.jsonl` and `docs/ops/references/signals-schema.md` are
    deleted; git keeps their history.
- **One contract.** `AGENTS.md` becomes the one operating contract, which
  every AI tool reads. `CLAUDE.md`'s content moves into it word for word,
  with repeats dropped. `CLAUDE.md` keeps two import lines: `@AGENTS.md` and
  `@.ai/README.md`. (Today Claude reads `AGENTS.md` only when `CLAUDE.md`
  tells it to.)

### 4.2 Hooks are code (A1)

Every hook is one deterministic Rust entry point:
`cargo xtask ai hook <event> --host claude|cursor`.
- It replaces the sh, jq and python3 scripts in both folders.
- It reads the host's JSON on stdin and writes the host's output shape:
  plain text for Claude, `additional_context` JSON for Cursor.

| Event | What it does |
|---|---|
| session start | baseline check (in the same process); feeds the status, the newest journal and the previous session's tail; saves any chat the last session left unsaved |
| pre-compact | records the transcript path; saves the chat; asks for the journal |
| session end, or Cursor's stop | records the path; saves the chat; Cursor's stop also gives its journal reminder |
| subagent stop | records an AI-to-AI handoff: who asked, which agent answered, and links to both transcripts |

`cargo xtask ai emit <group> <event> <milestone> [detail]` replaces
`emit.sh`.

### 4.2c Hooks at the program's speed; one hook file per AI (A1b)

**Measured 2026-12-14** on this laptop, warm, `pre-tool-use` with a
`git status` input:
- through `cargo -q xtask` (what every hook does since A1): 653–688 ms;
- the same `target/debug/xtask.exe`, called directly: 69–81 ms.

The guard runs before every edit and every shell command. After any source
change, cargo rebuilds before the hook answers. The approval card's
`cargo run` took 1m27s on 2026-12-14, past the 30 s MCP start limit, so its
server never connected that session.

**Hosts, read 2026-12-14:**

| Host | Hook file | Today |
|---|---|---|
| Claude Code, terminal and VS Code (one plugin) | `.ai/hooks/hooks.json` | through cargo |
| Cursor | `.cursor/hooks.json` | through cargo |
| Codex 0.177.4 | `.codex/hooks.json` | **none.** Codex supports project hooks with Claude's event names (SessionStart, UserPromptSubmit, PreCompact, PreToolUse, Stop), a `commandWindows` field, and a one-time trust per hook. The operator's Codex already trusts such files in other repos (`~/.codex/config.toml`, `[hooks.state]`). |

**Design:**
1. **The program, not cargo.** Each host's command runs the built `xtask`
   (`target/debug/xtask`).
   - **Missing** (a fresh clone): the command falls back to
     `cargo -q xtask`, once.
   - **Stale:** the program compares its build time with the newest source
     of itself and its path dependencies. If a source is newer, it hands the
     same stdin to `cargo -q xtask` and exits with that result, so it is
     never wrong, only slow once.
   - On Windows a running program cannot be replaced, so a stale one moves
     itself aside (`xtask.stale-<pid>.exe`) before cargo rebuilds it.
   - The program knows its sources from cargo's own dependency file
     (`target/debug/xtask.d`, 146 files across 17 crates, read in about
     5 ms).
   - **Amended while building:** the permission card's hook and the two MCP
     servers in `.ai/.mcp.json` stay on `cargo run`. A permission prompt is
     rare, and the card must never be stale.
2. **The shell each host uses on Windows, measured 2026-12-14** with probe
   hooks in headless runs (`claude -p`, `codex exec`):
   - **Claude Code runs a hook in Git Bash** (`$0` = `/usr/bin/bash`), even
     when PowerShell is the session's shell. Its command is a bash line that
     runs the program, or cargo when the program is missing; about 100 ms.
   - **Codex runs a hook in Windows PowerShell 5.1** (`$PSHOME`), from the
     repo root, with the hook's JSON on the program's stdin. That PowerShell
     alone takes 460–650 ms to start, a cost the repo cannot remove. Its
     `commandWindows` runs the program directly; `command` (Linux) is the
     bash line.
   - **Cursor is not measured** (no Cursor CLI here). Its command is the
     program's plain path, which bash and PowerShell both run. The live
     Cursor check is owed by the operator.
   - **Codex trusted only `d:\localdev\devpulselabs`** (the retired clone).
     With the operator's yes, `codex exec --trust` added
     `d:\projects\devpulselabs` on 2026-12-14.
3. **Codex is `Host::Codex`** in `crates/xtask/src/ai/hook.rs`:
   - stdin by `hook_event_name`, `session_id` and `transcript_path`;
   - stdout as Codex's JSON:
     `{"continue": true, "hookSpecificOutput": {"hookEventName", "additionalContext"}}`;
     a Stop that blocks returns `{"decision": "block", "reason"}`;
   - **Codex's inputs, recorded from a live run:** every event sends
     `session_id`, `transcript_path` (its rollout file in
     `~/.codex/sessions/`) and `cwd`. Its shell tool is `Bash`, with
     Claude's input shape, `{"command": …}`. Its file edits are
     `apply_patch`, whose `command` is a patch: `*** Add File:`,
     `*** Update File:` and `*** Delete File:` name the files, and `+` lines
     are the added text. The guard reads that patch.
   - **A refusal is exit code 2 with the reason on stderr,** as for Claude.
     Codex reported a probe's refusal as "Command blocked by PreToolUse
     hook: …". An unknown shape is a loud refusal, as for the others (§4.6).
   - Codex's sessions are saved to `.ai/chat/codex/`, and its events go to
     the same ledgers with `host: codex`.
4. **One generator.** `cargo xtask ai sync` writes `.ai/hooks/hooks.json`,
   `.cursor/hooks.json` and `.codex/hooks.json` from one table of events per
   host. The `structure` phase fails when one drifts, as it does for
   Cursor's pointers today.

**Not in A1b:** Codex skills and agents (Codex already reads `AGENTS.md`),
and R275's feed of each subscription's sessions into storage. That is chat
work (BE3).

**Proof:**
- `pre-tool-use` timed warm on each host: about 100 ms or less;
- a touched source: the next hook answers correctly, through cargo once;
- no `target/`: hooks still work;
- unit tests:
  - Codex's input and output shapes;
  - `sync` writes all three files, and a hand edit fails `check`;
- a live session in each of Claude Code (VS Code and terminal), Cursor and
  Codex:
  - the start feed arrives;
  - the guard refuses a requirements line;
  - ledger rows carry the host.

**Risks:**
- Codex asks the operator to trust each new hook once.
- A host's Windows shell may not run the fallback as written. The probe
  comes first for that reason.

### 4.2b The ledgers (A1)

**There is an overview ledger, plus one ledger per group.** The groups are
data, kept in `.ai/ledger/groups.json`. The seed is the operator's list:
- image;
- video;
- research;
- planning;
- code.

A new group is a line in that file, never a code change.

**Each skill and workflow names its group** in its frontmatter
(`metadata.group`).

**Every event is written twice:**
- in full, to `.ai/ledger/<group>.jsonl`;
- as one summary line, to `.ai/ledger/overview.jsonl`, pointing back to the
  full row.

**One event shape, `dpl.ai-event/1`**, defined once and written by every
host:

| Field | Meaning |
|---|---|
| `v`, `ts` | version and time |
| `host`, `session` | Claude or Cursor, and the session id |
| `actor` | who acted: the main AI, or a named subagent |
| `to` | which AI it was addressed to, for AI-to-AI exchanges (empty otherwise) |
| `group`, `event`, `milestone` | where it belongs and what happened |
| `detail`, `links` | a short text, plus files, PRs and transcripts |

This is the coding AIs' ops ledger. It is not the product's `dpl-ledger`.
The vocabulary moves into `.ai/ledger/README.md`.

### 4.3 Saved chats (A1)

- **Name:** `.ai/chat/<host>/<yyyy-mm-dd>-<first words>-<id8>.jsonl`, a
  copy of the host's transcript.
  - `<first words>` is up to 6 words of the first prompt, kebab-cased.
  - `<id8>` is the start of the session id.
- One session keeps one file, which is overwritten at each save. No AI is
  called, so saving costs no tokens.
- If the first prompt can't be read (Cursor's format is unverified), the
  words are `chat`.
- The SessionEnd timeout is raised to 30 s, covering a cold `cargo`.

### 4.4 Golden patterns (A3)

The rule, stated once in `.ai/patterns/README.md`:
- **Kinds are Rust**, registered once per kind: a painter per body kind, a
  provider protocol, a workflow stage kind, an app driver, an interaction
  card.
- **Instances are schema-checked data files**, loaded at runtime from the
  library or `.ai/`: templates, workflows, AIs, roles, rooms, tool entries,
  app packs. Any compiled-in copies are seeds.

One pattern per major boundary, at most about 60 lines each:
1. documents;
2. components and slides;
3. AI;
4. chat;
5. workflows;
6. engines and tools;
7. library and storage;
8. hubs, shell and app;
9. the gate and tests;
10. devtools (§4.0).

Each pattern has the same sections:
- *Kinds:* where they live, and how to add one.
- *Instances:* the folder, the schema, and how to add one with no rebuild.
- *Folders and names.*
- *Tests.*
- *Exceptions owed*, each with the pass that removes it.

A pattern cites `design/architecture.md` and does not restate it. Each
pattern is a DRAFT until the operator approves it by prompt.

**`design/architecture.md`, amended in the same commit:**
- **The census law becomes:**
  - a list of kinds has ONE registry function and a census test;
  - a list of instances is the set of data files in its one folder, which
    one test loads against its schema.
- **§3 records the standing exceptions:** the AI catalog `include_str!`,
  `workflows()`, `painter_of`, the depot id constants, and the pinned test
  lists.
- **The audit table changes only if a ceiling does.** A2 changes no crate
  dependencies.

### 4.5 The fold dialog (A2)

- **The kind (code).** The fold round and its card are defined in
  `dpl-chat-interactions` (module `fold`): a question, its choices, and an
  example, which is editable unless the round is a permission. Its painter
  is in `dpl-chat-renderers`, in ColdLight, so the in-app chat can later ask
  the operator the same way. (Amended 2026-12-04: it joins
  `InteractionContent` when the in-app chat first creates one, not before.
  A variant that nothing creates would be dead code in the chat window.)
- **The host.** A new binary crate, `crates/devtools/fold` (`dpl-dev-fold`),
  the first crate in the devtools folder (§4.0). One program, three ways in:
  - `dpl-dev-fold mcp` speaks MCP over stdio, in the shape of
    `egui-pilot-ai-cli`. `.ai/.mcp.json` registers it for Claude, and
    `.cursor/mcp.json` for Cursor.
  - `dpl-dev-fold card <round>` opens one window for one round. The MCP
    server starts it as a child process, so a crash in a window never takes
    the server down. `--window <w>x<h>` and `--screenshot <png>` serve the
    proofs, as in the app.
  - `dpl-dev-fold permission` is the permission hook (§4.5b).
  - It is a dev tool. The gate proves it is not in the release build.
- **The flow:**
  1. The AI calls `fold_ask` with the question, choices, example and kind.
     The window opens.
  2. The operator picks a choice, edits the example, and adds a note if
     wanted, then sends. The window shows a spinner saying the AI is
     folding the edits. If nothing needs changing, **Approve as is** ends
     the round at once, and the AI goes straight to step 4.
  3. The AI calls `fold_final` with the one folded version. The window shows
     it, with **Approve** and **Edit again**. **Edit again** returns to
     step 2.
  4. On **Approve**, the AI executes.
  - Closing the window ends the round as closed, and the AI is told so.
  - While it waits, the server answers pings, honours a cancel, and sends
    progress every minute when the host asked for progress. Claude Code's
    tool-call limit is about 28 hours by default (its MCP docs, read
    2026-12-04).
- **The data.** Each round is one document in `.ai/fold/`, ignored by git,
  the format `dpl.fold-round/1` (`v: 1`; a newer version is refused). It
  keeps every step in order: the ask, each answer, each folded version,
  and the verdict, each with its time. It is written through `dpl-doc`'s
  one crash-safe writer, made public for this.
- **The screenshot harness** moves from the app to `dpl-shell`, so the app
  and the card share one copy.

### 4.5b The card answers permission prompts (A2)

Claude Code runs a `PermissionRequest` hook just before it would show a
permission prompt (its hooks docs, read 2026-12-04). `.ai/hooks/hooks.json`
registers `dpl-dev-fold permission` there:
- the card shows which tool Claude wants to use and its input, read-only,
  with **Allow** and **Deny**, and a note sent back with a denial;
- the hook prints the decision in the shape Claude expects
  (`hookSpecificOutput.decision.behavior`);
- closing the card prints nothing, so the host's own prompt follows;
- each answer is kept as a round of kind `permission` in `.ai/fold/`.

Auto mode decides most calls itself. What its classifier refuses fires
`PermissionDenied`, which can report a refusal but not overturn it, so the
card does not appear for those. Cursor has no equivalent hook, so there the
card serves the AI's questions only. The hook calls the devtools program
directly rather than through `xtask`, because `xtask` stays egui-free.

### 4.5c Multiple choice in the card (A2c)

**The defect.** Claude Code's multiple-choice question (`AskUserQuestion`)
reaches the card as a permission prompt. The card prints the tool's raw
JSON with Allow and Deny, and on a short window those buttons fall off the
bottom. The operator saw this on 2026-12-15 and named it the first thing to
fix. It is the prerequisite for the multiple-choice pipeline and the
companion window they ruled the same day (status, owed cards).

**Design.**
1. **`dpl-grant`: a choices round** (`crates/grant/src/fold.rs`).
   - `FoldKind::Choices` adds one or more questions.
     - Each question has a header, its text and its options: a label, a
       description and an optional preview.
     - Each question takes one pick or several, and an "Other" answer.
   - The `Ask` step carries the questions, and the `Answer` step carries
     the picks. Both fields are optional, so `dpl.fold-round/1` stays
     readable and nothing is migrated.
   - The checks:
     - every question is answered, by a pick or by "Other";
     - a one-pick question takes at most one pick;
     - every pick is an option the card offered;
     - every text is bounded.
   - `takes_answer()` separates "accepts an answer" (every kind but a
     permission) from `editable()` ("the example can be edited").
2. **The card** (`crates/coldlight/src/patterns/grant.rs`, `fold_card`).
   - A choices round paints each question as a section: the header chip,
     the question, then its options as rows. A ring means one pick, a box
     means several. An "Other" field ends each section.
   - The right column shows the preview of the option under the pointer or
     last picked, or else its description.
   - "Send answers" is enabled once every question is answered; "Not now"
     declines.
   - The footer is laid out first for every kind, so its buttons never leave
     the window; the body scrolls.
3. **The permission hook** (`crates/devtools/fold/src/permission.rs`).
   - `AskUserQuestion` opens a choices round instead of a permission round.
   - An answered round prints "allow" with `updatedInput`: the original
     `questions`, plus `answers` mapping each question's text to the picked
     labels joined by ", " or to the "Other" text. This is the documented
     contract (hooks reference: "`AskUserQuestion` and `ExitPlanMode` need
     this field"; Agent SDK user-input page for the answer shape).
   - A declined round denies with the operator's note.
   - A closed round prints nothing, so Claude's own prompt follows.
4. **`fold_ask`** (`crates/devtools/fold/src/mcp.rs`) takes `kind:
   "choices"` with `questions` and returns the picks, so every AI that
   reaches the card asks the same way.

**Proof.**
- **Tests:** `dpl-grant`'s checks, both legal and refused; the pattern
  painting a choices round at every stage, headlessly; and the hook mapping
  `AskUserQuestion` both ways (one pick, several picks, "Other", declined,
  closed).
- **Card shots:** `dpl-dev-fold card <round> --screenshot`, at 960×600 and
  at the 640×420 minimum, with every button inside the window.
- **The real run:** the next multiple-choice question in a Claude Code
  session is answered in the card, and Claude receives the picks.
  **Done 2026-12-15:** the operator answered two questions in the card, one
  with a single pick and one with four boxes ticked
  (`.ai/fold/choices-1797381787743-55432.json`). Claude received the
  answers, with the labels joined by ", ".

**Not in this pass:**
- the companion window and its measurements;
- Codex's route to the card (its MCP entry);
- the installable `.ai` kit.

Each is planned from the operator's 2026-12-15 answers once this pass
lands.

### 4.6 The requirements guard (A3, last)

`cargo xtask ai hook pre-tool-use` is registered in `.ai/hooks/hooks.json`
(Claude) and in `.cursor/hooks.json` (Cursor), once in each.
- **Which edits it checks:** Edit and Write to `docs/requirements.md` or
  `docs/requirements/**`, and shell commands that name either path. A short
  read-and-commit list is allowed: `cat`, `grep`, `rg`, `head`, `tail`,
  `wc`, `sed -n`, and `git diff`, `show`, `log`, `status`, `blame`, `add`
  and `commit`. Any `>` redirection is refused.
- **The proof:** every line the edit adds must appear, word for word, in an
  approved round of kind `requirement` that has not been used.
  - With proof, the guard returns **ask** in Claude, so the host's own
    approval click follows (proof, then the operator's click). Cursor's
    `preToolUse` has no ask (docs.grok.com, read 2026-12-06), so there the
    guard makes no decision and Cursor's own flow follows.
  - Without proof, it exits 2 and says why.
  - After the edit, the round is marked used. (Amended 2026-12-06: the guard
    marks a round used the next time it runs, once all its lines are in the
    file. One hook instead of two, at about 0.4 s a call.)
- **Input:** it reads both Claude's and Cursor's input shapes, by their
  known path fields. An edit whose input has no path field it knows is
  refused, naming the field it expected. That is a loud failure, fixed once,
  never a silent pass.

### 4.7 The ledger view (A4)

**What it shows.** A live window that follows `.ai/ledger/`:
- an **Overview** tab, the overview ledger as a timeline;
- one tab per group in `groups.json`. A new group gets a tab with no code
  change;
- **AI-to-AI exchanges** (events with a `to`) drawn as threads: who asked,
  who answered, and the link to each transcript;
- filters for host, milestone and actor.

**How it is built.**
- Each event is a card, painted by the chat renderers in ColdLight. It
  reuses A3's cards and window code rather than adding a second look.
- It reads the files only. It never writes, and never runs an AI.
- **Where:** its own binary crate under `crates/devtools/` (§4.0). Showing
  the ledger is a different concern from asking a question, so it does not
  join `dpl-dev-fold` (architecture §4, one concern). The two share their
  cards through the chat renderers. Its name is put to the operator when A4
  starts.
- It follows new rows as they are written, so the operator can watch the
  coding AIs work.

## 5. Wiring

**A1:**
1. `.ai/` skeleton: the plugin manifests and the README.
2. Move the skills and agents in with `git mv`. Fold `session-os` into
   `milestone-loop`.
3. `cargo xtask ai hook|emit|sync`, with unit tests per event and host.
   Also the event type `dpl.ai-event/1`, `groups.json` with its seed groups,
   and the overview-plus-group writer, with tests: a new group added as data
   is written with no code change.
4. `.ai/hooks/hooks.json`. `.claude/settings.json` cut down to the plugin
   enablement.
5. Generate `.cursor/` and rewrite its `hooks.json`. Delete
   `.cursor/hooks/*.sh`, `.claude/ledger/`, `docs/ops/signals.jsonl` and
   `docs/ops/references/signals-schema.md`.
6. Docs:
   - `AGENTS.md` becomes the contract, with `CLAUDE.md`'s two imports;
   - update `definition-of-done.md` §6, `docs/README.md`, `.gitignore`,
     and `status.md`;
   - update the paths in the two open plans, `external-reach-inventory` and
     `recording-for-ai`. (Amended 2026-12-03: `docs-one-truth` names the
     old paths only as the record of a landed pass, and `internal-build`
     only as general kinds of AI files, so both stay as written.)
7. Add the pointer-sync check to the `structure` phase, amending
   `architecture.md` §6 in the same commit.

**A2:**
1. The devtools boundary (§4.0):
   - architecture §1 gains the devtools layer, §4 its naming, §3 the owed
     list and §6 the checks, with the audit table in the same commit;
   - the release-graph check, the direction check and the folder's naming,
     with tests on synthetic dependency graphs;
   - the devtools check joins `cargo green`.
2. The fold round and its card view, with tests.
3. Its card painter in `dpl-chat-renderers`; the screenshot harness moves
   to `dpl-shell`.
4. `dpl-dev-fold`: the window, MCP and the permission hook, with the
   new-crate checklist (architecture §5) and its tests.
5. `.ai/.mcp.json`, `.cursor/mcp.json`, the `PermissionRequest` hook, and
   `.ai/fold/` in `.gitignore`.

**A3:**
1. The rule's README.
2. Ten patterns, each approved through the card.
3. The census-law amendment and the §3 exceptions.
4. The guard, last, with its tests.

**A4:**
1. The ledger reader. It follows the files and groups by `groups.json`, and
   has tests.
2. The view: an event card, threads and tabs.
3. Its binary crate, with the new-crate checklist (architecture §5) and a
   screenshot at a real size.

**A5:**
1. Move each developer-only crate in §4.0 with `git mv`, updating the
   workspace members and paths. Names stay.
2. Rename the app's feature to `devtools`, everywhere it is named: the
   manifests, xtask, CI, `AGENTS.md` and the runbooks.
3. Switch the gate's devtools set from the list to the folder, and delete
   the owed list from architecture §3.

## 6. Proof

**A1:**
- **Claude:** a headless `claude -p --output-format stream-json --verbose`
  in this repo. Its `system/init` lists the plugin `devpulse` with no
  `plugin_errors`, and its `devpulse:*` skills. The start feed reaches the
  model.
- **Cursor:** `cargo xtask ai hook <event> --host cursor` against recorded
  Cursor inputs gives the Cursor output shape. The operator opens Cursor once
  and confirms there is one `session-os` (now the loop skill), one ledger
  row per event, and no duplicate baseline runs. Owed on the operator's
  setup.
- **The rest:**
  - a session ends, and its chat appears in `.ai/chat/claude/` under the
    expected name, while `git status` stays clean;
  - the `structure` phase fails on a hand-edited pointer;
  - `cargo green` passes.

**A2:**
- The gate's checks are shown to fail:
  - when a devtools crate is made a plain dependency of the app;
  - when a product crate depends on one.
- The gate passes on the real graph, and `cargo green` passes.
- **Tests:**
  - unit tests for the round document and its steps;
  - the MCP handshake, its bounded tool list, and a fold driven end to end
    against a stand-in window;
  - the permission hook on recorded Claude inputs: allow, deny with a
    note, and closed.
- **The real binary:** screenshots of the card at a real size (`--window`),
  for a question, a folded version and a permission.
- **The real hosts:** a headless Claude run lists the fold server's tools.
  One live drill: an operator fold, start to finish, through Claude.

**A3:**
- Each pattern is approved through the card.
- **Tests:** the guard's table: no proof, proof, a used proof, a shell
  write, a shell read, Cursor's input shape.
- **The guard on the real hosts:**
  - a requirements edit in Claude is refused without proof and asks with
    proof;
  - the same in Cursor (owed on the operator's setup);
  - `cargo green` passes.

**A4:**
- **Tests:** the reader on recorded ledgers. They cover a new group with no
  code change, a thread from a subagent handoff, and a torn last line.
- **The real binary:**
  - screenshots of the Overview, a group tab and a thread, at real window
    sizes;
  - a live drill: a session emits while the view is open, and the new row
    appears.
- `cargo green` passes.

**A5:**
- The release-graph check passes with the gate reading the folder.
- The devtools build passes.
- The EguiPilotAI CLI's `doctor` runs.
- `cargo green` passes.

## 7. Risks

- **The devtools build makes the gate slower.** It is added, not traded for
  anything else (the gate is never reduced).

- **If the plugin fails to load, every skill and hook is gone.** The start
  feed's first line names the plugin. `.ai/README.md` says how to check
  (`/plugin`) and how to re-add it.
- **The first session after A1 lands has no hooks,** since the marketplace
  registers in that session. Each person trusts the folder once.
- **Cursor's input for imported and native hooks is partly unverified.**
  - The hook code accepts both shapes.
  - Proof runs on recorded inputs, and once in Cursor itself.
- **`cargo` in hooks:**
  - a fresh clone's first hook builds xtask, as the baseline check already
    does;
  - SessionEnd's timeout is raised to 30 s.
- **Saved chats and rounds may hold private text.** Both folders are ignored
  by git, and nothing in them is ever committed.
- **The repo's `.ai/` and the app's `.userdata/.ai/` share a name on
  purpose:** where each sits names its intent. `.ai/README.md` states the
  difference in its first lines.
- **A parallel session running old hooks during the move** may write to the
  old ledger. The move is one commit, and the old files go in it.

## 8. Evidence

- 2026-12-02: the throwaway proof (§3). Run logs:
  `D:\.usr\Temp\claude\92bc75a02fec9460\66045a9e-453c-448d-8334-b419b57b191e\scratchpad\run1.jsonl`
  to `run4.jsonl`.
- 2026-12-02: Cursor's docs on skills, subagents, third-party hooks, rules
  and hook input, read through docs.grok.com.
- 2026-12-04: Claude Code's hooks, plugins and MCP docs, read for §4.5b
  (code.claude.com: `PermissionRequest`, `PermissionDenied`, the MCP
  tool-call limit).
- 2026-12-04, A2:
  - **The gate on synthetic graphs:** 8 tests in
    `crates/xtask/src/devtools.rs`.
  - **The gate on the real graph:**
    - when `dpl-chat-testkit` was made a plain dependency of the app, the
      structure phase failed twice: the direction check, and the release
      graph (`devpulselabs → dpl-chat-testkit`);
    - when the home hub was given `egui-pilot-ai-runner`, it failed three
      times, naming each chain
      (`devpulselabs → dpl-hub-home → egui-pilot-ai-runner →
      egui-pilot-ai-transport`);
    - restored, it passes with 8 devtools crates kept out of the release
      build.
  - **The devtools check is clean** on first run (34 s warm), which closes the
    old Known broken 16 (`cargo green` never checked the devtools feature).
  - **The card:**
    - 7 tests for the round, 2 for the painter (headless, every stage) and
      11 in `dpl-dev-fold`: the round store, the MCP handshake with its two
      tools, a fold end to end against a stand-in window, a closed window,
      a cancel with a ping and a queued request, tool errors, and the
      permission hook on a recorded Claude input (allow, deny with a note,
      closed);
    - screenshots of a question, a folded version and a permission, at
      960×600 and 720×520 on the real binary;
    - headless Claude lists `plugin:devpulse:fold` as connected, with
      `fold_ask` and `fold_final`;
    - the live drill ran start to finish through headless Claude: ask, the
      operator's answer ("It ships"), Claude's folded version, and the
      operator's approval (`.ai/fold/question-1796413460942-104012.json`).
  - **`cargo green` passed:** 1,572 tests.
- 2026-12-04 to 2026-12-06, A3:
  - **The patterns:** five read-only surveys mapped the ten boundaries with
    file:line evidence. Every pattern went to the operator through the
    approval card. The README, documents, components and AI were approved
    as drafted; chat, workflows, engines, library, hubs, the gate and
    devtools came back edited and were folded and approved. A last card
    brought the earlier files into line with the later edits.
  - **The operator's decisions folded in:**
    - a dependency DAG per boundary;
    - one shared approval and scoped-grant primitive;
    - projects as sessions;
    - a zero-exception gate for new domains;
    - colocated tests;
    - two `.ai` homes, never mixed (the repo's `.ai/` for development, the
      app's `.userdata/.ai/`). This replaces `.usr/.ai`. Asked through a
      requirement card whether to record it as a requirement, the operator
      said no, so it stands as a decision for the work.
  - **The guard:** 8 tests (no proof, proof, an unseen extra line, unused or
    other kinds, spending a round, whole-file writes, shell reads and
    writes, Cursor's shapes and an unknown shape).
  - **The guard on the real host:** headless Claude was told to append a
    line to `docs/requirements.md` with no approved card. The `PreToolUse`
    hook refused the edit with its reason, the file stayed unchanged, and
    the ledger recorded `requirements.guard`.
  - **Owed:**
    - the guard's **ask** path on the real host, at the next requirement
      the operator approves through the card;
    - Cursor, on the operator's setup.
