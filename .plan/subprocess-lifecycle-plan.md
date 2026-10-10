# Subprocess lifecycle and dependency architecture plan

## Objective

Define the real process model for external capabilities (media, render, coach, and helper binaries) so they are:
- authored as first-class capabilities
- started lazily when a domain becomes active
- idle/inactive when not needed
- easy to maintain
- grounded in production best practice
- explicit about errors instead of hiding them behind compatibility layers

## Scope

This pass covers the architecture and process-management pattern, not a broad rewrite of unrelated systems.

## Grounded evidence from the codebase

- [README.md](README.md): external capability is a subprocess behind a seam.
- [docs/design/architecture.md](docs/design/architecture.md): ADR-009 and the layer law require subprocess leaves and clean ownership.
- [crates/video/src/clip.rs](crates/video/src/clip.rs): shows the exact lifecycle bug pattern when a stop flag races the first frame.
- [crates/video/src/lib.rs](crates/video/src/lib.rs): the actual media subsystem should be structured around explicit runtime capability ownership.

## Target design

### 1. Capability-first model
Each helper capability will be represented as an authored spec, not as ad-hoc `Command::new` calls in UI logic.

Required fields:
- `id`
- `domain`
- `binary`
- `args`
- `cwd`
- `env`
- `platform_constraints`
- `lazy_start: true`
- `auto_start: false`
- `ready_check`
- `idle_timeout`
- `restart_policy`
- `log_sink`

### 2. Supervisor-owned lifecycle
A single manager owns:
- process registry
- spawn lifecycle
- health checks
- restart policy
- graceful stop
- idle shutdown
- failure reporting

The UI/domain asks for the capability; the supervisor resolves and manages it.

### 3. Activate on domain entry
The process starts only when the relevant domain becomes active, not at app boot.

Examples:
- media preview domain -> preview/render helper only
- workbench render domain -> configured render helper only
- coach overlay domain -> overlay capability only when routed in

### 4. Idle/inactive policy
When no active domain uses the helper:
- grace period before shutdown
- hard-kill if still not responding
- restart path retained in config
- no hidden long-lived background processes

### 5. Error surfacing
If a capability is mis-scoped, mis-imported, or mis-bound:
- fail loudly in the owning domain
- fix the seam immediately
- do not add silent shims or compatibility wrappers just to keep the app running

This is especially important while in pre-release.

## Execution strategy

### Phase 1 — architecture and naming
- define the capability registry shape
- name directories by concern and ownership
- keep helper binaries in clean subfolders
- avoid root-level ad-hoc helper files

### Phase 2 — process lifecycle contract
- codify the lifecycle states and health checks
- define spawn and stop semantics
- add explicit readiness assertions before a domain marks itself live

### Phase 3 — domain wiring
- bind domain entry events to capability activation
- ensure each capability is only started when needed
- add idle drain and recovery

### Phase 4 — maintenance and upgrades
- keep per-capability config in one place
- add easy updates for args, env, paths, binary names
- make missing tool failures clear and actionable

## Success criteria

- no hidden helper processes created in arbitrary UI code
- no process lifecycle bugs caused by racing the first frame
- each external capability is owned by a named manager
- startup is lazy and domain-aware
- idle shutdown is deterministic
- errors surface clearly and are fixable at the right seam

## File action log

- 2026-10-09: created [.plan/subprocess-lifecycle-plan.md](subprocess-lifecycle-plan.md)
- 2026-10-09: updated [docs/design/architecture.md](docs/design/architecture.md) to codify pre-release clean structure and honest error surfacing
- 2026-10-09: implemented the first runtime slice in [crates/proc/src/process_manager.rs](crates/proc/src/process_manager.rs) and re-exported it from [crates/proc/src/lib.rs](crates/proc/src/lib.rs)
- 2026-10-09: wired domain activation/idle for real ffmpeg/lottie paths in [crates/video/src/lib.rs](crates/video/src/lib.rs), [crates/video/src/clip.rs](crates/video/src/clip.rs), and [crates/lottie/src/lib.rs](crates/lottie/src/lib.rs)
