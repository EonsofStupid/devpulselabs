# Forge CI: a fast private lane on the platinum server

**Status:** APPROVED 2026-12-03 by prompt. The operator asked for it ("get
it done", answering the recommendation to run CI on Forgejo on the platinum
server) and approved §4 as written. The Windows lane is phase 2: it comes
after the Linux lane is green, once `win11` is confirmed free to use. These
are decisions for the work, not requirements.

**Amended 2026-12-03 by prompt:**
- **Phase 2 (§4.6).** The operator asked for a dedicated Windows VM for this
  project now, ahead of their own pool of runners, and left `win11` alone.
- **Using the capacity (§4.7).** They asked to use the server's spare CPU
  and memory as a senior developer would, then get back to product work.

One milestone, one PR (R296), merged on the local gate (R304).

## 1. Context

Since R304 a PR merges on the local `cargo green`. The three hosted lanes
run afterwards, so a break on another OS shows up late. A1's run on `main`
took 26 minutes on Windows, 34 on Linux ARM and 49 on Linux x86 (run
47205387651). Earlier runs took 18–35 minutes in total. The local gate takes
about 6 minutes, warm.

The operator has a private Forgejo with Actions on the platinum server, and
asked to use it to make CI faster and better.

## 2. Goal and non-goals

**Goal.** Every branch the operator pushes runs the full `cargo green` on
Linux, on the platinum server, with a warm build cache, minutes after the
push and before the PR merges. Nothing public can trigger it.

**Non-goals.**
- **Changing the hosted lanes.** `.github/workflows/green.yml` stays exactly
  as it is: R304 rules that the hosted lanes run on every PR and on `main`.
- **A second definition of green.** The forge lane runs `cargo green` and
  nothing else, so the gate stays one command.
- **EguiPilotAI drills, the devtools build and mutation testing.** These
  are later phases that this lane makes possible.
- **Linux ARM.** The hosted `ubuntu-24.04-arm` lane keeps covering the GB10
  (R315).

## 3. Ground truth (read 2026-12-03, read-only)

**The platinum server** (`ssh platinum`, on the tailnet):
- 2 × Xeon Platinum 8280M (112 threads), 598 GB RAM, Debian 13, bare
  metal, run with Incus.
- Load average 6–12.
- Eight instances, capped at 92 vCPUs between them.
- ZFS pools `default`, `fast`, `bulk` and `archive`; the instances share
  the bridge `incusbr0`.

**Forgejo** runs in the VM `forge-ci` (16 vCPU, 64 GiB; pool `fast`), from
`/opt/forge/compose.yml`:
- Forgejo 17.0.2 (`+gitea-1.22.0`), with SQLite and SSH disabled.
- `DISABLE_REGISTRATION = true`, but `REQUIRE_SIGNIN_VIEW = false`: a
  public repo would be readable by anyone who reaches it, so ours must be
  private.
- The host forwards only its tailnet address, on port 3000, to the
  VM (the Incus proxy device `web`). This laptop reaches it.
- One user, `hades` (admin), and one repo, `hades/devagotchi`. That repo is
  pushed to directly: it is not a mirror and holds no `refs/pull`.
- One runner (Forgejo runner 13.3.0, in Docker, capacity 4, labels
  `ubuntu-24.04` and `ubuntu-latest`), busy with devagotchi's jobs.

**This laptop:** git uses Windows Credential Manager (`credential.helper
manager`); `origin` is GitHub.

## 4. Design

### 4.1 Trust: push only, never a mirror

Only code the operator pushes from THE checkout reaches the server.
- The Forgejo repo `hades/devpulselabs` is **private** and is **not** a pull
  mirror. GitHub's `refs/pull/*` (strangers' fork PRs) never reach it, so
  the public-PR prohibition (`docs/runbook/ci-runners.md`) holds by
  construction.
- The runner is registered to that one repo, so it runs no other repo's
  jobs, and devagotchi's runner never runs ours.

### 4.2 The runner: `dpl-ci-linux`

A new Incus **system container** on platinum, `dpl-ci-linux`:
- Ubuntu 24.04 (`images:ubuntu/24.04`), so the hosted lane's apt list
  applies as written.
