# The backbone — Postgres, one backend adapter, and bots

**R312 (ruled 2026-11-25); re-planned 2026-12-06.** On 2026-12-06 the operator
asked for the following (not recorded as a requirement):
- build on the running Postgres, with no Turso and no libSQL;
- one clear backend adapter, so the engine can be changed if it ever has
  to be;
- chat that works: a new chat starts from an example or a custom setup;
- a saved bot: a provider, instructions, tasks and a taxonomy boundary,
  kept until deleted;
- Redis or Dragonfly for chats;
- a platform that can be extended while it runs, with the chat developing
  it through our MCP servers.

**Status:** approved through the approval card on 2026-12-06, as written
(round `question-1796594574496-91396`), with the order in §4 and the
inventory rows in §7. BE0 was proven the same day (§8). BE1 landed (#351, #352). BE2,
saved bots and the AI stores off Turso, is built on its branch (§8); BE3 is
next.

## 1. Goal

One backend holds every relationship and every lasting record in DevPULSE
Labs:
- a bot to its provider and its tasks;
- a chat to its bot and its messages;
- a lesson to its project;
- the vectors that let all of it be searched by meaning.

It is Postgres with pgvector, reached through one adapter, `dpl-backend`,
the only crate that knows which engine is behind it. Chats also stream
live through a Redis-protocol store (Dragonfly), so the app, a second
window and our MCP servers can follow a chat and take part while it runs.

## 2. Ground truth (read 2026-12-06 on `3ea0d6d`)

| Store | Engine | Holds | Relationships | Where |
|---|---|---|---|---|
| Library index | Turso | `artifacts`: every media file | none | `crates/index/src/lib.rs` |
| AI accounts | Turso, a second file | activation evidence, permission mode | none | `crates/ai/accounts/src/lib.rs` |
| AI profiles | Turso, a third file | local and custom provider profiles | none | `crates/ai/profiles/src/lib.rs` |
| Estate | Fjall | editor documents, undo, last route | none | `crates/estate/src/lib.rs` |
| Signal ledger | Parquet | statistics events | none | `crates/ledger/src/lib.rs` |
| Chats | the vendors' own history, read in place; project journals | sessions | by folder only | `crates/chat/store`, `crates/chat/projects` |

**The chat today** (`crates/chat/window/src/new_chat.rs`). New chat has three
steps:
1. choose a ready AI;
2. give it a role: "Everyday assistant" or one of 11 built-in roles
   (`dpl.role/1`, `crates/chat/core/library/roles/`);
3. write a task, or "Try an example".

The role's instructions go into the first message. **Nothing is saved:**
there is no bot, no saved instructions, and no link to a task or boundary.

**Findings.**
1. No adapter. Each of three crates opens Turso itself, so changing the
   engine means editing every store.
2. Three database files cannot be joined. Nothing records that one thing
   belongs to another.
3. No vectors.
4. Postgres is running on this machine, in Docker Desktop. Nine containers
   belong to other projects. On 2026-12-06 the operator chose a dedicated
   DevPULSE container (§8).

## 3. Design

### 3.1 Standards followed

| Subject | Standard |
|---|---|
| Server | PostgreSQL 18 with pgvector (`pgvector/pgvector:pg18`, pinned by digest) |
| Client | The `postgres` crate (rust-postgres), synchronous, on the backend's own thread |
| Identity | UUIDv7 made by the app (`uuid` crate), so the ids sort by time on any Postgres |
| Time | `timestamptz`, always UTC |
| Schema changes | Numbered, forward-only SQL files. Each is applied in one transaction and recorded in `backend.migrations`. An app that finds a newer schema than it knows refuses to write |
| Names | Lower snake case, plural tables, `<thing>_id` foreign keys, one Postgres schema per domain; `on delete` stated on every foreign key |
| Access | `127.0.0.1` only, SCRAM password |
| Live layer | The Redis protocol (RESP). The container is Dragonfly, and Redis works with no code change |

### 3.2 The adapter

```text
chat window (surface) ──ops──▶ app (host) ──▶ dpl-backend ──▶ Postgres
                                                  │
                                                  └──────────▶ Dragonfly (live chats)
domain ports, in pure crates:
  dpl-ai-core::bots::BotStore · dpl-workflows::taxonomy::TaxonomyStore · dpl-chat-core (BE3)
```

- **Only `dpl-backend` knows the engines:** the driver, the SQL, the
  migrations, the address and the live layer. No other crate names
  Postgres or Redis.
- **Each domain declares a port:** a trait and its records, in its own pure
  crate. `dpl-backend` implements every port for Postgres. **To change the
  engine, write a new implementation of the ports;** no surface or domain
  code changes.
- **The app holds one `Backend`.** It runs on its own worker thread, and
  results reach the surfaces as events. A surface never waits on it.
- **Health is always visible.** The status bar shows "Backend: ready",
  "connecting" or "not reachable", with Retry and "Open the backend log".
  Chat still opens without a backend; saving a bot then says why it
  cannot.

### 3.3 Where the backend is: one address, machine-local

The library pattern keeps secrets out of the library, so the address and
its secrets live in the platform's state folder (the convention of
`crates/app/src/chat/project.rs`):

