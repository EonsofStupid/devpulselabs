# Chat room tabs, local storage and cross-device sync

**Operator review draft · 2026-12-13 · PR #365 head a4684baa.** This is a proposed delivery sequence for the native Chat peer window. The first acceptance decision belongs to the operator using the app. The video handoff PR and the running builds have independent review cycles.

## 1. What the operator should experience

Open Chat. General, provider conversations and the global provider rail are available. Choose **New room → Debate**, name it *Cache design*, and choose a group configuration. Add two seats from the same *Skeptic* role, assign Claude to one and Codex to the other, and give Clyffy its own seat with a visible backing provider. Preview the shared role instructions, the speaking order and who controls the floor. Create the room. A named tab appears at the top and gains focus. The machine's providers and their sessions are still reachable on the left.

Open a second room called *Episode planning*. Switch to General while a reply streams in *Cache design*. Its tab indicates activity. Return to the first room and see the same transcript, composer draft and scroll position. A message identifies its seat, role and actual provider, for example **Skeptic · Claude**. Selecting the author reveals the role revision, connection and native session. A contextual Content action may save an explicitly selected chat artifact into the active video project. The room and its history survive that navigation.

| Scope | Visible and recoverable state |
| --- | --- |
| Global Chat window | General, provider and More AIs entry points, Content and Social, discovery rail, project switcher. Room creation adds a tab to this shell. |
| Project and device | Open room tabs, order, focus, drafts and viewport positions restored on this device. Reopening a closed tab retrieves the same room. Closing a tab, leaving a room and deleting data are distinct actions. |
| Room | Named membership, role and connection assignments, turn policy, timeline, active turn and unread activity. Creating another room reuses global profiles and role definitions. |
| Participant | A stable seat with its own instruction revision and provider binding. A second Skeptic gets a separate seat and native session, including when both use the same provider. |

On a wide window retain the full left rail. On a narrow window retain its compact form and one-action access to provider status and sessions. Use tab overflow and keyboard focus when many rooms are open. Preserve the existing domain navigation when moving to Content or Social. [Window and rail implementation](../../crates/chat/window/src/lib.rs) · [Earlier rail reference](../proof/c2a-providers-rail/before-rail.png) · [Compact rail reference](../proof/c2a-providers-rail/before-compact.png)

## 2. Existing work to extend

| Current owner | What exists and where the rewrite starts |
| --- | --- |
| Native window | `title_and_tabs` sizes for the connected providers and four fixed entries. `connected_tabs` and `rail_subscriptions` filter by activation. Give rooms typed tab identities and separate the active conversation from provider browsing. Drive availability from the full inventory. [Window](../../crates/chat/window/src/lib.rs) |
| Room definitions | Debate, Brainstorm, Council, Author + Critic and Router are authored templates. The schema supports fixed, round-robin, selector and router policies with phased participation. A running room needs its own ID, seats, cursor, coordinator and log. [Room library](../../crates/chat/core/library/rooms) · [Schema](../../schemas/room.v1.schema.json) · [Role research](../research/chat-rooms-and-roles.md) |
| Provider runtime | Runtime events and drafts are organized by provider/session. Some host requests are keyed by a session string or restricted to one pending load per provider. Extend the typed session bindings and route responses, approvals and cancellation by project, room, seat, provider and outstanding turn. Switching tabs changes only the view. [Runtime](../../crates/chat/runtime/src/lib.rs) · [Host](../../crates/app/src/chat.rs) · [Native loading](../../crates/app/src/chat/native.rs) |
| Storage | PostgreSQL already serves account, profile, bot and taxonomy ports. Its schema has AI profiles, settings, bot assignments and tasks. The filesystem history reader, immutable project copies, rebuildable Turso media index and Fjall/Moka estate each have a narrower responsibility. [Backend](../../crates/backend/src/lib.rs) · [AI schema](../../crates/backend/migrations/V0003__ai.sql) · [History reader](../../crates/chat/store/src/lib.rs) · [Project copies](../../crates/chat/projects/src/lib.rs) · [Estate](../../crates/estate/src/lib.rs) |

The project status records the disposition of all 206 entries from the retired checkout, including 18 chat entries matching the current files. The current review head has a separate evidence gap for live subscription turns, mixed rooms and per-participant resume. [Reconciliation and current qualification](../status.md)

## 3. Provider identity, configuration and turn-taking

Keep one catalog and one typed capability contract per service domain. Discovery should present each known connection's **installed location, running state, sign-in evidence, chat capability and last check** independently. Show unknown or unavailable evidence explicitly, with a reason and a suitable next action. A signed-in Grok, Claude or Codex/ChatGPT installation remains visible even when project resume is pending qualification. Vendor naming can group related clients while preserving which client and account actually handles the turn. A sign-out during a room leaves the seat and conversation visible and pauses the affected turn. Machine-specific trust and sign-in evidence stay device-scoped. [Provider requirements](chat-native-program.md) · [Activation and host wiring](../../crates/app/src/chat.rs)

