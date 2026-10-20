# Chat subscriptions and shared state — resumed C1, review pending

User asked to ensure subscription sign-in and shared state between frontier AIs
gets built, then said resume. We resumed in the explicitly supplied checkout,
`D:\localdev\devpulselabs`, starting on `wip/c1-paused` at `c071f8d`.

The previous CURRENT entry was stale: the later commit records C1 paused behind
D0, Q2 already answered by R31, and requirements expanded through R36. No
evidence establishes what that D0 pause depended on; we did not claim it done
or touch the other checkout. Open PR read found #265 dependencies and #222
loss-recovery, no competing chat PR.

Session OS ground/gap/execution agents were used as required by its workflow;
named vendor models were unavailable, so inherited agents performed the roles.
ColdLight skill applied. No outside app source or provider credentials read.

## Done

- R37 exact operator quote and explicit sign-in/shared-state acceptance ledger
  added to the native program. Proposed C4a puts context continuity after
  Codex/store/Claude, rather than burying it under Council.
- C1 plan amended before implementation; docs-only template + Node generator
  + generated mock now exist. Python launcher returned no interpreter, so the
  docs generator uses available Node. Product remains Rust.
- Interactive sample flows implemented and inspected. Handoff freezes actual
  selected conversation text, provider/session/revision/project, keeps original
  attribution, and refuses oversize/unsupported selection. Provider tabs alone
  do not share anything. Pending user scope answer: sequential, simultaneous,
  or both; sequential is only the stated working proposal.
- Ten screenshots and 19 sample interaction checks passed; review corrected
  cramped compact transcript and offscreen modal actions. Proof and scripts:
  `docs/proof/chat-mock-2026-10-18/REPORT.md`.
- Experience inventory and resume state corrected. No production code change,
  native rebuild, live subscription verification, Rust tests or CI claimed.

## Exact next step

Operator reviews `docs/design/mocks/chat-mock.html`, especially Connect and
Continue with another provider. C1 is not approved/landed. Then continue native
program G1/C2, with a code plan and real current-binary/schema/depot parity,
approval, timeout and supervisor proof. C3 persistence → C4 Claude → proposed
C4a actual cross-provider handoff. Do not reinterpret mock proof as runtime proof.

Verify state first:

```powershell
git status --short
git diff --check
node docs/design/mocks/_chat-mock.gen.mjs
```

## Landmines

Chromium test renderer times out under the sandbox; explicit approved escalation
worked. No dependency installs. Scratch browser profiles live under target.
A PowerShell `Microsoft/Windows/PowerShell/ModuleAnalysisCache` appeared in the
workspace during tool work; it is untracked, left intact under the no-delete
law, and not a product artifact. Do not add it to a commit.

Current runtime gaps remain real: presence/sign-in PATH vs runtime depot split;
stale Codex version gate; unanswered server requests; in-memory conversations;
no Claude runtime; no shared-context runtime. `crates/ai` is still absent.
Changes remain uncommitted; no native exe rebuilt. User's next approval must
refer to the concrete mock, not a claim that these capabilities already work.