```text
%LOCALAPPDATA%\DevPULSE\backend\      ($XDG_STATE_HOME/devpulse/backend on Linux)
  backend.json    dpl.backend/1: mode, host, port, database, user; the live store's host and port
  secret          the database password, generated; never in the library or git
  live-secret     the live store's password (BE3)
```

| Mode | Who runs Postgres | Built in |
|---|---|---|
| **Installed** | Already running. Here that is the `devpulselabs-pg` container, which Docker Desktop restarts with the computer. The app is given its address | BE1 |
| **Carried** | The app, as its own subprocess from the tool depot | BE7 |
| **Service** | The computer's service manager | BE7 |

- `cargo xtask backend up`: on a computer with Docker, it creates or starts
  `devpulselabs-pg` with a generated secret and writes `backend.json`. It
  does what BE0 did by hand.
- `cargo xtask backend status`: the address, whether it answers, and the
  schema number.

### 3.4 Schema

| Migration | Schema.table | Columns | Belongs to |
|---|---|---|---|
| BE1 `V0001__backend` | `backend.migrations` | `version`, `name`, `applied_at`, `sha256` | — |
| BE2 `V0002__work` | `work.boundaries` | `slug`, `name`, `seeded`, `position` | — |
| | `work.tasks` | `slug`, `name`, `seeded`, `position` | `boundary_id` (cascade) |
| BE2 `V0003__ai` | `ai.provider_profiles` | today's columns | — |
| | `ai.provider_activations`, `ai.provider_settings` | today's columns | — |
| | `ai.bots` | `name`, `provider_id`, `instructions`, `example_role` (optional) | `provider_profile_id` (optional, restrict), `boundary_id` (restrict) |
| | `ai.bot_tasks` | — | `bot_id` (cascade), `task_id` (cascade) |
| BE3 `V0004__chat` | `chat.chats` | `title`, `provider_id`, `started_at` | `bot_id` (set null), `project_id` |
| | `chat.messages` | `seq`, `role`, `body`, `sent_at` | `chat_id` (cascade) |

The project, knowledge, library and estate tables follow in BE4 to BE6,
from the same list the 2026-11-25 version of this plan gave.

### 3.5 Bots in the chat (BE2)

**New chat** becomes:
1. **Choose a bot:** "Everyday assistant", your saved bots (each card shows
   its name, provider and boundary), or **+ New bot**.
2. **New bot / Edit bot,** a ColdLight card:
   - **Start from:** an example (the 11 built-in roles) or Custom;
   - **Name;**
   - **Provider:** the ready AIs first, each with its status;
   - **Instructions:** filled from the example, all editable;
   - **Boundary and tasks:** from the taxonomy, with a new task addable in
     place;
   - **Save,** and **Delete**, which asks first.
3. **What would you like help with?** Create chat: the first message carries
   the bot's instructions, as roles do today.

Rules:
- A bot stays until deleted.
- A bot whose provider is not ready says so and offers the fix.
- Deleting a bot leaves its chats, without the link.

**The taxonomy is data** (`dpl.taxonomy/1`). The seed is compiled in, and
the operator's own boundaries and tasks are rows, added while the app
runs. The proposed seed, from R302 ("Brainstorming under Development") and
R303 ("Dev: planning/research, img/creative"):

| Boundary | Tasks |
|---|---|
| Development | Planning, Research, Brainstorming, Code, Review, Testing |
| Content | Writing, Image, Video, Slides, Audio |

### 3.6 Chats, live (BE3)

- **Postgres is the truth** for every chat and message.
- **Dragonfly carries them live.** Each chat has one stream, `chat:<chat
  id>`. Each event (a message, a token delta, a tool call, an approval) is
  added as it happens. The app, a second window and our MCP servers can
  follow a chat and post into it. The stream is trimmed and is never the
  only copy.
