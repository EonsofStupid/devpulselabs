# ARCHITECTURE — the layer law

**Status:** LAW — enforced by `cargo xtask structure` (a `cargo green`
phase). Authored from the real dependency graph 2026-07-28 (main
`2e7bcea`); every claim here traces to a manifest, never to intent.
**Change protocol:** amending a layer, ceiling, or exception = amend this
file AND the audit table in `crates/xtask/src/main.rs` in the SAME
commit, with the why. The gate fails until both agree.

## 1. The layer stack (dependencies point DOWN, never up or sideways)

```
authored data      tokens/*.json · dptools-deps/sources.*.toml
   ↓ build.rs / xtask (generated consts, staged depots — never hand-edited)
DOCUMENT crates    dpl-doc · dpl-comp · dpl-workflows · dpl-grant (pure serde data;
                   schema_v + newer-refusal + crash-safe tmp/bak writes)
ENGINE crates      dpl-proc · dpl-roots · dpl-volume ·
                   dpl-engine-{capture,media,steps,ae,browser} ·
                   dpl-index · dpl-estate · dpl-backend · dpl-landing · dpl-tools-deps ·
                   dpl-lottie · dpl-guide · dpl-intent · dpl-ledger · dpl-svg
                   (IO + subprocess leaves per ADR-009; egui-free; dpl-proc,
                   dpl-intent, and dpl-svg are pure LAW crates, ∅ deps;
                   dpl-ledger writes Parquet via pure-Rust `parquet`+`snap`;
                   dpl-svg rides as coldlight's BUILD-dep — icon geometry
                   is generated, never parsed at runtime, ADR-015)
SUPPORT crates     dpl-coldlight (tokens+paint) · dpl-vector · dpl-video ·
                   dpl-backdrop · dpl-files (the system's file dialogs,
                   show in folder, the shared Browse)  (egui-typed helpers)
SURFACE crates     dpl-slides · dpl-editor · dpl-deck · dpl-composer ·
                   dpl-viziwiz · dpl-chat-window/-windows/-renderers
                   (egui; ALL paint via ColdLight — no raw hex, no ad-hoc frames)
HUB crates         crates/hubs/* — one line each in the app registry;
                   a hub NEVER depends on another hub
SHELL → APP        dpl-shell → devpulselabs (the only crate that wires all)
side rails         dpl-fabric (signals) · dpl-seam (agent HTTP) ·
                   egui-pilot-ai-* (semantic harness) · xtask (automation)
DEVTOOLS           crates/devtools/* (dpl-dev-<tool>) + the owed list (§3)
                   — developer-only; never in the release build
```

**The devtools boundary** (plan `ai-folder` §4.0). Three homes: `crates/`
holds what ships, `crates/devtools/` holds what only developers run, and
`.ai/` holds the coding AIs' setup and data, with no source code. One
direction: a devtools crate may depend on product crates, and a product
crate never depends on a devtools crate, except the app, through its one
optional devtools feature (`eguipilotai-devtools` until A5 renames it
`devtools`), which release builds leave off. Dev-dependencies are allowed in
every direction: a test kit exists to be used by product tests, and a test
build never ships. The gate proves the release build, `devpulselabs` plus
`dpl-lottie-render`, links no devtools crate (§6).

