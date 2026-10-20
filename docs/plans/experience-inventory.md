# Experience inventory — Workbench Library (layman census)

The operator-facing gate for catalog fidelity. A surface that looks empty
or invents ingredients fails this inventory. Grounded 2026-07-26 against
live code (`crates/hubs/workbench`, `dpl-slides` registry, seed tree).

## What the Library is

Workbench → Library is the **one ingredient home**: starter slides, live
slide designs, reusable blocks, and the ColdLight vocabulary (traits,
colors, presets, fonts, moods). Tap a chip; that wall is below. No top-level
Library hub (dissolved in L1c).

Route: `workbench/library`. Templates solo via `--focus <template-id>`.

## Chip row (expected)

| Chip | Operator meaning | Status (2026-07-26) |
|------|------------------|---------------------|
| seeds | Ready-made starter slides you copy into a show | Real for `static` (4 seeds); other classes empty folders |
| templates | Every slide design, running live | Real — 18 demos; was a flat scroll (class headers = Cycle 2) |
| blocks | Small reusable pieces templates are built from | **Was missing** — Cycle 2 adds wall over existing paint fns |
| traits | Composable looks (neubrutal / clay / cyber / retro) | Real |
| colors | The whole color pool | Real |
| presets | Saved style / motion bundles | Real (looks rich; motion rows thinner) |
| fonts | Every typeface in its own face | Real |
| moods | Backdrop color moods | Real |

Out of chip row (elsewhere): Studio subroute still a placeholder; Elements
chip deferred (no registry yet); “overlays” = trait hover/active states,
not a separate catalog.

## Template classes (must be visible)

| Class | Registry demos | Seed folders |
|-------|----------------|--------------|
| static | title, stat, callout, stats, code + 6 infographics | 4 seeds |
| split | split | empty (`.gitkeep`) |
| animation | **none** | empty |
| interactive | reveal, choice, quiz, cost-meter, predict, drag-match | empty |

Done looks like: every class has a section header on Templates and Seeds;
empty classes say so honestly; no invented demos.

## Blocks (existing paint — must surface)

`dpl_slides::blocks::{eyebrow, badge, stat, ambient_backdrop}` — used inside
templates; Cycle 2 shows them as live swatches on the Blocks wall.

## Done for a fidelity pass

1. Inventory authored (this file).
2. Highest gaps closed without inventing templates: Blocks chip, class
   headers on Templates + Seeds, EguiPilot fixture on `workbench/library`.
3. Real-exe EguiPilot proof + STATE tip.

## Chat — 2026-10-18/19 design preview inventory

Independent native peer window is the product target. The interactive HTML
below is a design artifact only; simulated state is labeled throughout.

| Surface | Operator meaning | Current evidence / delivery |
|---|---|---|
| Launcher + provider tabs | Open Chat; each provider's tab opens its sessions sidebar | C1 S1/S2 preview; native replacement waits for review |
| Connect subscriptions | Use the named vendor tool's sign-in; see signed-out, waiting, ready, missing/update states | C1 S3 simulated flow; production PATH/depot mismatch remains C2/C4/C5 work |
| All chats | Find own conversations and read-only vendor histories together | C1 S4 search/filter; actual own-chat persistence is C3 |
| Approval + Assist | Understand permission, approve/decline, recover after expiry | C1 S5 and Assist preview; real request answering is C2 |
| Commands | Choose valid route/model/routine values | C1 S6 preview; registry wiring is C6 |
| Tasks/popups | Minimize and restore without losing the conversation | C1 S7 preview; native behavior is C6 |
| Recovery | Cancel, stop retrying or extend a timed-out turn | C1 S8 simulation; real supervisor is C2 |
| Touch layout | Read the conversation and reach controls at both window sizes | C1 S9 captures at 1100×700 and 1600×1000 |
| Providers control | Inspect a provider's readiness and account summary | C1 S10; sample state, not live presence |
| Continue with another AI | Preview selected conversation/context and recipient before handoff | C1 S11 proposed R37 flow; real persistence/adapters/C4a still needed |

Review artifact: `docs/design/mocks/chat-mock.html`. Evidence and honest limits:
`docs/proof/chat-mock-2026-10-18/REPORT.md`. No authored fixture is presented
as proof that a subscription or real provider turn works.