- **Without Dragonfly,** chats still save and load. Only live following
  stops, and the status bar says so.
- **The container** is `devpulselabs-live`: Dragonfly, `127.0.0.1` only,
  with a password.
- **How vendor histories and project journals join the rows** is settled
  at BE3's start, from the chat runtime as read then.

### 3.7 Code layout

```text
crates/backend/                      dpl-backend, ENGINE layer, egui-free
  Cargo.toml
  migrations/
    V0001__backend.sql
    V0002__work.sql                  BE2
    V0003__ai.sql                    BE2
    V0004__chat.sql                  BE3
  src/
    lib.rs                           Backend::open(address) -> Backend; health
    address.rs                       dpl.backend/1: backend.json and the secrets
    migrate.rs                       applies migrations/, refuses a newer schema
    worker.rs                        the backend's own thread: requests in, results out
    ai.rs                            BotStore and the profile and account stores (BE2)
    work.rs                          TaxonomyStore (BE2)
    chat.rs                          ChatStore (BE3)
    live.rs                          the live layer over RESP (BE3)
crates/ai/core/src/bots.rs           Bot, BotDraft, BotId, BotStore (the port)
crates/workflows/src/taxonomy.rs     Boundary, Task, TaxonomyStore (the port)
crates/workflows/library/taxonomy/work.json   the seed
crates/chat/window/src/bots.rs       the bot card; new_chat.rs chooses a bot
crates/app/src/backend.rs            opens the backend, the status bar, routes ops
```

- `crates/ai/accounts` and `crates/ai/profiles` keep their rules and lose
  their Turso code in BE2. Their rows move once: copied, counts and
  contents verified, and the old `.db` files left untouched.
- `docs/design/architecture.md` and the audit table in
  `crates/xtask/src/main.rs` are amended in BE1's commit: the new crate,
  its ceiling, and its layer.

### 3.8 Tests and the gate

- **Real Postgres, nothing mocked.** Each test run gets its own scratch
  database, made and dropped by the gate.
- **`cargo green` gains a `backend` phase:**
  - it reads the test address: `DPL_TEST_BACKEND`, set by a CI lane, or
    else this computer's `backend.json`;
  - it makes a scratch database;
  - it applies every migration to an empty database and runs the backend
    tests.

  **No reachable Postgres fails the gate,** with the reason and the fix; it
  never skips.
- **The lanes:**
  - hosted Linux and Linux ARM: a service container
    (`pgvector/pgvector:pg18`, by digest);
  - hosted Windows: the official 18.7 zip (inventory row 66), by
    checksum, cached and started by a step;
  - the forge lanes: Postgres 18 installed by their bootstrap scripts.

  **Not verified yet.**
- **The bot card:** kittest tests, an EguiPilotAI drill on a scratch
  library, and captures at 1440×900 and 1100×700.

### 3.9 BE-C: DevPULSE runs its own Postgres (amended 2026-12-08)

Approved through the approval card with the operator's edit (round
`question-1796771571835-55380`). As approved:

Asked 2026-12-08: when DevPULSE runs, it makes sure Postgres is running
behind the scenes, so the app always runs on it, as a true hybrid, local or
web app. Today it only connects to the Docker container; with Docker Desktop
closed, the app runs without its backend. "Carried" mode (R312) was last in
the order (BE7). It moves first.

#### What the app does

- **On launch, before anything needs the backend:**
  1. **Carried, the default.** The app starts Postgres 19.0 and properly be a module pulled from our pinned postgres and setup so we can easily maintain and upgarde as all of our dependencies should for this fast moving space
 from its tool
     depot, staged beside the exe like ffmpeg and checked by its hash. It
     runs on a free port on 127.0.0.1 only. On the first launch it makes
     the data folder with a generated password.
  2. **Already running** (another DevPULSE window, or one left from a
     crash): the app reads `postmaster.pid`, connects to that server and
     does not start a second.
  3. **Installed** (an address you give it: the Docker container, or a
     Postgres on your network or the web) stays. The app connects and never
     starts or stops it. This is the hybrid and web case, on the same
     adapter.
- **While it runs:** if Postgres stops, the app starts it again and the
  status bar says so. The bar shows "Backend: starting", then "ready".
- **On exit:** the window that started Postgres writes `portable.sql` (a
  `pg_dump`) into the library, so your records travel with it. Then it stops
  Postgres, unless another window is still using it.
- **If the start fails,** the card gives the reason, with Try again and
  "Open the backend log".

#### Where things live

