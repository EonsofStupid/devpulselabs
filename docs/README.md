# The doc map

Every doc in `docs/`, and what it is the truth for. **One subject has one
governing doc.** Where a subject still has several, the governing one is
named first and each other one says where it folds in: the design-system
docs into `design-system.md` with the component-library milestone, and the
library docs into `design/library.md` with the library and Postgres work.

- **Read first:** [`status.md`](status.md) (where we are) →
  [`requirements.md`](requirements.md) (the operator's words, verbatim; nothing
  else is built) → this map.
- **Deleted docs** (finished plans, old journals, replaced and stale docs)
  stay in git. Those deleted by 2026-10-12 are at the tag
  `docs-history-2026-10-12` (`git show docs-history-2026-10-12:<path>`; a
  citation written that way points there); later ones are found with
  `git log --all -- <path>`.
- **The prior app** is cited as `old-app:<path>`: a file under
  `D:\localdev\review-archive\devpulse labs`. It is read-only, never built
  on.
- **The rules** (AGENTS.md, "One truth"):
  - an operator quote lives only in `requirements.md`;
  - a replaced doc is deleted, never marked superseded;
  - a pass plan is deleted when it lands.

## Where we are and what is wanted

| Doc | Truth for |
|---|---|
| [`status.md`](status.md) | Now · known broken · next. Rewritten each pass. |
| [`requirements.md`](requirements.md) | Every operator requirement, verbatim, dated, with an R-id. |
| [`plans/product-vision.md`](plans/product-vision.md) | The product: the houses and how they compose. |

## Law (gate-enforced or ratified)

| Doc | Truth for |
|---|---|
| [`design/architecture.md`](design/architecture.md) | Layer law, dependency ceilings, named exceptions. Enforced by `cargo green` (structure). |
| [`design/signal-doctrine.md`](design/signal-doctrine.md) | Signals: one fabric, typed facts. |
| [`design/workflow-doctrine.md`](design/workflow-doctrine.md) | Workflows are documents, not code paths. |
| [`shell.md`](shell.md) | The shell zone contract. |
| [`ops/definition-of-done.md`](ops/definition-of-done.md) | What "done" means. |
| [`../SECURITY.md`](../SECURITY.md) | Private vulnerability reporting and supported security fixes. |
| [`plans/recording-for-ai.md`](plans/recording-for-ai.md) | R294, draft: one overlay recorder whose recordings become scripted events, generated clips, skills, workflows and training data. |
| [`research/recording-for-ai/training-python-vs-rust.md`](research/recording-for-ai/training-python-vs-rust.md) · [`demonstrations-to-skills.md`](research/recording-for-ai/demonstrations-to-skills.md) · [`clips-and-capture.md`](research/recording-for-ai/clips-and-capture.md) | R294's research: Python vs Rust measured on this machine, and what published work says about recordings, clips and capture. |

## The library (content, rings, embedded / imported / linked)

| Doc | Truth for |
|---|---|
| [`design/adr-014-three-ring-root.md`](design/adr-014-three-ring-root.md) | The three rings (`content`, `assets`, `.userdata`). Governs until `design/library.md` (owed, with the library and Postgres work) replaces it. |
| [`plans/portable-storage.md`](plans/portable-storage.md) | Approved ST delivery: library identity and configuration, disconnect/reconnect, Locations, relocation, then local profiles and migration. |
| [`plans/content-provenance.md`](plans/content-provenance.md) | Embedded / imported / linked, one universe (never executed). Folds into `design/library.md`. |
| [`plans/l1-library-doctrine.md`](plans/l1-library-doctrine.md) | The library's information architecture. Folds into `design/library.md`. |
| [`plans/guided-landing-charter.md`](plans/guided-landing-charter.md) | Where captures land, guided. Folds into `design/library.md`. |
| [`design/estate-and-agent-seam.md`](design/estate-and-agent-seam.md) | The estate store and the agent seam. |
| [`research/lesson-slide-schema.md`](research/lesson-slide-schema.md) | Lessons, slides, components and variants (R285): the five-layer model (look, component, entity preset, slide, lesson and episode), pin content and float presentation, render locks. Folds into `design/library.md`; LS1 built its component layer (`schemas/component.v1.schema.json`). |

## Design system (ColdLight)