- `limits.cpu 32`, `limits.memory 64GiB`, a 150 GiB root on pool `fast`.
- The build prerequisites are installed once: the same apt list as
  `green.yml`, plus `nodejs` for JavaScript actions.
- rustup, with the pinned toolchain coming from `rust-toolchain.toml`.
- Forgejo runner 13.3.0 in **host mode**, with the label `dpl-linux`,
  capacity 1, as a systemd service running as the user `ci`.
- **A warm cache.** `CARGO_TARGET_DIR=/ci/cargo/devpulselabs` lives outside
  the checkout, so a run rebuilds only what changed (the estate's lesson in
  the runbook). The same 50 GB / 15 GB-free guard applies.

### 4.3 Getting code there

- **The remote.** THE checkout gets the remote `forge`,
  `http://<platinum's tailnet address>:3000/hades/devpulselabs.git`. The traffic stays on
  the tailnet.
- **The credential.** A push token for `hades`, scoped to repositories, is
  stored in Windows Credential Manager. It is never shown or committed.
- **The hook.** `.githooks/pre-push` forwards each push to `origin` to
  `forge` (the same refs, plus `origin/main` as `main`) after its checks
  pass. A push to `forge` itself runs no local checks, because the forge
  lane is the check. If the forge cannot be reached (off the tailnet), the
  hook says so and the GitHub push goes on.

### 4.4 The workflow

`.forgejo/workflows/green.yml` (Forgejo reads `.forgejo/workflows` before
`.github/workflows`; GitHub ignores `.forgejo/`):
- runs on a push to any branch, plus `workflow_dispatch`, on
  `runs-on: dpl-linux`;
- checks out the code, then runs `cargo green`, with `CARGO_TARGET_DIR` set
  by the runner's environment;
- `concurrency`: a newer push to the same branch cancels the older run.

### 4.5 Reading the result

Forgejo Actions sets a commit status. `cargo xtask forge-status [<rev>]`
prints the forge lane's state for a commit (the default is `HEAD`), reading
the token from the credential store, so an AI session can check it with one
command. The web view is
the forge's `/hades/devpulselabs/actions` page (`cargo xtask forge-status` prints its address).

### 4.6 Phase 2: the Windows lane, `dpl-ci-windows`

**The VM.**
- An Incus VM: 48 vCPU, 96 GiB, a 400 GiB root on pool `fast`, Secure Boot
  and a vTPM, starting with the host.
- It runs Windows 11 Pro, from the operator's `Win11_x64_English.iso`.
- No GPU and no RDP. The way in is SSH from platinum, with a dedicated key.

**The install is unattended.**
- **The ISO.** `distrobuilder repack-windows` adds the virtio drivers. The
  copy then gets `efisys_noprompt.bin` as its UEFI boot image, so it starts
  Setup with no key press (`Win11_x64_English-virtio-noprompt.iso`).
- **The boot order is set when the VM is created:** the disk (20) before
  the ISO (10). An empty disk falls through to Setup. Every reboot after
  Setup has written Windows' boot manager comes up from the disk.
- **The answers.** `autounattend.xml` and a first-logon script sit on a
  second, temporary ISO. They hold:
  - the disk layout;
  - Microsoft's generic Windows 11 Pro setup key, which installs but does
    not activate;
  - the local admin `ci`, whose random password is filled in on platinum
    and kept there (`~/.config/dpl-ci/`, mode 600);
  - OpenSSH with key-only access;
  - no sleep, no automatic reboots for updates, long paths on, and Defender
    exclusions for `C:\ci` and the Rust folders;
  - the serial console's Special Administration Console, as the way in if
    SSH ever fails.

**The toolchain.** `docs/runbook/forge-windows-bootstrap.ps1` installs it.
The script is idempotent, ends with verify-or-die, and checks every
installer before running it:
- Git for Windows 2.56.1.2 and rustup-init, by their published sha256;
- LLVM 18.1.8, the dev laptop's version, by a first-use sha256 pin, because
  LLVM publishes no digest for that file;
- the VS 2022 Build Tools (VC tools and the Windows 11 SDK), whose
  bootstrapper changes with each release, by a valid Microsoft signature.