```text
%LOCALAPPDATA%\DevPULSE\backend\        machine-local, never in the library
  backend.json                          mode: carried (or installed + address)
  secret                                the generated password
  data\pg18-windows-x64\                the live data folder for this OS and chip
  log\                                  Postgres's own log
<library>\accounts\<account>\.userdata\backend\portable.sql
                                        the records, dumped on each clean exit;
                                        restored when the library opens on a
                                        computer that has no data folder yet
```

#### Moving off the Docker container

The records move once: dumped from the container, restored into the app's own
Postgres, counts and contents checked. The container is left as it is until
you remove it (or keep it as an installed backend).

#### Platforms

- **Windows x64 first,** from the official 18.7 zip already in the depot
  (inventory row 66): only `bin`, `lib` and `share` are staged.
- **Linux, ARM (the GB10) and macOS** need a binary source chosen and signed
  off. Until then they use installed mode.
- **Vectors (pgvector)** need a Windows build. They arrive with BE5, where
  they are first used.

#### Done when (the real exe)

- From cold, with no Postgres running: launch, and the bar shows "Backend:
  ready".
- Kill Postgres while the app runs: it is started again.
- A second window shares the same server.
- Exit: Postgres stops, and `portable.sql` is written.
- Relaunch: the same bots are there.
- Open the library with the data folder removed: the records come back from
  `portable.sql`.

#### The new order

D1 and BE0 to BE2 landed. Then:
- **BE-C**, this amendment;
- BE3 (chats, live through Dragonfly);
- D2, BE4, A4, D3, D4, BE5, BE6;
- BE7 (service mode, and the Linux, ARM and macOS binaries).

**Read as built:** the edit pins **Postgres 19.0** as a depot module,
maintained and upgraded like every other depot tool (`sources.local.toml`,
`stage-tool-deps`, `update-tool-deps`). A new major version gets its own data
folder (`pg<major>-…`), filled from the library's `portable.sql`.

## 4. Milestones (one PR each)

| | Milestone | Done when |
|---|---|---|
| **BE0** | Proof on this machine | Done 2026-12-06 (§8) |
| **BE-C** | DevPULSE runs its own Postgres 19.0 from the depot (§3.9); the records move off the Docker container once | The real exe: from cold it starts Postgres; a killed Postgres is started again; a second window shares it; exit stops it and writes `portable.sql`; a missing data folder is filled from it |
| **BE1** | The adapter: `dpl-backend`, the address, migrations, the worker, the status bar, `cargo xtask backend up` and `status`, the gate phase on every lane | On the real exe, the status bar shows "Backend: ready". Stopping the container shows "not reachable", and Retry recovers. The gate is green on all lanes against a real Postgres |
| **BE2** | Bots and the taxonomy; AI accounts and profiles move off Turso | Make one bot from an example and one custom, each with a provider, instructions and tasks. Restart, and both are there. Delete one, and it is gone. A chat starts from a bot. No `turso` in `crates/ai/` |
| **BE3** | Chats on the backend, live through Dragonfly | A running chat streams into a second window and into an MCP client. With Dragonfly stopped, chats still save |
| **BE4** | The library index on Postgres; Turso removed | The same library before and after; no `turso` in `Cargo.lock` |
| **BE5** | Vectors: chunks, embeddings, search by meaning | A search on a scratch library finds the right chat, with timings |
| **BE6** | The estate on `app.state`; Fjall removed | Editor state survives a restart; no `fjall` in `Cargo.lock` |
| **BE7** | Carried and service modes; Linux, ARM and macOS | Each mode starts, answers and survives a reboot |

**Order (amended 2026-12-08):** D1, BE0, BE1 and BE2 landed. Then BE-C
(§3.9), BE3, D2, BE4, A4 (dev stats), D3, D4, BE5, BE6, and BE7 (service
mode, and the Linux, ARM and macOS binaries).

## 5. Rules kept

- **One backend.** A replaced store is removed in the PR that replaces it.
- **A one-time move** copies, verifies, and leaves the old file untouched
  until the operator deletes it.
- **Loopback only.** No vendor credential is ever stored in the backend.
  The backend's own secrets are machine-local, never in the library or git.
- **The library is never changed** by a move or a rebuild.
- **Every AI-initiated write** to bots, the taxonomy or chats goes through
  `dpl-grant` (D2).
- **Proof runs** use a scratch library and a scratch database, one at a time.

## 6. Risks