`ai/*` owns every provider and subscription concern (chat plan §4.3, R301).
`dpl-ai-core` (`crates/ai/core`) is the provider vocabulary: identities,
capabilities, presence, activation, approval, usage, events, history
decoding, the runtime adapter contract, the provider registration, and the
AI catalog (every AI DevPULSE knows, as data). It is engine-free pure data
(its exact deps are in §2). The provider crates
`dpl-ai-<vendor>` under `crates/ai/providers/`, plus `dpl-ai-browser-auth` and
`dpl-ai-imagine`, are engines. `dpl-ai-accounts` (the activation ledger, held
in memory) and `dpl-ai-profiles` (provider profiles) are pure data with
their ports; `dpl-backend` keeps them (plan `backend-postgres` BE2).
`dpl-ai-host` (`crates/ai/host`) holds host work that spans providers:
`presence` (asking each vendor's tool whether the operator is signed in) and
`usage` (the census of provider usage adapters). The app wires AI to chat;
`ai_backfill`, which reads chat history to publish usage facts, is that wiring
and stays in the app.
`chat/*` owns chat: `dpl-chat-core` is the pure document/domain layer and
window/windows/renderers are surfaces. Chat depends on `dpl-ai-core`; no
`crates/ai/*` crate depends on a `crates/chat/*` crate (gate-enforced), with
the one named exception below.

`dpl-ai-codex → dpl-chat-projects` carries an explicitly leased candidate
profile into every owned provider child. The project owner validates paths,
links and identities; Codex owns process/protocol policy. A valid candidate
does not enable native resume or standalone support without qualification.

The named Codex standalone entry additionally uses pinned `process-wrap`
inside its private lifetime module; it does not widen the dependency-free
`dpl-proc` leaf. Windows launch assigns the child to a job before execution.
Explicit/drop cleanup signals that job and boundedly reaps its direct child.
The wrapper cannot prove job emptiness; cleanup returns an explicit error and
the caller retains its profile lease for its process lifetime. The std backend
also lacks kill-on-job-close. Complete tree exit and parent-crash containment
remain unqualified. Unix interactive launch is
refused until foreground terminal ownership and lifetime containment are
implemented. Neither backend is advertised as qualified portable support.

`dpl-chat-window → dpl-workflows` is an ordinary surface→document edge
(the `dpl-editor → dpl-doc` direction): the chat surface renders the
brainstorm board document and emits its typed ops; the host owns all IO.

## 2. Ceilings (exact sets, gate-enforced)

| crate | direct deps are EXACTLY | why the ceiling exists |
|---|---|---|
| dpl-proc | ∅ | quiet spawning and bounded child-output capture are dependency-free; named adapters still own executable/argument policy |
| dpl-comp | serde, serde_json | AI-editable comp truth stays pure data |
| dpl-workflows | serde, serde_json, dpl-comp, dpl-doc | workflows are documents, not code paths (D3); wire contract `schemas/*.v1.schema.json`, pinned by test (dev-dep jsonschema — dev-deps sit outside this ceiling; see workflow-doctrine.md) |
| dpl-doc | serde, serde_json, dpl-coldlight | slide truth + the ONE styling edge (below) |
| dpl-tools-deps | serde, serde_json, sha2 | the depot resolver trusts nothing else |
| dpl-roots | serde, serde_json, toml, dpl-volume | portable library configuration, identity and layout; no capture, egui or process dependencies. Drive and folder identity comes only through dpl-volume (ST5c) |
| dpl-volume | windows-sys (Windows only) | drive and folder identity, read-only (ST5c, `portable-storage.md` §4h): the one crate that asks Windows for a folder's file ID and opens a folder by it. Nothing is written; Linux reads `/dev/disk/by-uuid` and `/proc/self/mountinfo` with std alone |
| dpl-chat-projects | serde, serde_json | project identities, archives and owned candidate profile links/leases; no egui, provider process, credential inspection or ambient workspace discovery |
| dpl-ai-core | serde, serde_json | the provider vocabulary stays pure data: no IO, egui, engine, process or chat dependency; chat depends on it, never the reverse. `serde_json` parses the AI catalog it embeds (AH1a): the vendored ACP registry and DevPULSE's own entries, compiled in, never read from disk or the network |
| dpl-landing | serde, serde_json | the landing policy is shared pure data |
| dpl-estate | fjall, moka, serde, serde_json | Ring-0 persistence, no app types |
| dpl-intent | ∅ | the operator-intent proof must never learn to serialize, clone, or arrive over a wire (signal-ledger plan §9.3) |
| dpl-svg | ∅ | the icon-subset SVG law is dependency-free — parsing, flattening, and stroking are owned (ADR-015) |
| dpl-backend | dpl-ai-accounts, dpl-ai-core, dpl-ai-profiles, dpl-proc, dpl-workflows, postgres, serde, serde_json, sha2, uuid | the one backend adapter (plan `backend-postgres` §3.2): the only crate that knows which engine holds the lasting records. Domains declare ports in their own pure crates (`dpl-ai-core` bots, `dpl-ai-profiles` profiles, `dpl-ai-accounts` the activation ledger, `dpl-workflows` taxonomy); this crate implements them, so it depends down on those crates and never on a surface. No egui, no TLS (the backend is reached on this computer only); `sha2` checks each applied migration; `uuid` makes the records' UUIDv7 ids; `dpl-proc` runs the depot's Postgres tools quietly in carried mode (§3.9) |
| dpl-grant | serde, serde_json | the one approval and scoped-grant primitive (plan `ai-drives-the-app` §4.1) stays pure data: no IO, egui, engine or provider dependency. Every domain consumes it; it consumes none. Its card is painted by ColdLight (`patterns/grant.rs`) |

Adding an edge to these crates is a DECISION: amend the table here + in
the audit, same commit, with the reason.

## 3. Standing exceptions (recorded, not hidden — each removal is its own pass)

- **dpl-doc → dpl-coldlight**: `Look`/`resolve` speak the token
  vocabulary (fonts, inks, moods). The document REFERENCES tokens; it
  never paints. (Pulling the token IDS into a paint-free crate would
  remove this edge — a ratified later pass, not a drive-by.)
- **dpl-seam → dpl-coldlight**: the envelope serializes tone/token ids.
- **dpl-fabric → dpl-hub + dpl-ai-core + dpl-intent**: facts carry Route,
  provider types, and the intent gate's mode/cause/channel. The fabric is a
  side rail, not a layer violation; reusing the gate's types avoids a
  mirrored vocabulary.
- **dpl-video / dpl-vector / dpl-backdrop are egui-linked**: they are
  SUPPORT crates (players, paint math), deliberately above the engine
  line.
- **dpl-lottie-render lint override**: the C++ FFI leaf carries a
  per-crate `[lints.rust] unsafe_code = "allow"` (the C API demands
  `unsafe`; every other crate but dpl-volume inherits the workspace
  deny) — allowlisted in the audit's hygiene check. The app spawns it,
  never links it.
- **dpl-volume lint override and `-sys` link** (ST5c, ruled 2026-12-10,
  `portable-storage.md` §4h): a linked folder follows its folder by the
  drive's serial and the folder's file ID, and reading or opening by
  those on Windows takes Win32 calls (`windows-sys`). The crate carries
  its own `unsafe_code = "allow"` with
  `clippy::undocumented_unsafe_blocks` denied, so every block states why
  it is sound. Unlike dpl-lottie-render it is linked, not spawned; its
  calls only read (volume enumeration, `FILE_ID_INFO`, `OpenFileById`,
  `GetFinalPathNameByHandleW`, `GetVolumePathNamesForVolumeNameW`).
  Allowlisted in the audit's FFI and hygiene checks.
- **The devtools owed list** (until A5 moves each into `crates/devtools/`;
  the audit's `OWED` in `crates/xtask/src/devtools.rs`): `egui-pilot-ai-runtime`,
  `-transport`, `-runner` and `-cli`, `dpl-chat-testkit`,
  `dpl-coach-overlay` and `dpl-desktop-spike`. `egui-pilot-ai-lab` is NOT on
  it: the Workbench hub's Test Lab and Experiments link it, and the Test Lab
  ships (operator, 2026-12-04, through the approval card).
- **crates/desktop-spike/**: orphan spike probes (never a dep of `app`);
  workspace member; Linux-gated AT-SPI/x11rb. Operator may delete later.
- **crates/coach-overlay/** (`dpl-coach-overlay`): ratified **devtools-only**
  overlay process (ADR `coach-overlay-adr.md`); never a dep of `app`;
  Linux X11 backend first. Production builds must not wire it.
- **crates/coach-inventory/** (`dpl-coach-inventory`): C2d lightweight
  target inventory (XDG cold catalog + AT-SPI desktop-root census);
  egui-free; never deep-walks; consumed by `dpl-hub-coach` (never by
  `app` directly).
- **crates/coach-fabric/** (`dpl-coach-fabric`): C2e budgeted Tier A
  fabric mint for one selected target; egui-free; may depend on
  inventory; consumed by `dpl-hub-coach` (never by `app` directly).
- **crates/hubs/coach/** (`dpl-hub-coach`): Operator Coach Import UI
  (C2f) + the Foundry console, Profile card, and evidence-resolved Pick
  (S3b); depends on inventory + fabric + runtime + pack +
  `egui-pilot-ai-protocol` (identity types) + `dpl-roots` (userdata
  ring for the registry/analytics roots — the same edge other hubs
  hold); spawns `dpl-coach-overlay` binary only (never a crate dep on
  overlay).
- **crates/coach-pack/** (`dpl-coach-pack`): S3a pack registry (seam
  ADR §3/§7.4/§7.7): fingerprint bundles, evidence-weighted resolver,
  schema-1 TOML packs under a root-agnostic `packs/<app-id>/pack.toml`
  registry, promote-only law in types; egui-free; may depend on
  inventory + coach-fabric + coach-runtime + `dpl-fabric` + `dpl-ledger`
  + `egui-pilot-ai-protocol` (S2 rehomed the identity spine —
  `AppId`/`CellKey`/`PackId` — and the transport rung into
  `egui_pilot_ai_protocol::seam`; this crate imports them, no re-export
  shims); consumed by `dpl-hub-coach`; never a dep of `app` directly.
  Its `foundry` module is the S3b Fabric Foundry v0 (seam ADR §3.5): the
  staged, checkpointed pipeline (census → resolve → fabric → probe →
  induct → battery → publish) that builds pack cells on disk under
  `packs/<app-id>/foundry/`, resumable after a kill, purge/remake
  first-class (purge trashes into `packs/.trash/`, never destroys).
  Every probe/battery run publishes an S1 seam span on a local signal
  fabric drained by `dpl-ledger` into the same Parquet layout the app
  and daemon write.
- **crates/coach-runtime/** (`dpl-coach-runtime`): FabricGraph bridge
  (session resolve / invoke / extents + reality presence); egui-free;
  may depend on fabric + inventory; never a dep of `app` directly. The
  verb CATALOG is not here — S2 rehomed it to
  `egui_pilot_ai_protocol::seam::seam_verb_catalog()`; this crate is
  the engine behind the verbs, not the vocabulary.
- **crates/coach-daemon/** (`dpl-coach-daemon`): localhost Axum
  TRANSLATOR onto the protocol seam (ADR `docs-history-2026-10-12:docs/plans/coach-control-plane-adr.md` +
  S2 `docs-history-2026-10-12:docs/plans/coach-seam-s2-protocol-rehoming.md`); never a dep of `app`; agent
  hop = HTTP; app hop = runtime AT-SPI; overlay remains painter-only
  under overlay ADR. May depend on `egui-pilot-ai-protocol` (verbs
  parse to `seam::SeamVerb` at the HTTP edge; answers are
  `seam::EffectContract`; `/events` speaks `seam::SeamEvent`) +
  `dpl-fabric` + `dpl-ledger` (seam ADR S1): every verb
  execution/refusal publishes a seam span on a daemon-local signal
  fabric and the ledger writes it to the same Parquet layout the app
  uses — the files are the meeting point between the two processes.
  (`dpl-fabric`'s private `TransportRung` copy is held to the protocol's
  wire labels by a daemon test until its own retirement micro-slice —
  S2 plan §4.1 deviation.)
- **Teacher-dev T0** (program `docs/plans/coach-teacher-dev.md`):
  `egui_pilot_ai_protocol::seam` grows `TeacherMode` / `GoalId` /
  `TeacherGoal` / `TeacherEvent` (sibling to observation `SeamEvent`,
  not merged with it). `dpl-fabric` mirrors a serde-free `TeacherFact`
  as `SeamEvent::Teacher` — **no** new protocol edge on fabric (same
  law as `TransportRung` / `SeamAgency`). `dpl-ledger` projects those
  as `teacher.*` row types on the existing `seam` domain;
  `seam_reliability` skips the prefix so a goal/step cannot become a
  fake verb. Capability `seam.teacher-dev` is honest-Unsupported on
  the pilot pipe. No new crate. Clyffy/hub/daemon untouched this cut.

- **Instances still compiled in** (the census law, §4; each removal is its
  own pass):
  - the AI catalog, `include_str!` in `dpl-ai-core` (AH2);
  - the built-in workflows, `workflows()` in `dpl-workflows` (its own plan);
  - `painter_of`, which picks a painter by component id rather than by body
    kind (M3–M5);
  - the tool depot ids, constants in `dpl-tools-deps`, listed again in
    xtask (unscheduled);
  - the pinned test lists of live adapters (`"codex"`, `"grok"`) and usage
    adapters (AH2).

## 4. The laws every new crate inherits

- **One concern.** The lib.rs doc-header names it in one sentence; if the
  sentence needs "and", it is two crates.
- **Naming**: `dpl-` prefix; kebab ids; grouped folders (`ai/*`, `chat/*`,
  `hubs/*`) when a family exceeds ~3 crates. Stated exactly, because this
  law was prose-only until 2026-07-30 and drifted where nobody looked: a
  crate is `dpl-` + its folder; a BINARY is kebab-case; a `src/bin/*.rs`
  file is snake_case with its binary name DECLARED (`[[bin]] name` +
  `path`). The declaration is not ceremony — cargo auto-discovers an
  undeclared file and the FILENAME becomes the shipped binary name, which
  is how `browser_cli` shipped underscored while every sibling was kebab.
  RATIFIED exceptions, listed beside the audit that enforces this:
  `devpulselabs` (the exe), `xtask` (cargo's own convention), and the
  `egui-pilot-ai*` family, which stays unprefixed as its own product
  surface (operator ruling 2026-07-30 — "not everything has to be dpl-").
  A new exception amends this bullet and the audit table in the SAME
  commit. A developer-only crate lives in `crates/devtools/<tool>` and is
  named `dpl-dev-<tool>`; a `dpl-dev-` crate lives nowhere else.
- **Census law** (code defines kinds, data declares instances;
  `.ai/patterns/README.md`):
  - a list of KINDS (painters, provider protocols, stage kinds, cards,
    hubs, harness flags) has ONE registry function, and a census test (or
    the structure audit) fails when the code and the list drift. Nothing
    else enumerates;
  - a list of INSTANCES (templates, workflows, AIs, roles, rooms, tool
    entries, app packs) is the set of data files in its one folder, which
    one test loads against its schema. A compiled-in copy is only a seed.
    The instances still compiled in are §3's standing exceptions.
- **Document law**: persisted JSON carries `"schema": "dpl.<kind>/<major>"`;
  `load` refuses a newer major; `save` is pretty-LF via tmp →
  bak-step-aside → rename (`dpl_doc::save_json`). Documents that still
  carry an integer `v` are owed (`.ai/patterns/documents.md`).
- **Golden patterns**: `.ai/patterns/` says, boundary by boundary, where
  each new kind and instance goes and how it is named. A new domain built
  on a pattern ships with zero new exceptions; each pattern lists its
  existing debt.
- **Component law** (LS1, R285): every slide template carries a
  `component.json` (`dpl.component/1`, `schemas/component.v1.schema.json`)
  beside its code — its slots, props, variant axes and examples, and the one
  source of its gallery demo. A contract only grows: the `contracts` phase
  of `cargo green` compares each with its copy on `main` (same version means
  unchanged; a raised version keeps every slot, prop, axis and option),
  using `dpl_doc::component::evolution_problems`.
- **ADR-009**: external capability = subprocess/service behind a seam
  (ffmpeg, pdftoppm, aerender, ThorVG, ComfyUI). `-sys` FFI links are
  allowed in exactly one leaf: `dpl-lottie-render`.
- **Surfaces paint ColdLight only**: color from tones/ramps, size from
  Fluid, no blur, hard shadows (doctrine.md owns the mechanics).
- **Signals**: mutations publish on the ONE fabric, stamp-at-publish,
  batching laws (signal doctrine owns the mechanics).

## 5. New-crate checklist (copy into the PR description)

1. Layer named (§1) and the member entry placed in that order in the
   workspace `Cargo.toml`.
2. `version.workspace` / `edition.workspace`; effective `publish = false`;
   `[lints] workspace = true`.
3. lib.rs doc-header: the one concern + its dep ceiling in a sentence.
4. Tests colocated with what they verify: an inline `#[cfg(test)] mod
   tests` for a small module, a colocated `tests.rs` (or `tests/` submodule)
   for a larger one; a crate-level `tests/` folder only for a real-exe drill
   or a standards corpus (no separate test crate unless it
   drills a real exe).
5. If the crate is a document/engine crate: add its ceiling or egui-free
   census entry to the structure audit + §2/§3 here, same commit.
6. If it registers things: the registry fn + census test land WITH the
   first registered thing.
7. If only developers run it: `crates/devtools/<tool>`, named
   `dpl-dev-<tool>`, and no product crate depends on it (§1, devtools).

## 6. The audit (what fails the gate)

`cargo xtask structure` (runs inside `cargo green` after the spawn
audit): ceiling exact-sets (§2) · egui-free census · no lateral hub deps ·
`-sys` only in dpl-lottie-render · no `crates/ai/*` crate depends on a
`crates/chat/*` crate, except `dpl-ai-codex → dpl-chat-projects` (§1) ·
manifest hygiene (lints + publish) ·
no orphan crate folders (allowlist §3) · harness-flag census (flags
parsed in `crates/app/src/main.rs` + `--content-root` ⇔ AGENTS.md's
list, both directions) · Cursor's generated pointers ⇔ `.ai/`
(`cargo xtask ai sync --check`: none missing, edited or stray) · the naming law (crate = `dpl-` + folder · kebab
binaries · snake `src/bin` sources, with §4's ratified exceptions) · the
devtools boundary (§1): no devtools crate in what the release build links
(the resolved graph from `devpulselabs` and `dpl-lottie-render`, normal
edges, every platform), no product crate depending on one (normal or build;
the app's optional edge excepted), and `crates/devtools/<tool>` named
`dpl-dev-<tool>`. After clippy, `cargo green` also checks the app with its
devtools feature on (clippy, every target), so developer code cannot rot
unseen; a check, not a build, because a release build with the feature
would replace the exe the operator runs.

## 7. The drift ratchet (2026-08-04)

`cargo xtask drift` (runs inside `cargo green` after the structure audit)
counts named ways a surface bypasses ColdLight, per crate, and compares
them to `docs/design/drift-baseline.tsv`. **Any INCREASE fails the gate.**

Why it exists: ColdLight generates a whole visual language, and nothing
ever *required* a surface to use it. The result was invisible — at the
time this landed, `compose()` had **6 call sites in the entire workspace**
while painters named stock egui families and improvised colors beside it,
and every pass still reported green. A design system nothing is forced
through is decoration.

The classes: `family-bypass` (names a stock egui family instead of
`cl::type_id`/`cl::styled_type_id`, which is what kept the trait `font`
axis dead) · `raw-color` (a color INVENTED from literal channels) ·
`alpha-op` (hand-rebuilds a token's alpha instead of `cl::alpha`) ·
`stock-control` (interactive widget outside the trait system) ·
`legacy-frame` (pre-trait bespoke helpers).

`raw-color` and `alpha-op` were one class until 2026-08-04, and merging
them was a measurement bug worth remembering: it reported 30 violations
in `crates/slides` where only 7 were invented colors and 23 were correct
tokens being re-alphaed by hand. The distinction is the constructor's
FIRST argument — literal channels vs. an existing color's `.r()/.g()/.b()`.

### 7.1 ColdLight may not hardcode a color (hard zero)

Separate from the ratchet and NOT grandfathered: `crates/coldlight/src`
must contain zero literal-channel color constructions. Until 2026-08-04
it contained eleven — `surface::WELL…HAIRLINE`, `ink::STRONG…ANNOTATE`,
a seam cut and two white sheens — so the generator emitted ~600 curated
ladder colors while the five surfaces every screen actually paints were
hex typed by hand. `surface::WELL` was byte-identical to `ink-950`: these
were derived from the ladder once and then frozen, and drifted after.

They are now `{hue, step}` refs in `tokens/slots.json` (the 9th authored
source) resolved by `generate_slots`. **A slot is retuned by changing its
STEP, never by typing a color** — the curve owns the spacing, which is
the entire reason the curve exists. There is deliberately no `rgb` escape
hatch in `slots.json`.

This rule is also what keeps a future non-egui emitter (CSS vars, TS
tokens for React) honest: a value hardcoded in Rust is a value that
silently would not export.

Honesty rules, because a dishonest counter is worse than none:
`crates/coldlight` and `xtask` are exempt (implementation and census
respectively) · comment lines never count · test modules never count ·
`ui.label(` is deliberately NOT a class — text is text, and counting it
would add ~400 phantom violations.

Grandfathered debt is allowed; NEW debt is not. `--bless` only writes a
baseline whose counts went **down**; raising one needs
`--bless --allow-raise` and a reason in the PR. Migration passes drive
the number down and re-bless. **The number, not an agent's report, is the
evidence that a pass improved the codebase.**

Sibling laws: `doctrine.md` (treatments/paint) · `design-system.md`
(composable UI model) · `signal-doctrine.md` (facts) · ADR-009
(subprocesses) · the two-libraries law (`wiredfront-experience.md` §7).