**The runner.**
- Forgejo publishes no Windows runner, so v13.3.0 is built from its tag with
  its pinned Go 1.26.11 (`GOOS=windows`, `CGO_ENABLED=0`), and pinned by
  sha256.
- It runs in host mode, with the label `dpl-windows`, registered to
  `hades/devpulselabs` only.
- A startup task runs it as `ci`, never SYSTEM, because rustup installs per
  user (the estate's lesson).
- Its cache is `C:\ci\cargo\devpulselabs`; its clone is
  `C:\ci\src\devpulselabs`.

**The job.** `green-windows` runs in Windows PowerShell with the hosted
Windows lane's settings (debug info off). The cache is wiped, so that run
builds cold, when `C:` has under 30 GB free.

### 4.7 Using the capacity

**The runners are sized from what the server has spare:**
- `dpl-ci-linux`: 64 cores, 128 GiB;
- `dpl-ci-windows`: 48 vCPU, 96 GiB.

Incus limits are caps, not reservations, and the server's load average was
6–12 of 112 threads.

**The devtools build** comes with A2, which adds it to `cargo green`, and
both lanes run that.

**Further jobs** are a backlog, taken in this order. Each is its own step
with its own plan, so product work comes first:
1. **Nightly mutation testing** (cargo-mutants), when (d) starts. It is the
   effectiveness measure the test standard relies on, and it needs the
   CPU.
2. **EguiPilotAI drills on each push,** on Linux with a software GPU, so
   that UI flows prove themselves on every push.
3. **Nightly release builds,** kept as private forge artifacts.

## 5. Wiring

1. **Forgejo.** Create the private repo `hades/devpulselabs`, enable
   Actions on it, mint the repo-scoped runner token, and mint the push token
   straight into the laptop's credential store.
2. **Platinum.** Create `dpl-ci-linux`, provision it, register the runner,
   and start the service.
3. **THE checkout.** Add the remote `forge`. In `.githooks/pre-push`, add
   the forwarding.
4. **Repo files.**
   - `.forgejo/workflows/green.yml`.
   - `cargo xtask forge-status`, with unit tests for parsing the status.
   - The provisioning script `docs/runbook/forge-runner-bootstrap.sh`
     (idempotent, ends with verify-or-die, like the estate scripts).
5. **Docs.**
   - `docs/runbook/ci-runners.md` gains "Forge CI (private, push-only)".
   - The CI section of `AGENTS.md`.
   - A row in `docs/plans/external-reach-inventory.md`.
   - `docs/status.md`.

## 6. Proof

- **The forge lane runs `cargo green` green on this branch:**
  - one cold run, then one warm run after a one-line change;
  - both times recorded against the hosted lanes' 26–49 minutes.
- A push to `origin` lands on `forge` through the hook, and
  `cargo xtask forge-status` reports it.
- **The trust checks:**
  - the repo is private;
  - an anonymous API read of it fails;
  - the runner is listed only on `hades/devpulselabs`;
  - `refs/pull/*` is absent from the forge repo.
- `cargo green` passes locally.

## 7. Risks

- **A second CI to maintain.** The bootstrap script and the runbook section
  are the rebuild path. A failing forge lane is a signal, never a merge
  gate: R304 is unchanged.
- **A shared host.** The caps keep the lane inside 32 threads and 64 GiB.
  Platinum's load is low.
- **The token on the laptop.** It is scoped to repositories, kept in the
  credential store, and can be revoked in Forgejo at any time.
- **Off the tailnet,** the hook skips the forward and says so; GitHub still
  gets the push.

## 8. Evidence

- 2026-12-03: the read-only survey of platinum and forge-ci (§3), and CI
  run 47205387651's timings.
- 2026-12-03: forge runs on `dpl-ci-linux`:
  - run 2 was cold (a fresh container, the toolchain installed in the run):
    green in 9m41s;
  - run 3 was warm (a docs-only change on top): green in 2m14s.

  The hosted lanes took 26–49 minutes for A1. A code change rebuilds only
  what it touches.
- **The trust checks:**
  - `git ls-remote forge` lists only `HEAD`, `main` and the branch: no
    `refs/pull/*`;
  - an anonymous API read of the repo gets 404;
  - the forge's runner table shows `dpl-ci-linux` scoped to
    `hades/devpulselabs` with the label `dpl-linux`;
  - devagotchi's `forge-ci` runner is instance-wide, with the hosted labels.
- **The hook,** dry-run on four cases:
  - a branch carrying the forge workflow is forwarded;
  - `main` without it is not;
  - a delete is not forwarded;
  - a push to `forge` runs nothing.
- 2026-12-03/04, phase 2:
  - **The Windows 11 Pro install** came up on `dpl-ci-windows` (build
    26300), with key-only SSH from platinum.
  - **The first Windows run failed in 3 seconds,** because Windows 11's
    default PowerShell policy, Restricted, refused the runner's step
    scripts. The bootstrap now sets RemoteSigned and verifies it.
  - **The VM's clock ran 5 hours behind.** Incus gives a Windows VM a
    hardware clock in the host's local time. The answer file now uses the
    host's zone, and the time service runs.
  - **Run 7 is green on both lanes:** Linux in 2m21s, and Windows cold in
    26m01s (the toolchain installed in the run, everything built from
    nothing).
  - **Run 8 is warm** (a docs-only change): Linux in 2m15s, Windows in
    12m16s. The hosted Windows lane takes 19–26 minutes.
  - **A tuning item:** what the Windows lane still rebuilds when it is warm.
    Check the cargo fingerprints first (the runbook's "One linker setting
    for every phase").
  - **Setup's reboots left the VM stopped** (Incus: "Failed unmounting
    instance … busy"). The keep-up timer, `docs/runbook/dpl-ci-keepup.sh`,
    awaits the operator's approval, because it needs root on platinum.
- **The fallback, seen once:** pushing a `main` without `.forgejo/` ran
  `.github/workflows` (run 1). Its Linux job was stopped on the shared
  runner. That is why the hook forwards only commits that carry the forge
  workflow.
- **2026-12-10/12: green again after four days red.**
  - **Red from run 24 (BE1, 2026-12-06) through run 36.** Every run stopped
    in `cargo green`'s `backend` phase: Linux had no `DPL_TEST_BACKEND` and
    Windows no `DPL_TEST_POSTGRES_BIN`, because the runners never got
    Postgres 19 (the bootstraps were owed).
  - **Reading the logs.** Forgejo 17.0.2 has no job-log API, and its web
    route needs a session, so the logs were read on the server (the runbook,
    "Reading a job's log").
  - **The bootstraps were re-run on 2026-12-10,** at the operator's word,
    and three bugs in them were fixed:
    - **Linux:** the Postgres password came from
      `tr </dev/urandom | head -c 48`. Under `pipefail`, `tr`'s SIGPIPE
      stopped the script without a word; it now reads 24 bytes with `od`.
    - **Windows:** `Set-ExecutionPolicy` under `-ExecutionPolicy Bypass`
      throws a terminating error, which `-ErrorAction` cannot quiet; it is
      now caught by type.
    - **Windows:** its verify looked for an unquoted `DPL_TEST_BACKEND`, but
      step 5 writes it quoted, so it could never pass. It now matches what
      is written, and also checks `DPL_TEST_POSTGRES_BIN` and the binaries.

    Both runners now pass their own verify: Postgres 19.0 from the
    Postgres apt repository in `dpl-ci-linux`, and the pinned zip as the
    service `dpl-ci-postgres` in `dpl-ci-windows`.
  - **Run 37:** Windows was green in 17m14s, its first full pass since
    run 23. Linux failed an ST5c test that assumed every machine gives a
    folder an identity. `dpl-ci-linux` is a container on ZFS with no
    `/dev/disk/by-uuid`, so `dpl-volume` rightly gives none; the test now
    names its identity in the record.
  - **Run 38 was green on both lanes:** Linux in 3m54s, Windows in 13m10s.
  - **Where the time goes,** from run 23, the last green run before BE1:
    - Linux took 2m23s warm, with the tests about 73s and the release build
      49s.
    - Windows took 12 minutes warm, and its release build was 9m12s of
      them. Only the app crate recompiles there, and this laptop builds it
      in 1m46s.
    - The VM sees 48 cores. Defender's real-time scan is on, with folder
      exclusions only.
    - The next step for speed is its own amendment: time that release step
      with and without process exclusions for `cargo`, `rustc` and
      `rust-lld`.