| Risk | Handling |
|---|---|
| Docker Desktop is not running when the app starts | "Backend: not reachable", with the reason and Retry; chat still opens |
| Five lanes need Postgres, and hosted Windows cannot run Linux containers | BE1 settles each lane. Windows uses the 18.7 zip. The forge needs its bootstrap scripts run on platinum |
| Moving accounts and profiles loses a row | Copy, then verify counts and contents; the old files stay |
| Dragonfly's license is BSL 1.1: free to use, not to resell as a hosted service | Only the protocol is coded, so Redis or Valkey (BSD) drop in. Settled in BE3's inventory row |
| The ports are designed around Postgres alone | Every port is written in domain words, with no SQL types in its signatures |

## 7. Decisions for the operator (on this card)

1. Approve this plan and the order in §4.
2. Sign off the new outside dependencies as inventory rows:
   - BE1: the `pgvector/pgvector:pg18` image, and the `postgres` and
     `uuid` crates;
   - BE3: the Dragonfly image and the `redis` crate.
3. The taxonomy seed in §3.5: edit it here if it should differ.

## 8. Evidence

- 2026-11-25: no Postgres installed on this machine. The
  `postgresql-18.7-1-windows-x64-binaries.zip` (389,515,503 bytes,
  sha256 `ead0bbc27fb678fa24dcf86b738981323042abd073c744103bf7f3aed23f9a33`)
  is in the depot; it was never unpacked.
- 2026-12-06: Docker Desktop runs nine Postgres containers here (16 to 19),
  each named for another project. None is DevPULSE's.
- 2026-12-06, BE0, operator's choice "New DevPULSE container":
  - `devpulselabs-pg`, from `pgvector/pgvector:pg18` (image
    `sha256:38681dc6eaf55308e2a4c6de392d131652dcfac70e1263e35cd9b5ea3fe39782`);
  - published on `127.0.0.1` only, with volume `devpulselabs-pg-data` and
    restart `unless-stopped`;
  - PostgreSQL 18.7, pgvector 0.8.7, `uuidv7()` built in, passwords stored
    as SCRAM-SHA-256.

  A scratch schema proved three things:
  - a join across a foreign key returned each bot with its provider;
  - a cosine-distance search ranked the near bot first (0.0061 against
    0.8896);
  - `on delete restrict` refused to delete a provider that still had bots.

  The schema was then dropped. The host reaches the published port. The
  secret is at `%LOCALAPPDATA%\DevPULSE\backend\secret`.
- 2026-12-06, BE1, on `feat/be1-backend-adapter`:
  - **`dpl-backend`:** the address (`dpl.backend/1` and its secret), the
    numbered migrations under an advisory lock, the worker thread, and
    scratch databases. Its 13 tests run on the real Postgres:
    - every migration applies once, also with two opens at once;
    - a newer schema and an edited migration are refused, and nothing is
      written;
    - a server that does not answer is named plainly;
    - the worker reports ready, not set up and not reachable.
  - **`cargo xtask backend up`** found the existing container and kept its
    secret. In a drill with its own container and folder, it made a new
    container on the next free loopback port, from the pinned image, and
    removed its env file. The drill's container and volume were then
    removed.
  - **The real exe (dev run):** the log read `connecting`, then `ready` 70
    ms later. The status bar read "Backend: ready".
    - I stopped the container at 23:26:57Z; at 23:27:02Z the cell read "not
      reachable", with Postgres's own reason on the card.
    - I started it at 23:27:03Z; the quiet retry brought it back to "ready"
      at 23:27:32Z.

    Try again on the card is covered by the shell's test; clicking it live
    would itself need the operator's approval card.
  - **Screenshots** at 1440×900 and 1100×700 on a scratch library
    (`docs/proof/be1-backend/`). The cell fits at both sizes.
  - **Deviations from §3:**
    - The card has no "Open the backend log" yet. In installed mode the
      server's log is the container's (`docker logs devpulselabs-pg`); the
      button comes with carried mode (BE7), which writes its own log.
    - The `uuid` crate is not added until BE2, its first use.
  - **The forge lanes** need their runners re-provisioned with Postgres
    (`docs/runbook/ci-runners.md`). Auto mode refused my run of the
    bootstrap on platinum; it is the operator's to run.
- 2026-12-06, BE1 on `main`: the hosted Linux and Linux ARM lanes passed
  with the pinned service container. Hosted Windows failed one test: its
  trust-auth Postgres has no password, and an empty secret file was
  refused. Fixed in #352: an empty secret means no password; a missing one
  is still refused.
