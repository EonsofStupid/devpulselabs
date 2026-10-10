# Pass C1 — the chat mock (red-pen before any window code)

Program: `docs/plans/chat-native-program.md` §4.7, pass C1. Authored 2026-10-10.

## 1. Context

Two operator laws gate any chat UI:
- *"We should have mocks built first for a clear vision to work from."* (R26)
- *"the UI can stay like this"* (R19, 2026-08-04, said of the current chat
  window).

So the mock **starts from today's window and fixes what's missing.** It does
not reinvent the look.

**The old app never shipped interactive chat.** Its chat was a READ-ONLY
transcript viewer (C1 of that repo; `src/routes/_shell.agent.tsx:5-6`; its
roadmap marks C2/C3 as never built). So the feel bar has three parts:
- the old app's launcher, browsing and cards;
- the current window's layout;
- the operator's quoted requirements for everything that was never built.

## 2. Goal / non-goals

**Goal.** One HTML mock, `docs/design/mocks/chat-mock.html`. It is
**generated from the authored ColdLight tokens**, so it cannot drift from what
egui paints. It shows every chat state the requirements name, and the
operator red-pens it. Each stage cites the requirement it answers. Each
element names the egui primitive and ColdLight treatment it becomes, so the
mock never promises something egui cannot paint.

**Non-goals:**
- No egui code.
- No new tokens. A token the mock needs that does not exist is listed as a
  foundation gap (§8), never invented in CSS.
- No requirement that is not in the program ledger (§4.1 R1–R36).

## 3. Ground truth (2026-10-10)

**The current window** (`docs/proof/chat-provider-tab-native.png`,
`chat-steam-ai-native.png`) has:
- a header with connected-provider **tabs** (AI · Codex · Gemini · Social);
- an operator card;
- a provider list with brand marks and status dots;
- PINNED/ACTIVE/RECENT sessions;
- a conversation with role avatars, tool-complete cards and route-preview
  cards;
- a composer strip (route chip · Assist · Attach · Image/video · Component ·
  Voice · "N routes" · provider default).

These shots come from **authored fixtures** (`--chat-authored`), not live
providers.

