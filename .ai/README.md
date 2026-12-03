# `.ai/`: the coding AIs' home in this repo

This folder is the setup of the AIs that write this codebase (Claude Code
and Cursor). It is **not** the app's own AI data, which lives in each
library's `.usr/.ai/`. The two never share files.

Everything the coding AIs follow lives here once: the skills, the agents,
the hooks and the ledgers. The operating contract is `AGENTS.md` at the
repo root; this folder holds the tools that carry it out.

## What lives here

| Path | Committed | What it is |
|---|---|---|
| `.claude-plugin/` | yes | `plugin.json` and `marketplace.json`: the plugin `devpulse`, in a marketplace of the same name. |
| `skills/<name>/SKILL.md` | yes | Every skill, once. Its frontmatter names its ledger group (`metadata.group`). |
| `agents/<name>.md` | yes | `grounder`, `gap-closer`, `executor`, once. |
| `hooks/hooks.json` | yes | Claude Code's hooks. Each runs `cargo xtask ai hook`. |
| `cursor.json` | yes | What only Cursor needs: each agent's Cursor model. |
| `ledger/README.md`, `ledger/groups.json` | yes | The event shape, the vocabulary, and the groups as data. |
| `ledger/*.jsonl` | no | The overview ledger plus one per group. |
| `chat/<host>/` | no | Every chat, saved by code at each compact and session end. |

Git ignores the last two: they may hold private text, and nothing in them is
ever committed.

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

A saved chat is `chat/<host>/<yyyy-mm-dd>-<first words>-<id8>.jsonl`: a
copy of the host's transcript, named from the first six words of the first
prompt and the start of the session id. One session keeps one file.

## The ledgers

See [`ledger/README.md`](ledger/README.md). In short:

```sh
cargo xtask ai emit <group> <event> <milestone> [detail…]
```