| Doc | Truth for |
|---|---|
| [`design/design-system.md`](design/design-system.md) | **The** design system: tokens, roles, naming law. |
| [`design/coldlight-matrix.md`](design/coldlight-matrix.md) | The look layer (matrix). Folds into design-system (component-library milestone). |
| [`design/doctrine.md`](design/doctrine.md) | Paint laws (tooltip law, no blur). Folds into design-system (component-library milestone). |
| [`design/visual-language.md`](design/visual-language.md) | Only its RULED/OPEN conflict register is live. Folds into design-system (component-library milestone). |
| [`design/adr-015-svg-icon-engine.md`](design/adr-015-svg-icon-engine.md) | The icon engine. |
| [`design/adr-016-icon-language.md`](design/adr-016-icon-language.md) | §4 is live. Folds into adr-015 (component-library milestone). |
| [`design/matrix-proof-deck.md`](design/matrix-proof-deck.md) | The matrix proof deck (not yet built). |
| [`plans/effects-motion-axes.md`](plans/effects-motion-axes.md) | Effects × motion axes (not yet built). |
| [`plans/keyframe-engine.md`](plans/keyframe-engine.md) | The keyframe engine (partly built). |
| [`plans/poam-preset-system.md`](plans/poam-preset-system.md) | The preset system plan (partial). |
| [`design/mocks/`](design/mocks/) · [`ops/references/`](ops/references/) | Read-only HTML design references (kept by the operator's ruling, 2026-12-16). Nothing in the app is built from them: the app is pure Rust and egui. |

## WiredFRONT (the raw editor)

| Doc | Truth for |
|---|---|
| [`plans/wiredfront-experience.md`](plans/wiredfront-experience.md) | **The** editor experience contract (UX gate), with `design/mocks/wiredfront-editor-mock.html`. |
| [`plans/wiredfront-editor-dress.md`](plans/wiredfront-editor-dress.md) | Editor wears the mock (not yet built). |
| [`plans/wiredfront-editor-residency.md`](plans/wiredfront-editor-residency.md) | Icons, residency, linking (not yet built). |
| [`plans/wiredfront-library-and-player.md`](plans/wiredfront-library-and-player.md) | The library popup player (part B moved to media-experience). |
| [`plans/r1-editor-adr-proposal.md`](plans/r1-editor-adr-proposal.md) | The editor ADR (partly ratified). |
| [`plans/media-experience-program.md`](plans/media-experience-program.md) | Browse, players, GIMP (not yet built). |
| [`runbook/adobe-exit.md`](runbook/adobe-exit.md) | Leaving Adobe. |

## Video production workflows

| Doc | Truth for |
|---|---|
| [Production workflows](plans/wiredfront-workflows-program.md) | How WiredFRONT registers and runs workflow documents. |
| [Guided explainer](plans/explainer-guided-workflow.md) | From a brainstorm board to the production bible, tailored workflow, storyboard and planned render. The milestone table tracks which steps can run. |
| [Operator requirements](requirements.md#r318--2026-12-13--reusable-visual-assets-and-teaching-workflows) | R318 covers reusable visual assets, teaching interactions, runtime libraries and video provider variants. |

## Workbench (the build house)

| Doc | Truth for |
|---|---|
| [`plans/workbench-editor.md`](plans/workbench-editor.md) | **The** Workbench editor (in flight). |
| [`plans/authoring-charter.md`](plans/authoring-charter.md) | The authoring thesis. Folds into the Workbench editor plan. |
| [`plans/files-once.md`](plans/files-once.md) | Pass in flight: open, save and browse built once in `dpl-files` and used by every surface; Save as… everywhere (ruled 2026-12-16). Deleted when it lands. |
| [`plans/experience-inventory.md`](plans/experience-inventory.md) | The UI-pass gate. |
| [`plans/control-shelf-button.md`](plans/control-shelf-button.md) | Control shelf (not yet built). |
| [`plans/entity-inspector-scaffold.md`](plans/entity-inspector-scaffold.md) | Entity inspector (not yet built). |
| [`design/slide-type-checklist.md`](design/slide-type-checklist.md) | Slide-type checklist (draft). |
| [`plans/components-ls4.md`](plans/components-ls4.md) | Approved 2026-10-24: components render their slots and variant axes (LS4b–LS4d). |
| [`plans/export-player.md`](plans/export-player.md) | Ruled direction (R288), a stub: export as a folder with DevPULSE's own player. |
| [`plans/ai-folder.md`](plans/ai-folder.md) | Approved 2026-12-02, decision (a): one home in `.ai/` for the coding AIs (A1), the devtools gate and the approval card (A2), the golden patterns and the requirements guard (A3), the ledger view (A4), and devtools in one place (A5). |
| [`../.ai/patterns/README.md`](../.ai/patterns/README.md) | The golden patterns: where every new kind and instance goes, boundary by boundary, and what each boundary still owes. Approved through the approval card, 2026-12-04 to 2026-12-06. |
| [`plans/run-on-any-screen.md`](plans/run-on-any-screen.md) | R314, approved 2026-11-29: Run on whatever displays the system reports (the ask, the picker, Settings › Presenting), one key and click map for both windows, and a clean second copy (RS1, RS2). |

## Chat and AI

[Move and organize](plans/organize-code-and-data.md) (R311) is the one work
queue for putting every component on one folder pattern, every stored
byte under the library's `.userdata` (its AI home `.userdata/.ai`), and
the library registered once on this computer (M8).

[The backbone](plans/backend-postgres.md) (R312, re-planned 2026-12-06) is
the plan for Postgres as the one backend behind one adapter, saved bots in
the chat, and Dragonfly for live chats: milestones BE0 to BE7.

[Internal build](plans/internal-build.md) (R312, draft) is the plan for the
internal and customer builds, traces, the dev panel and the organizer.

[Add any AI through one contract](plans/chat-ah2-any-ai.md) (AH2; R305–R307,
approved 2026-11-19) owns the provider schema; the chat program's CS2–CS6
come before it (status "Next"). The
[provider contract appendix](plans/chat-provider-golden-pattern.md) (R309)
extends the existing program.

| Doc | Truth for |
|---|---|
| [`plans/chat-native-program.md`](plans/chat-native-program.md) | **The** chat + AI program: one chat, one plan; the §4.8 passes (R301-R303). |
| [`plans/chat-provider-runtime-adr.md`](plans/chat-provider-runtime-adr.md) | The provider runtime exception to the no-IPC law. |
| [`plans/chat-project-storage.md`](plans/chat-project-storage.md) | R292: PC1a project archives, drafts, selection and machine awareness passed local and native verification. Standalone links and native resume remain PC1b qualification. |
| [`plans/chat-project-native-execution.md`](plans/chat-project-native-execution.md) | Authorized PC1b execution and qualification gates for native resume and standalone project clients. |
| [`research/chat-project-native-qualification.md`](research/chat-project-native-qualification.md) | Exact Codex artifact, disposable native storage probes, tested foundation and remaining live/standalone gates. |
| [`design/adr-011-imagine-generation.md`](design/adr-011-imagine-generation.md) | Imagine generation. |
| [`design/adr-017-provider-capability-registry.md`](design/adr-017-provider-capability-registry.md) | The provider capability registry. |
| [`plans/ai-drives-the-app.md`](plans/ai-drives-the-app.md) | Approved 2026-12-06: the approval primitive (`dpl-grant`), one app-control server (`dpl-dev-drive`) and the AI views (D0–D4). |
| [`plans/chat-rooms-and-sync.md`](plans/chat-rooms-and-sync.md) | Operator review draft (2026-12-13): rooms, local storage and cross-device sync for the chat window. |
| [`research/chat-provider-capabilities.md`](research/chat-provider-capabilities.md) | Provider capability research (cited by 4 crates). |
| [`research/ai-context-files.md`](research/ai-context-files.md) | R313's research: the files each AI tool reads (instructions, rules, skills, agents, commands, hooks, settings, MCP), shared files, precedence, and the credential deny-list. Source for the code-context dev tool (internal build §3.8). |
| [`research/chat-rooms-and-roles.md`](research/chat-rooms-and-roles.md) | Rooms and roles research (R284): what makes a group of AIs better, the role and room schemas, how each AI joins (cited by the built-in library and its tests). |

## Coach

| Doc | Truth for |
|---|---|
| [`plans/coach-seam-adr.md`](plans/coach-seam-adr.md) | **The** coach seam ADR (a draft, awaiting ratification, by its own status line). |
| [`plans/coach-correctness.md`](plans/coach-correctness.md) | GF1c, open: Coach boundary and matching correctness (F3–F6). |
| [`plans/coach-overlay-adr.md`](plans/coach-overlay-adr.md) | The overlay process exception. |
| [`plans/coach-operator-verb-catalog-adr.md`](plans/coach-operator-verb-catalog-adr.md) | The verb catalog. |
| [`plans/coldlight-resource-matrix.md`](plans/coldlight-resource-matrix.md) | The ColdLight Resource Matrix: every font, icon and embedded asset in one open, residency-managed catalog (owed). Its seam (`cl::TypeRole`, `type_id`) and the drift ratchet landed with retired merge 9 (2026-12-15). |
| [`plans/coach-teacher-dev.md`](plans/coach-teacher-dev.md) | Teacher-dev: the coach teaches from runtime events (draft program). T0, the runtime-event vocabulary on the seam ledger, landed 2026-12-14 (retired merge 2). |
| [`plans/operator-coach-a2ui.md`](plans/operator-coach-a2ui.md) | The C-series map (out-of-app half moved to the seam ADR). |
| [`research/coach/README.md`](research/coach/README.md) · [`seam-real-world-challenge.md`](research/coach/seam-real-world-challenge.md) | Coach research. |
| [`proof/coach-verb-battery/`](proof/coach-verb-battery/) | Verb-battery reports (written by `coach-daemon/examples/verb_battery.rs`). |

## Capture (ViziWiz, sessions, guides)

| Doc | Truth for |
|---|---|
| [`design/viziwiz-architecture-spec.md`](design/viziwiz-architecture-spec.md) | **The** ViziWiz spec: three products. |
| [`design/wiredfront-capture-share-spec.md`](design/wiredfront-capture-share-spec.md) | The operator's own capture-and-share spec, filed verbatim. Its platform parts are marked "do not implement" (external reach row 6). |
| [`plans/s-adr-sessions.md`](plans/s-adr-sessions.md) | Session capture ADR. |
| [`plans/port-viziwiz.md`](plans/port-viziwiz.md) | ViziWiz port program (draft). |
| [`plans/demo-guide-pipeline.md`](plans/demo-guide-pipeline.md) · [`plans/demos/demo-001-twilio-notification-keys.md`](plans/demos/demo-001-twilio-notification-keys.md) | The demo-guide pipeline (dormant). |
| [`design/adr-013-browser-driver.md`](design/adr-013-browser-driver.md) | The headless browser driver. |

## Release, depot, CI

| Doc | Truth for |
|---|---|
| [`plans/d0-laptop-deps.md`](plans/d0-laptop-deps.md) | **D0**: dependencies proven on this laptop (in flight). |
| [`design/release-contract.md`](design/release-contract.md) | The portable release contract and the private tool depot beside the exe. |
| [`plans/external-reach-inventory.md`](plans/external-reach-inventory.md) | Everything outside this repo, for operator confirmation. |
| [`plans/mac-parity.md`](plans/mac-parity.md) | macOS parity (dormant; named by `green.yml`). |
| [`runbook/ci-runners.md`](runbook/ci-runners.md) | The three hosted lanes, the private forge lane, and the rule against self-hosted runners on public PRs. |
| [`plans/forge-ci.md`](plans/forge-ci.md) | Approved 2026-12-03: the private forge lane on the platinum server. |
| [`runbook/sccache-shared-build-cache.md`](runbook/sccache-shared-build-cache.md) | The shared build cache. |
| [`plans/crate-consolidation-review.md`](plans/crate-consolidation-review.md) | The crate census review. |
| [`plans/rendering-stack.md`](plans/rendering-stack.md) | The rendering and widget stack (its "ADR-011" number collides with adr-011; renumbering is owed). |

## EguiPilotAI (the harness)

| Doc | Truth for |
|---|---|
| [`plans/eguipilotai.md`](plans/eguipilotai.md) | **The** harness architecture. |
| [`plans/eguipilotai-v1-delivery.md`](plans/eguipilotai-v1-delivery.md) | The v1 delivery order. |
| [`eguipilotai-devpulse-authoring.md`](eguipilotai-devpulse-authoring.md) | Authoring scenarios for DevPULSE. |
| [`eguipilotai-playwright-review.md`](eguipilotai-playwright-review.md) | The capability matrix. **`cargo green` reads this exact path** (`xtask docs_status`). |
| [`research/eguipilotai/`](research/eguipilotai/README.md) | The harness research and contracts. |
| [`research/guided-workflow-standard-review.md`](research/guided-workflow-standard-review.md) | R297: EguiPilot/Coach and ViziWiz/PixVix audit, prior art, proposed watch/follow/execute profile and MCP/A2UI bindings. Review, not implementation authority. |
| [`research/scripted-ui-events-brief.md`](research/scripted-ui-events-brief.md) | R298: turnkey guided authoring, advanced inspector and focused A2UI-triggered workflow/signal standards research. |
| [`research/ui-procedure-standard-adoption.md`](research/ui-procedure-standard-adoption.md) | R299: existing-standard gap analysis, independent adopter incentives, licensing prerequisite, formal MCP route and measurable adoption gates. |
| [`research/ui-procedure-mapping.md`](research/ui-procedure-mapping.md) | GF0 mapping results, concrete native capability gaps and local checker evidence. |
| [`proof/guide-edit-preservation/README.md`](proof/guide-edit-preservation/README.md) | Actual tests and executable disk evidence for GF1a; platform and product limits. |
| [`proof/recorder-stop-save/README.md`](proof/recorder-stop-save/README.md) | GF1b verification record, native guide interoperability and remaining runtime/performance limits. |

## Ops

| Path | What |
|---|---|
| [`journal/`](journal/) | The newest milestone handoff only (the session hooks read it). |
| [`../.ai/README.md`](../.ai/README.md) | The coding AIs' home: skills, agents, hooks, saved chats, and how Claude Code and Cursor load them. |
| [`../.ai/ledger/README.md`](../.ai/ledger/README.md) | The coding AIs' ledgers: the event shape, the groups and the vocabulary. |
