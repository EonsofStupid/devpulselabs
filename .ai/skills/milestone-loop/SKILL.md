---
name: milestone-loop
description: The one working loop for every coding AI in this repo, in Claude Code, Cursor and Codex. Boot from disk, target a milestone, plan within caps (≤3 passes, ≤2 researches), work against the plan with drift checks, verify on the real exe, journal at 75-85% context, re-engage from the hook feed, repeat. Every phase writes a ledger event. Use on every new session, after a compact or clear, when starting a milestone, and when context runs high.
metadata:
  group: planning
---

# milestone-loop: the self-instrumenting workflow

Every phase change writes one event:

```sh
cargo xtask ai emit <group> <event> <milestone> [detail]
```

Run it from the repo root. In Cursor add `--host cursor`. The groups are in
`.ai/ledger/groups.json`; the vocabulary and the ways to read the ledgers are
in `.ai/ledger/README.md`. The hooks write the session events themselves.

This loop composes with the house laws in `AGENTS.md`; it never replaces
them. The shared index for every host is `docs/status.md`, then
`docs/requirements.md` (the operator's words), then `docs/README.md` (the map
of docs). Keep no second NEXT list anywhere else.

## 0. BOOT (every session, first)

1. Read `docs/status.md`: now, known broken, next, and its `active_lane` and
   `dirty` frontmatter. The start hook feeds it, with the newest journal.
2. Read `docs/requirements.md`. Nothing else is built.
3. Read `docs/README.md`: the one doc that is the truth for each subject.
4. Find what is open: git status and branch, and `gh pr list`. Emit
   `open.identified` for each blocker or open PR found.
5. Do not take a parallel lane (`active_lane`, open PRs). If NEXT is
   ambiguous, ask the operator.

## 1. TARGET

Pick ONE milestone: a major task series, a feature or a sub-feature. Name it
as a kebab slug. Emit `milestone.targeted <slug> "scope=<one line>"` in the
group the work belongs to. One milestone at a time: a second target means the
first is done, or explicitly parked in the journal.

## 2. WORK

Execute against the CURRENT plan (§5). After each completed plan step, emit
`work.progress <slug> "step=N <name>"`.

## 3. JOURNAL AT 75–85%

When context pressure shows (the context-limit warnings, or the pre-compact
hook's reminder, which is the hard backstop), STOP building:

1. Set `dirty: true` in `docs/status.md`'s frontmatter (`dirty.set`).
2. Write `docs/journal/<yyyy-mm-dd>-<slug>.md`:
   - **Done so far**: landed PRs and commits, verified facts, with evidence.
   - **Exact next step**: the plan step number, and the first command to run.
   - **Landmines**: everything mid-flight that would bite a fresh session
     (operator work in progress, moved checkouts, half-applied edits, quirks
     of the environment).
   - **Verify commands**: how the fresh session proves the state before it
     moves.
3. Delete the previous journal in the same commit. Only the newest handoff
   lives in `docs/journal/`; git keeps the rest.
4. Rewrite `docs/status.md` (now / known broken / next), never append. Set
   `dirty: false` (`dirty.clear`).
5. Emit `journal.written <slug> "path=<journal>"`. Then let the clear happen;
   never fight compaction with more work.

## 4. RE-ENGAGE (fresh context)

The start hook feeds, at no tool-call cost, `docs/status.md`, the newest
journal and, in Claude Code, the text tail of the previous session's
transcript (about 500 entries). Then:

1. Absorb the journal FIRST; emit `journal.absorbed <slug>`.
2. Run the journal's Verify commands before trusting any claim in it.
   Parallel sessions move this repo.
3. PLAN the next pass in `docs/plans/<pass>.md` (the house style: 7 sections
   plus §8 evidence; plan before code). HARD caps, emitted as you spend
   them:
   - up to **3 planning passes** (`plan.pass <slug> "n=1|2|3"`). A pass is
     ground → draft → gate. Passes 2 and 3 happen only when the gate FAILS a
     named criterion; record which. Senior-clean on pass 1 is the bar.
   - up to **2 web-research subagents** (`research.spawned <slug> "n=1|2"`)
     when the design touches external truth that changes (APIs, crates,
     industry practice). Zero is the default.
4. Emit `plan.built <slug> "path=docs/plans/<pass>.md"`.

There is no hook for a cleared chat in Cursor: a new chat boots again (§0).
Trust `docs/status.md` and the newest journal over memory.

### The three agents (non-trivial work only)

Skip them for a typo or a one-file change with no blast radius.

| Stage | Agent | Role |
|---|---|---|
| Ground | `grounder` | maps the codebase, docs and constraints; read-only |
| Close | `gap-closer` | closes gaps, names the blast radius, tightens the plan; read-only |
| Execute | `executor` | implements the approved slice, and nothing more |

The parent stays the orchestrator. Each agent's prompt must stand alone:
agents have no chat history. Still obey the house law: plan in
`docs/plans/<pass>.md`, and get the operator's approval before code. Each
agent's answer is recorded as `agent.handoff` by the subagent-stop hook.

**Ask through the approval card.** When the operator must approve or decide,
call `fold_ask` (`.ai/README.md`, "The approval card"): the question, its
choices, and the text to approve as the example. After an edited answer,
fold it into one version and call `fold_final`. Go ahead only on
`approved`, with `approved_text` exactly as written.

## 5. ANTI-DRIFT (the plan polices the work)

The plan's steps are the ONLY work queue. At every step change, and whenever
the work does not match a numbered step, ask: *"Which plan step is this?"*

- On a step: emit `drift.check <slug> "step=N verdict=on-plan"`.
- Not on a step: STOP. Either amend the plan explicitly (reground, edit,
  report), or drop the tangent. Emit `drift.check <slug> "step=N
  verdict=corrected"`.

A `corrected` is not a failure: it is the signal working. An hour off the
plan without one IS a failure.

## 6. VERIFY

Every milestone slice proves itself on the real artifact through the
`eguipilotai` skill (scenarios and fixtures; the devtools exe), plus the pass
plan's proof section. Emit `verify.eguipilot <slug> "scenario=<id>
verdict=pass|fail"` per scenario run. A fail goes back into §5's queue, never
to ad-hoc fixing.

## 7. CLOSE or CYCLE

- The milestone fully landed (PR merged, the session-end steps of
  `AGENTS.md` done): emit `milestone.done <slug>`, write the closing journal,
  and target the next.
- Context filling before it is done: back to §3.

## Rules

- The ledgers are append-only telemetry. Never edit a `.jsonl` there.
- Events are cheap. When in doubt, emit; the operator tunes on them.
- The caps (3 passes, 2 researches) are HARD. Needing more means the
  milestone is too big: split it and journal the split.
- Journals are committed (`docs/journal/`). They are handoffs, not scratch.