Keep **Add connection** reachable from the rail and room picker. Offer native subscription, API-key and custom endpoint profiles through the existing profile system, including Z.AI. Show which account and billing path the role will use. Saving a profile, validating credentials, sending a real turn and resuming a session are separate capability checks. The proposed key-backed adapter needs an approved credential reference and transport design under the runtime ADR. Local secrets are excluded from room rows, transcripts and telemetry. Each native adapter owns its vendor session and an approved, copy-only project archive. An API connection can have an app conversation ID even when its provider offers no native session file. [Profile model](../../crates/ai/profiles/src/lib.rs) · [Provider runtime ADR](chat-provider-runtime-adr.md) · [Project storage](chat-project-storage.md)

Use the current RM2 room log and tabs, RM3 participant/context binding and RM4 orchestration sequence. Keep template, role, backing connection, and turn policy individually selectable. Pin the template and role revisions on room creation. Each participant receives the shared attributed timeline up to its own durable context cursor, plus its own instructions. A Clyffy room seat identifies the subscription, API or local backing selected for that seat. General retains its own Clyffy conversation. [RM2–RM4](chat-native-program.md) · [R303, R319 and R320](../requirements.md)

| Mode to demonstrate | Operator-visible proof |
| --- | --- |
| Round-robin | With three named seats, finish A → B → C → A. Switch tabs mid-turn. Show who is next and what happens if B disconnects. |
| Raise hand, operator moderates | Two seats request the floor. The operator grants one, can pass or pause, and sees the pending request survive a restart. |
| Clyffy moderates | Show Clyffy's backing connection and its floor grant in the transcript. A human override stops further dispatch until resumed. |
| Fixed, selector and router | Follow an authored order, select a contributor, and route one task using the declared policy. Record who was chosen and whether the handoff completed. |
| Independent research and synthesis | Run private contributions within a parallel phase. Publish attributed results when that phase calls for them and record what context the next seat receives. |

Raise-hand and Clyffy moderation are explicit product requirements. Their execution needs to be added and demonstrated alongside the existing schema policies. [Operator notes, R303](../requirements.md) · [Group-chat specification §4.8](chat-native-program.md) · [Typed policies](../../crates/chat/core/src/rooms.rs)

## 4. Who owns each write

