# `.ai/`: the coding AIs' home in this repo

This folder is the setup of the AIs that write this codebase (Claude Code
and Cursor). It is **not** the app's own AI data, which lives in each
account's `.userdata/.ai/`. The two are never mixed.

Everything the coding AIs follow lives here once: the skills, the agents,
the hooks and the ledgers. The operating contract is `AGENTS.md` at the
repo root; this folder holds the tools that carry it out.

## What lives here

| Path | Committed | What it is |
|---|---|---|
| `.claude-plugin/` | yes | `plugin.json` and `marketplace.json`: the plugin `devpulse`, in a marketplace of the same name. |
| `skills/<name>/SKILL.md` | yes | Every skill, once. Its frontmatter names its ledger group (`metadata.group`). |
| `agents/<name>.md` | yes | `grounder`, `gap-closer`, `executor`, once. |
| `hooks/hooks.json` | yes | Claude Code's hooks. Each runs `cargo xtask ai hook`, except the permission card (below). |
| `.mcp.json` | yes | Claude Code's two servers: the approval card (`fold`) and app control (`drive`). |
| `cursor.json` | yes | What only Cursor needs: each agent's Cursor model. |
| `ledger/README.md`, `ledger/groups.json` | yes | The event shape, the vocabulary, and the groups as data. |
| `ledger/*.jsonl` | no | The overview ledger plus one per group. |
| `chat/<host>/` | no | Every chat, saved by code at each compact and session end. |
| `fold/` | no | Every approval card's round, one file each, with every step. |

Git ignores the last three: they may hold private text, and nothing in them
is ever committed.

## How each host loads it

**Claude Code** loads this folder as a plugin, in place.
`.claude/settings.json` declares the marketplace (`./.ai`) and enables
`devpulse@devpulse`. That file holds nothing that runs.
- The skills are named `devpulse:<skill>`, for example
  `devpulse:milestone-loop`.
- Each person trusts the folder once, in an interactive session. The first
  session after that registers the marketplace; the plugin loads from the
  next.
- **Check it:** run `/plugin`. `devpulse` should be listed with no error.
  The start feed's first line is the status page; if it is missing, the
  hooks did not run.
- **Re-add it:** run `/plugin marketplace add ./.ai`, then
  `/plugin install devpulse@devpulse`.

**Cursor** cannot load a plugin from the repo. It gets thin pointers that
code writes:
- `.cursor/skills/<name>/SKILL.md` and `.cursor/agents/<name>.md` hold the
  frontmatter, plus one line naming the file here to follow.
  `cargo xtask ai sync` writes them; the `structure` phase of `cargo green`
  fails when one drifts. Never edit them by hand.
- `.cursor/hooks.json` runs the same `cargo xtask ai hook` as Claude, with
  `--host cursor`.
- `.cursor/rules/` holds two short rules that point at the docs.
- `.cursor/mcp.json` starts the same two servers, with `--host cursor`.

## The hooks

Every hook is one deterministic command, `cargo xtask ai hook <event>
--host claude|cursor` (`crates/xtask/src/ai/`). No AI is called.

| Event | What it does |
|---|---|
| session start | runs the baseline check, feeds `docs/status.md`, the newest journal and (in Claude Code) the previous session's tail, and saves any chat an earlier session left unsaved |
| pre-compact | saves the chat, records the compaction, and asks for the journal |
| session end | saves the chat and records the end |
| subagent stop | records the AI-to-AI handoff: which agent answered, with both transcripts |
| stop (Cursor) | asks once for the journal while `docs/status.md` is `dirty: true` |
| pre-tool-use | the requirements guard: an edit adding lines to `docs/requirements.md` needs an approved requirement card carrying them (`crates/xtask/src/ai/guard.rs`) |

A saved chat is `chat/<host>/<yyyy-mm-dd>-<first words>-<id8>.jsonl`: a
copy of the host's transcript, named from the first six words of the first
prompt and the start of the session id. One session keeps one file.

## The approval card

When a coding AI needs the operator's approval, a separate window opens:
the question and its choices on the left, an example the operator can edit
on the right. The program is `dpl-dev-fold` (`crates/devtools/fold`), a
developer-only crate that the gate keeps out of the release build.

- **The AI asks** with the MCP tool `fold_ask`. The operator approves the
  example as it is, says no, or picks a choice, edits and sends. After an
  edit, the AI folds everything into one version and calls `fold_final`;
  the operator approves it or edits again. Closing the window ends the
  round as closed, and the AI is told.
- **Claude Code's own permission prompts** come to the card too: the
  `PermissionRequest` hook runs `dpl-dev-fold permission`, which shows what
  Claude wants to do, read-only, with **Allow** and **Deny**. Closing that
  card hands the decision back to Claude's own prompt. Auto mode decides
  most calls itself, so there the card appears only for what still asks.
- **Every round is kept** in `fold/<id>.json` (`dpl.fold-round/1`): the
  question, each answer, each folded version, and the verdict, with times.
- Both hosts start the server with `cargo run`, so the first call after a
  change builds it. **Check it:** `/mcp` lists `plugin:devpulse:fold` as
  connected.

## Driving the app

A coding AI can see and act on the operator's running DevPULSE. The
program is `dpl-dev-drive` (`crates/devtools/drive`), developer-only like
the card. It reaches the app through its agent seam, using the port and
token the app writes at each launch to `seam.json` in its library's
`.userdata`. The drive finds that library as the app does: the checkout's
`roots.toml`, else this computer's list of libraries (M8).

| Tool | What it does | Card |
|---|---|---|
| `app_status` | the current route, every hub and sub-route, and the AI providers | none |
| `app_snapshot` | every tagged control on screen, with its id, role, name, value, state and actions | none |
| `app_act` | click, fill, type, press, drag or scroll, in order | in the app, every time unless a kept grant covers it |
| `app_navigate` | open a hub and sub-route | none |

- **The app must be a dev run** (`cargo xtask dev`). The release build has
  no driver, and the seam says so.
- **Every action waits on the operator.** A card opens inside DevPULSE
  with Allow once, Allow for this chat, Always allow and Deny. A wider
  allow is kept as a grant (`dpl.grant/1`) in the app's
  `.userdata/.ai/grants/` and can be revoked there.
- **A refusal comes back with the operator's note,** and the AI does not
  retry.

## The ledgers

See [`ledger/README.md`](ledger/README.md). In short:

```sh
cargo xtask ai emit <group> <event> <milestone> [detail…]
```