- 2026-12-06, BE2, on `feat/be2-bots`:
  - **The taxonomy** is `dpl.taxonomy/1` with its schema, and the approved
    seed (Development, Content) is refreshed on every open. The operator's
    own tasks are records; a built-in task cannot be removed.
  - **Bots** (`dpl_ai_core::bots`): a bot is kept until deleted, an edit
    keeps its id, and a task from another boundary is refused. Removing a
    task unlinks it from its bots; deleting a bot leaves its chats.
  - **New chat:** 1. Who will help? (the everyday assistant, your bots, +
    New bot, Edit), 2. the AI, 3. the task. A chosen bot's instructions
    start the chat. The 11 roles became the bot card's examples.
  - **The frame never waits.** The host hands each store call to the
    backend's worker (`Worker::run`) and answers the window on a later
    frame. The activation ledger is held in memory; its changes are queued
    and kept through the worker; its stored rows load when the backend
    answers, and a change made in this session wins. All of this runs in
    the chat window's own frame, so it starts when the chat opens, as the
    provider activations that write the ledger always have.
  - **Turso left `crates/ai/`.** The rows moved once with `cargo xtask
    backend carry-ai`. On the operator's real files, drilled into a
    scratch database first: 2 activation records (Codex 0.163.0, Grok
    0.2.112), no profiles and no permission modes. A second run moved
    nothing, and the six original files kept their sha256. Then the same
    move into the operator's backend, checked the same way.
  - **Tests:** 18 on the real Postgres in `dpl-backend` (taxonomy, bots,
    profiles, the ledger's records to the millisecond, no secret column),
    the ledger's in-memory rules, and the bot card in kittest (made from an
    example, saved and chosen; no instructions refused; delete asks first;
    an unreachable backend says why).
  - **The real exe, on a scratch backend database:** `chat-bots` made a bot
    from Skeptic with the Review task (the database row shows Skeptic,
    Codex, `skeptic`, Development, Review), and `chat-bots-kept` found it
    after a relaunch. `chat-new` passes with the new step and no backend.
    On the dev run with the chat open, the ledger loaded both records from
    Postgres.
  - **Found by the drill:** in a small chat window the bot card's task row
    sat below the fold; the instructions box was made shorter and the card
    sized from the window.
  - **Not drilled live:** a permission-mode change reaching Postgres from
    the running app (no sign-in flow ran); the ledger and backend tests
    cover it.
- 2026-12-08, BE-C, on `feat/bec-carried-postgres` (§3.9):
  - **The pin:** Postgres 19.0 for Windows (68,546,993 bytes, sha256
    `bc397f1e…01ff`), the depot tool `postgres` (family `backend`,
    entrypoint `bin/pg_ctl.exe`), staged by `update-tool-deps` with its
    1,608 files checked. An unpack by pattern had dropped `share`'s
    subfolders (initdb failed on `timezonesets`); the tree is now taken by
    exact prefixes and counted against the zip.
  - **Found on the way:** `pg_ctl start` must run without pipes (the server
    it leaves running inherits them, so reading them never ends), and with
    plain absolute paths (the depot canonicalizes to `\\?\D:\…`, which the
    shell pg_ctl uses cannot follow). Both fixed, with tests.
  - **The move off the Docker container:** DevPULSE's schemas only (its
    database also held the unused `vector` extension from BE0's proof, which
    the Windows build lacks). Restored in one transaction; every table's
    rows matched: 2 activation records, 3 migrations, 2 boundaries, 11
    tasks, no bots or profiles yet. `backend.json` now names carried mode.
  - **The real exe (dev run, the operator's library):**
    - from cold, "starting" then "ready" on 127.0.0.1:57400, schema 3, with
      no Docker;
    - Postgres killed at 23:56:48Z; the app found it gone and had it back,
      ready, at 23:57:02Z;
    - a second window shared the same server and, closed, left it running;
    - closing the window that started it wrote `portable.sql` into the
      library (all 8 tables) and stopped Postgres;
    - on a fresh backend folder and a scratch library holding that dump,
      the app made a new data folder and restored it: 2 activation records,
      11 tasks, 3 migrations.
  - **Tests:** the carried test runs the depot's real Postgres 19 (start
    from cold, share, dump, stop, restore); CI and the forge move to
    Postgres 19 (the hosted Linux lanes on `postgres:19`, Windows on the
    19.0 zip) and hand the carried test its binaries
    (`DPL_TEST_POSTGRES_BIN`).
  - **Seen, not yet changed:** a window that reuses a running server shows
    "starting" for a moment before "ready".
