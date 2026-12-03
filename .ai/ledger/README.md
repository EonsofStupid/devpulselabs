# The coding AIs' ledgers

What the coding AIs do in this repo, as data, so the loop can be watched and
tuned. Both hosts, Claude Code and Cursor, write the same ledgers through one
command. This is the AIs' ops ledger, not the product's `dpl-ledger`.

## Files

| File | Committed | What it holds |
|---|---|---|
| `groups.json` | yes | The groups, as data. A new group is a line here, never a code change. |
| `overview.jsonl` | no (git ignores it) | One summary line per event, from every group: the timeline. |
| `<group>.jsonl` | no (git ignores it) | Every event of that group, in full. |

Every event is written twice: in full to its group's file, and as one line
to the overview. The overview line carries the event's `id`, which finds the
full row.

## Writing an event

```sh
cargo xtask ai emit <group> <event> <milestone> [detail…]
```

- Add `--host cursor` in Cursor. Claude Code is detected, with its session.
- `--actor <name>` and `--to <name>` record an exchange between AIs.
- Pass an empty milestone as `""`.

The hooks write their own events (`.ai/hooks/hooks.json` for Claude,
`.cursor/hooks.json` for Cursor). Both run `cargo xtask ai hook`, which files
each event under the milestone in progress. The milestone in progress is the
newest `milestone.targeted` that no later `milestone.done` closed. With none,
an event goes to the default group in `groups.json`.

## The event shape: `dpl.ai-event/1`

| Field | Meaning |
|---|---|
| `v` | 1 |
| `id` | unique per event; the overview line carries it |
| `ts` | UTC time, `YYYY-MM-DDTHH:MM:SSZ` |
| `host`, `session` | `claude` or `cursor`, and the host's session id |
| `actor` | who acted: `main`, or a named subagent |
| `to` | which AI it was addressed to, for AI-to-AI exchanges; empty otherwise |
| `group`, `event`, `milestone` | where it belongs and what happened |
| `detail` | a short text, often `key=value` pairs |
| `links` | `{rel, href}` pairs: `transcript`, `agent-transcript`, `chat` |

An overview line has the same fields, except that `links` is dropped and
`detail` becomes `summary`, cut to 120 characters.

A reader skips a line it cannot parse. A torn last line is expected when a
writer stopped mid-line.

## Vocabulary (`domain.type`, kebab)

| Event | Written by | When |
|---|---|---|
| `milestone.targeted` | the AI | a milestone is chosen; detail names its scope |
| `open.identified` | the AI | a PR, branch or blocker is found at boot |
| `plan.pass` | the AI | one planning pass (`n=1..3`, a hard cap of 3) |
| `research.spawned` | the AI | a web-research subagent (`n=1..2`, a hard cap of 2) |
| `plan.built` | the AI | the pass plan is on disk (`path=`) |
| `work.progress` | the AI | a plan step lands (`step=N <name>`) |
| `drift.check` | the AI | at every step change (`step=N verdict=on-plan\|corrected`) |
| `verify.eguipilot` | the AI | an EguiPilotAI scenario ran (`scenario= verdict=`) |
| `dirty.set`, `dirty.clear` | the AI | `docs/status.md`'s `dirty` flag is set or cleared |
| `journal.written` | the AI | the handoff journal is in `docs/journal/` (`path=`) |
| `journal.absorbed` | the AI | the fed journal was read back into working state |
| `milestone.done` | the AI | landed, verified and journaled |
| `session.reengaged` | start hook | a fresh context opened (`source=startup\|resume\|compact\|clear`) |
| `transcript.reviewed` | start hook | the previous session's tail was fed (`entries=500`) |
| `compact.pre` | pre-compact hook | the context is about to clear (`trigger=`, and Cursor's `context=`) |
| `session.ended` | end hook | the session closed (`reason=`) |
| `agent.handoff` | subagent-stop hook | a subagent answered: `actor` is the subagent, `to` is `main` |

## Reading them

```sh
tail -f .ai/ledger/overview.jsonl                                   # live
jq -r '[.ts,.group,.event,.milestone,.summary]|@tsv' .ai/ledger/overview.jsonl
jq 'select(.event=="drift.check" and (.detail|contains("corrected")))' .ai/ledger/*.jsonl
jq 'select(.event=="agent.handoff")' .ai/ledger/*.jsonl            # AI-to-AI
```

Useful measures:
- re-engagements per milestone, to judge the journal cadence against the
  75–85% target;
- the drift-correction rate, to judge plan quality;
- planning passes used against the cap;
- verify failures per milestone.

Feed what you learn back into `.ai/skills/milestone-loop/SKILL.md`.
