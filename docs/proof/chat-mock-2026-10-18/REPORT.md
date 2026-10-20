# Chat C1 design preview — 2026-10-18/19

**Verdict: review-ready design artifact. Native subscription sign-in and shared
state are not proven or implemented by this cut.** Plan: `docs/plans/chat-c1-mock.md`.

## Artifact

Open `docs/design/mocks/chat-mock.html`. The state selector covers the launcher,
conversation, subscriptions, history, approvals, commands, tasks, recovery,
sizes, Providers and proposed shared-context handoff. Every state is sample
data. No credentials, messages or project files leave the page; CSP blocks
network connections. Reload resets its in-page state.

Generated with `node docs/design/mocks/_chat-mock.gen.mjs`; authored ColdLight
hues, traits, fluid scale, motion and local fonts are embedded/referenced.
No production source or Cargo dependency was changed.

## Evidence

Bundled Chromium **150.0.7871.129**, headless, at device scale 1:

| State | Compact | Large |
|---|---|---|
| Conversation | [1100×700](ready-1100x700.png) | [1600×1000](ready-1600x1000.png) |
| Subscriptions | [1100×700](connect-1100x700.png) | [1600×1000](connect-1600x1000.png) |
| Context handoff | [1100×700](handoff-1100x700.png) | [1600×1000](handoff-1600x1000.png) |
| Providers | [1100×700](providers-1100x700.png) | [1600×1000](providers-1600x1000.png) |
| Approval | [1100×700](approval-1100x700.png) | [1600×1000](approval-1600x1000.png) |

[layout.json](layout.json): ten captured states; no horizontal overflow,
no script exceptions, all measured visible controls have tooltips and at least
64px height. Local fonts checked loaded. This is not a full accessibility audit.

[interactions.json](interactions.json): **19 passing browser checks**, including
an actual keyboard Enter event; provider tabs do not share messages; sample
send/cancel; actual new text in the handoff snapshot; size and unsupported
route refusals; selected context reaches the sample destination and the source
remains; sign-in waiting/cancel/completion; approval decline/expiry; task
minimize/restore; Assist acknowledgement; guided model choice; history filter;
provider thumbnail to summary.

Visual review found and corrected a 90px compact transcript viewport and
offscreen handoff action buttons. Compact chrome is consolidated, secondary
composer actions use a full-size More control, and modal bodies scroll while
their header/actions remain visible. Also corrected an unmandated Cursor
example and handoff content that previously did not follow the actual text.

## Reproduce from the repo root

```powershell
node docs/design/mocks/_chat-mock.gen.mjs
node docs/proof/chat-mock-2026-10-18/capture.mjs
node docs/proof/chat-mock-2026-10-18/interactions.mjs
git diff --check
```

The scripts use only Node built-ins and this exact staged browser; no package
install. `browser.mjs` owns an isolated profile under `target/chat-mock-review`
and a loopback ephemeral debugging endpoint for this docs-only check, then
closes its browser. This is not an app endpoint. The sandbox renderer timed
out at `Runtime.enable`; verification succeeded with approved escalation.
Fresh check JSON is written under `target/chat-mock-review`; files here are
the recorded run. Capture reruns regenerate the current preview images.

## Limits and outstanding gates

- The mock uses sample subscriptions, model identities and provider responses.
  It neither logs into a vendor nor verifies subscription eligibility.
- Own conversations still need C3 durable storage; real Codex/Claude adapters
  and proposed C4a must prove actual shared context and restart preservation.
- R37's scope question is unanswered. Sequential handoff is the visible
  proposal; simultaneous group chat/council is separate work, not ruled out.
- Clay blur metadata is translated to no-blur scatter here and disclosed;
  existing tokens unchanged. Inter Tight is absent; Space Grotesk is explicitly
  used. Native animation still requires PilotClock. No native pixel parity
  or real-executable proof is claimed.
- Operator review required by C1/R26 remains pending. No native rebuild,
  `cargo green`, CI, PR or merge occurred in this cut.