| Component | Ownership and behavior |
| --- | --- |
| Local installer · SQLite | Durable local rooms, messages, roles, profiles, agent memory, audit records, drafts, native bindings and the pending sync queue. Standalone use works offline. In a linked project, SQLite also holds the acknowledged server view and pending edits. Commit a user action and its outbox entry atomically before showing it as queued. Use one durable-store interface from the UI. |
| Deployed service · PostgreSQL | Authority for synchronized identities, agent registry, project membership, room history, shared memory/configuration and accepted audit events. The service accepts or rejects each scoped change and returns a revision. Device-only drafts, paths, grants and credentials have separate ownership. |
| Moka | Cache a bounded window of recent messages (initial target 50), participant display metadata and room context. Key by account/project/room and revision where needed. Invalidate on committed changes, evict on idle and capacity limits, and reload older pages from SQLite. Eviction may change latency only. [Moka cache builder](https://docs.rs/moka/latest/moka/sync/struct.CacheBuilder.html) |
| Tokio | Bounded mpsc routes commands to their owning task. Broadcast delivers turn progress, presence and coalesced token deltas to active views. Rehydrate a lagging view using its durable cursor. Persist turn start, final response and terminal state. Interrupted partial responses are labeled when exact streaming replay is unavailable. [Tokio broadcast semantics](https://docs.rs/tokio/latest/tokio/sync/broadcast/index.html) |
| Remote Clyffy | Prefer a scoped central API for Rust or Go workers. Register capabilities, heartbeat, lease tasks, renew ownership, stream attributed progress and commit completion under the current lease. Fence expired attempts. Surface ambiguous provider execution after a crash for reconciliation before a potential second billed turn. Local adapter processes keep their existing named launch and permission boundaries. |
| Telemetry | Feed a bounded, asynchronous outbox from selected existing Fabric/ledger events. Persist event IDs for server deduplication and expose aggregate queue age, latency, cache hit rate and failed turns in internal room and overview views. Exclude prompt bodies and credentials by default. [Fabric](../../crates/fabric/src/lib.rs) · [Ledger](../../crates/ledger/src/lib.rs) |

The local blocking SQL thread is a desktop implementation detail. The deployed worker contract needs its own authorization, versioning and lifecycle. Record external reach and amend the process-boundary ADR before adding a gateway or worker connection. The desktop UI stays pure Rust and in-process. [Backend worker](../../crates/backend/src/worker.rs) · [External reach inventory](external-reach-inventory.md)

## 5. Synchronization and recovery

1. Generate a stable operation ID at submission. Atomically store the local record and pending operation. The UI distinguishes queued, accepted, rejected and interrupted.
2. The service checks current project membership and expected revision, deduplicates retries, then commits the change, audit record and ordered change entry together. Serialize cursor allocation with commit order per synchronized stream. Use tombstones and explicit conflicts for concurrent changes to shared configuration. A revoked device's offline edit can be rejected without losing the user's local draft.
3. PostgreSQL LISTEN/NOTIFY wakes the gateway after commit. Use an opaque wakeup and fetch authorized rows from the durable log. On connection or reconnect, commit LISTEN first, then catch up from the last applied cursor. Use snapshot plus cursor for a new device or an expired history window. Persist incoming changes and the advanced cursor together on each device. [PostgreSQL LISTEN](https://www.postgresql.org/docs/current/sql-listen.html) · [PostgreSQL NOTIFY](https://www.postgresql.org/docs/current/sql-notify.html)
4. A second device may read authorized history and see which seat produced it. Native resume on that device requires its own qualified connection. Never start a second generation simply because a client retried a send, a tab reopened or a lease expired.

## 6. Migration and compatibility

R312 and the backend plan describe a carried PostgreSQL 19 desktop backend, a portable dump and future Dragonfly use for live chat. The requested installer/server split changes these decisions. Propose SQLite for installer chat and PostgreSQL plus notifications for deployed chat. Keep current users' carried data readable throughout adoption. Amend the governing backend plan, Chat program and architecture audit with the approved scope. Other media index, vector and estate migrations remain distinct decisions. [Existing backend plan](backend-postgres.md) · [R312](../requirements.md) · [Architecture](../design/architecture.md)

Reuse the existing persistence ports and add only the room and sync operations they lack. Import a consistent source snapshot in a scratch library first. Verify IDs, records, membership, profile/bot/task relationships, transcripts, and per-seat archive checksums. Exercise interruption and a second run with zero duplicate writes. The SQLite installer needs its own versioned schema, backup and restore. Rebuilding the disposable media index is a separate operation. In deployed mode, desktop shutdown releases its connection and the service continues running. [Existing migrations](../../crates/backend/migrations) · [Index recovery](../../crates/index/src/lib.rs) · [Carried backend lifecycle](../../crates/backend/src/carried.rs)

R320 requests project-local, Git-ignored chat records under `.ai`. Existing code writes immutable archive revisions under the portable library and a project marker in the workspace. Propose a Git-ignored archive location under the bound project's `.ai`, indexed by project, room, participant and native session. Preserve immutable vendor-format copies when supported, keep provider homes intact and keep credentials out. Qualify copy, checksum, restart, restore, and Git ignore on a scratch project. Retain the existing library archive as a readable import source and choose one active archive destination per bound project. [Current archive contract](chat-project-storage.md) · [Archive implementation](../../crates/chat/projects/src/lib.rs)

## 7. Delivery sequence for operator review

1. **Restore the workspace and open a real second room.** Extend RM2. Use the existing rail screenshots as visual references. Prove full/compact rail, catalog, top tabs, overflow, keyboard focus and independent room drafts. Let the operator create, switch, close, reopen and restart with persisted room identities.
2. **Qualify people and sessions.** Extend RM3. Prove one native Codex turn and resume, then Claude independently, followed by both Skeptic seats together. Include Clyffy's visible backing, Grok discovery and capability checks, and separate API-key/custom connection drills. Show the actual unsupported state for every unqualified operation.
3. **Qualify group behavior.** Extend RM4 and the existing templates. Run the five mode drills in §3, with stop/skip and provider failure. Compare the same role and prompt across two providers from the transcript.
4. **Qualify installer, sync and remote execution.** Exercise real SQLite and PostgreSQL, offline submission, reconnection on two devices, concurrent edits, lost notifications, worker failover and independent device trust. Gates for local durability belong in step 1. Deployment wiring can follow native workspace review.
5. **Connect the approved workspace to teaching workflows.** Carry the active project and artifact identity into Content/Video. Save a chosen script section to its storyboard thumbnail and reopen the same room from the artifact. Video/storage catalogs and Adobe integrations follow their own scoped plans. [Existing video handoff](explainer-guided-workflow.md)

## 8. Evidence required before calling this the golden pattern

- **Native experience.** Capture the same real window before and after room creation at wide and compact sizes. Record a keyboard-only tab switch, an overflowing strip and a reply landing in an unfocused room. Leave the tested dev build available for the operator's own run.
- **Attribution.** In one scratch project, run two same-role seats, a Clyffy seat and two simultaneous rooms using one provider. Verify transcripts, native bindings and copies, late replies, cancel and resume per seat, including colliding provider-native IDs and a project switch.
- **Recovery.** Restart offline, force Moka eviction, drop a notification and interrupt an acknowledgment. Compare durable event IDs, per-room order, assignments and outbox state on two clients. Verify a superseded worker cannot finalize another worker's lease. Check telemetry excludes credential and transcript fields.
- **Performance.** Measure input-to-first-paint, local queue wait, first-token latency and reconnect catch-up separately at realistic room sizes. Display measurements with sample count and scope. The design specifies no network or end-to-end microsecond guarantee.
- **Review gate.** Attach drills, database assertions and screenshots to the corresponding milestone. Record operator acceptance of the rail, room tabs, role assignment and live conversation before adopting these as the reusable UI pattern. This draft is planning evidence. Live operation and migration evidence come from the subsequent native builds.