**The old-app feel**, read-only sweep of
`D:\localdev\review-archive\devpulse labs\src\domains\agent\` (file:line in
the sweep, summarised):
1. An oversized circular launcher at the bottom-right of the status bar. It
   breathes at rest, pings and shows a count badge, lifts on hover, springs on
   press, and is still while open.
2. Raised neumorphic cards with a toned glow.
3. Assistant cyan and full width; user violet and indented.
4. Mono, uppercase, wide-tracked eyebrows; Space Grotesk headings.
5. Split pill tabs with a separate close.
6. Two-line session rows: provider icon, title, relative age, and cwd in mono.
7. Compact telemetry rows: tool, result `3.9s · 1 turn · N out`, and quota.
8. Scrolling with no visible scrollbar.
9. A dock that rises above the bar.
10. Never hide data ("showing the latest of N MB"); 4rem tap targets; motion
    stops under reduced-motion.

The old app had **no tooltips**; the tooltip law raises that bar.

**Doctrine** (`docs/design/doctrine.md`):
- NEUBRUTALIST: hard `[3,3]` offset, 2px edge, flat tone-400 fill.
- CLAYMORPHIC: directional double shadow, generous radius. It may be a
  button (operator, 07-30).
- CYBER and RETRO stack on top.
- **No blur, ever.** The old dock's `backdrop-blur` becomes solid surface plus
  gradient tint.
- A tooltip on every control.

**Fonts that ship** (`tokens/fonts.json`): Space Grotesk and JetBrains Mono
are present, matching the old display and mono fonts. The old body font,
Inter Tight, is **not** in ColdLight (noted in §8, not substituted silently).

**The mock engine already exists.** `_preset-bench.tpl.html` mirrors
`build.rs`'s OKLCH ladders and `cl::surf`/`cl::ink` exactly (verified
against `crates/coldlight/src/lib.rs:94-107`).

## 4. Design

### 4.1 Stages (each cites its requirements)

| Stage | Shows | Requirements |
|---|---|---|
| S1 · Launcher | Main window status bar. The Chat launcher at the bottom right, oversized and circular, with a count badge for unread replies. Hover and press states are shown. Tooltip. | R2, old-feel 1 |
| S2 · Ready, conversing | The peer window: <ul><li>connected-provider **tabs** (Codex, Claude Code) plus a **+ Connect** tab;</li><li>the active tab's sessions in the **extended sidebar**, grouped General and per project, two-line rows with relative age;</li><li>the conversation, with the assistant on cyan and the user on violet, indented;</li><li>tool rows and a result row (`4.1s · 1 turn · 812 out`);</li><li>a streaming caret on the live reply;</li><li>a composer with a removable route chip, Assist, and "Enter sends · Shift+Enter new line".</li></ul> | R2, R7, R9, R21, R29, R31, R33, R3 |
| S3 · Connect a provider | One-click provider list, each in a plain-words state with what to do: <ul><li>**Ready**;</li><li>**Signed out** → "Sign in opens your browser";</li><li>**Signing in…**;</li><li>**Not in this build's tool folder**;</li><li>**Needs an update**.</li></ul> Plus a plain note: *"ChatGPT being open in your browser or desktop app does not sign in DevPULSE's Codex tool — sign in once here."* (inventory row 59) | R7, R12, R13, R21, R30 |
| S4 · All chats, one list | DevPULSE-saved conversations plus Codex and Claude history in **one** list. Provider filter chips, search, "showing the latest of 82 MB" honesty. | R9, R18 |
| S5 · The agent asks | Codex asks to run a command. The approval card shows what it wants, where, a deadline countdown, Approve and Decline. It is **always answered** (C2 fixes the hang). | R24, R5 |
| S6 · Commands | Typeahead for `/route`, `/model`, `/routines` with guided seeded values (e.g. `/route` lists real hubs/subroutes). | R20, R3 |
| S7 · Task + popup windows | A task window ("Render episode 3 · 42%") minimized to a strip in the chat footer, and restored. A popup preview window. | R17, R32 |
| S8 · When things fail | "Codex stopped unexpectedly — restarting (2 of 3)"; "No reply after 5 minutes — Stop / Keep waiting". Plain words, with what to do. | §4.3 supervisor, R1 |
| S9 · Sizes | The same window at **1100×700** (the doctrine's minimum proof) and **1600×1000**. Touch targets sized for the 75″ screen. | R1, doctrine law 3 |

### 4.2 Treatments (the egui mapping is printed on the mock)

- **Actionable** (Send, Connect, Approve, tabs, launcher): NEUBRUTALIST, or
  CLAYMORPHIC-as-button where the current window already reads soft. Tone
  from the provider's brand hue.
- **Passive** (message cards, sidebar planes): CLAYMORPHIC.
- **The launcher**: CLAYMORPHIC plus a CYBER halo (old-feel 1). Breathing is
  a painted halo alpha on PilotClock, never a blur.
- **Every control** carries a tooltip in layman words, shown on hover in the
  mock.

### 4.3 Files

- `docs/design/mocks/_coldlight-engine.js` — **one** shared mirror of
  `build.rs`'s ladders and `cl::surf`/`cl::ink`. The preset bench is migrated
  to it, so the mirror exists once. The bench output is verified
  byte-identical except for the inlined engine block.
- `docs/design/mocks/_chat-mock.tpl.html` + `_chat-mock.gen.py` →
  `chat-mock.html` (GENERATED; edit the template). The generator embeds hues,
  traits and fonts from `crates/coldlight/tokens/*.json`. It **refuses** an
  unknown hue or trait id, as the bench does.
- Fonts load from `crates/coldlight/assets/fonts/*.ttf` by relative path:
  the real files the app embeds, no CDN.
- `docs/plans/experience-inventory.md` gains a **Chat** section (surfaces,
  operator meaning, status).

## 5. Wiring

None in code. Docs and mock assets only.

## 6. Proof

- The generator runs clean (no refusals).
- **The mock is screenshotted in the depot's own Chromium** (headless, from
  `target/release/dptools-deps/browsers/chromium/…`) at 1100×700 and
  1600×1000. Shots go to `docs/proof/chat-mock-*.png`.
- Every interactive element in the template has a tooltip; a grep count is
  recorded in §8.
- **The operator red-pens the mock.** C2 window work starts only after
  approval.
- PR double-green (docs-only, so via `workflow_dispatch`).

## 7. Risks

- **The mock promises unpaintable things.** Each element names its egui
  primitive; no blur; no CSS-only effect without an egui twin.
- **Inventing requirements.** Every stage cites R#. Anything else is cut.
- **Fixture-looking content.** Sample text is marked as sample on the mock
  itself, so no one mistakes it for live behaviour (R36).

## 8. Evidence

Filled as the pass runs.
