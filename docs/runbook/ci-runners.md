# CI runners — the runbook

## Current configuration: public repository, hosted CI

The 2026-10-30 public transition uses GitHub-hosted jobs in
[green.yml](../../.github/workflows/green.yml): `green-windows`,
`green-linux` (x86_64) and, since R315, `green-linux-arm` (aarch64, the
operator's GB10). Each runs `cargo green` on every PR and every `main`
commit. Since R304 a PR merges once the local `cargo green` passes, without
waiting for the hosted lanes; `main`'s run is read afterwards, and a red lane
is the next work. `main` protection only blocks force pushes and branch
deletion.

Windows publishes the app/helper pair only from main after its full gate
passes, retained for one day (#310). PRs run the same build/test gate without
uploading. Missing main artifacts or failed uploads remain failures.

Nightly builds are manual (R295): `gh workflow run nightly` publishes the
rolling `nightly` release for Windows, Linux x64 and Linux ARM. The local
pre-push hook runs formatting and clippy; the full gate runs on both lanes.

**Never connect self-hosted runners to this public repository's
`pull_request` workflows.** Before changing visibility, disable Actions
dispatch, check for active jobs, deregister this repository's idle estate
runners and verify its runner roster is empty. Preserve guest files,
services, caches and neighboring repositories' runner registrations. Restore
Actions for hosted workflows only. Keep default workflow permissions
read-only, workflow PR approval disabled and approval required for every
external fork contributor.

For hosted CI failures, inspect the job log and fix the workflow's image,
dependencies or cache configuration in a PR. Do not reconnect the estate to
work around a queue, quota or build failure. Hosted build caches are managed
by the workflow; the estate disk maintenance below does not apply.

Check current configuration with:

```sh
gh api repos/EonsofStupid/devpulselabs --jq .visibility
gh api repos/EonsofStupid/devpulselabs/actions/runners --jq .total_count
gh pr checks <number> --watch
```

The expected visibility is `public` and runner count is `0`. These checks
do not replace reviewing the workflow's `runs-on` values and permissions.

## Forge CI: the private, push-only lane (since 2026-12-03)

**What it is.** The private Forgejo on the platinum server runs the full
`cargo green` on Linux and on Windows for every branch pushed from THE
checkout. It keeps a
warm build cache, so it reports minutes after a push, before the PR merges.
The plan is `docs/plans/forge-ci.md`. It is a signal, never a merge gate:
R304 is unchanged, and the hosted lanes above still run on every PR and
`main`.

**Why it is safe.** The public-PR prohibition above stands, and this lane
cannot break it:
- **Push-only.** The repo `hades/devpulselabs` on the forge is private and
  is **never** a mirror of GitHub, so strangers' PRs (`refs/pull/*`) never
  reach the server. Only the operator's own pushes arrive.
- **One repo per runner.** The runners `dpl-ci-linux` (label `dpl-linux`)
  and `dpl-ci-windows` (label `dpl-windows`) are registered to that repo
  alone. The workflow asks only for those labels, so no other runner takes
  our jobs.

**How code gets there.**
- The checkout's `forge` remote is
  `http://<platinum's tailnet address>:3000/hades/devpulselabs.git`.
- `.githooks/pre-push` forwards each push to `origin` to `forge`, plus
  GitHub's `main` as the forge's `main`, because the gate compares contracts
  with it. It forwards only a commit that carries
  `.forgejo/workflows/green.yml`. Without that file, Forgejo would fall back
  to `.github/workflows` and its hosted labels.
- Off the tailnet, the hook says so and the GitHub push goes on.

**Reading it.** `cargo xtask forge-status [<rev>]` prints the lane's state
for a commit (the default is `HEAD`) and its web address. It exits non-zero
when the lane failed.

**Set up a checkout (once).**
1. `git remote add forge http://<platinum's tailnet address>:3000/hades/devpulselabs.git`
2. `git config --local credential.http://<address>:3000.allowUnsafeRemotes true`.
   Git Credential Manager refuses plain HTTP unless told; the tailnet
   encrypts the traffic.
3. Store a push token with repository scope only. Mint it on the forge and
   pipe it straight into the store, never onto the screen. On platinum:
   `incus exec forge-ci -- docker exec -u git forge-forgejo-1 forgejo admin
   user generate-access-token --username hades --token-name <name> --scopes
   write:repository --raw`. On the laptop, feed it to `git credential
   approve` as `protocol=http`, `host=<address>:3000`, `username=hades`,
   `password=<token>`.

**Rebuild the Linux runner from blank** (on platinum, as a member of
`incus-admin`):
1. `incus launch images:ubuntu/24.04 dpl-ci-linux --storage fast -c limits.cpu=64 -c limits.memory=128GiB -d root,size=150GiB < /dev/null`
2. Mint a registration token scoped to the repo:
   `incus exec forge-ci -- docker exec -u git forge-forgejo-1 forgejo forgejo-cli actions generate-runner-token --scope hades/devpulselabs < /dev/null`
3. Copy `docs/runbook/forge-runner-bootstrap.sh` in (`incus file push`),
   then run it with `--url http://<forge-ci's bridge address>:3000 --token
   <token>`. It is idempotent and ends with verify-or-die; `--verify-only`
   audits without changing anything.

**The keep-up timer** (`docs/runbook/dpl-ci-keepup.sh`) needs root on
platinum and is installed only with the operator's approval:
- **Why.** Incus handles a guest reboot as stop-then-start. On 2026-12-03
  the stop failed ("Failed unmounting instance … device or resource busy",
  probably the vTPM's `swtpm` still exiting), which left the Windows VM
  STOPPED after each of Setup's reboots.
- **Until it is installed,** `incus start dpl-ci-windows` brings the VM
  back. The VM turns off Windows Update's automatic restarts, which makes a
  stop rare.
- **To install it,** on platinum:
  1. `sudo install -m 0755 dpl-ci-keepup.sh /usr/local/sbin/dpl-ci-keepup`.
  2. Create a oneshot `dpl-ci-keepup.service` whose `ExecStart` is that
     script.
  3. Create a `dpl-ci-keepup.timer` with `OnUnitActiveSec=1min`.
  4. `sudo systemctl enable --now dpl-ci-keepup.timer`.
- **To stop an instance on purpose,** hold it first:
  `sudo touch /etc/dpl-ci/hold/<instance>`.

**Reading a job's log.** Forgejo 17 has no API for job logs, and its web
route needs a signed-in session. On platinum, a job's log is at
`/data/gitea/actions_log/hades/devpulselabs/<xx>/<task id>.log.zst` inside
the Forgejo container, where `<xx>` is the task id modulo 256 in two
lowercase hex digits. The task ids come from the API, `GET
/api/v1/repos/hades/devpulselabs/actions/tasks`, which the token in the
credential store may read:
`incus exec forge-ci -- docker exec forge-forgejo-1 cat <path> < /dev/null | zstd -dc`.

**The cache** is `/ci/cargo/devpulselabs`, outside every checkout:
- the workflow wipes it, so that run builds cold, past 50 GB or under 15 GB
  free;
- to wipe it by hand, delete the folder.

The persistent clone is `/ci/src/devpulselabs`.

**Gotchas, each hit on 2026-12-03:**
- **Incus and stdin.** `incus launch` and `incus exec` read stdin, and a
  piped script becomes their YAML. Give every such call `< /dev/null`.
- **The tailnet address.** The container cannot reach the forge's tailnet
  address, which is its public root URL. The runner hands jobs
  `DPL_FORGE_GIT`, the bridge address, so no address is written into this
  public repo.
- **The fallback workflow.** Without `.forgejo/workflows`, Forgejo runs
  `.github/workflows/green.yml`. Devagotchi's shared Docker runner then takes
  its `ubuntu-24.04` job, and the Windows and ARM jobs wait for ever. The
  hook's check prevents this.
- **No cancel API.** Forgejo 17's API cannot cancel a run: use the web
  view's Cancel. Stopping a job's container on the runner also ends that job.
- **Creating a repo.** It needs a token with the user scope. Mint that one
  on the server, use it there once, and keep the laptop's token
  repository-only.
- **Never change a device on a running VM.** A failed live change to the
  Windows VM's root disk (`boot.priority`) detached the disk in the middle
  of Setup, and the install stalled. Set the boot order when creating the
  VM, or stop it first.
- **One key per `--device` flag:** `-d root,size=400GiB -d root,boot.priority=20`.
- **The Windows boot prompt** ("Press any key to boot from CD") cannot be
  answered without a screen. The fix is the no-prompt ISO with the disk
  first in the boot order (above). The prompt exists so that reboots fall
  through to the disk, and the disk-first order does that job.

**Rebuild the Windows runner from blank.** `dpl-ci-windows` is an Incus VM
(48 vCPU, 96 GiB, 400 GiB on `fast`, Secure Boot and a vTPM). The operator's
own `win11` desktop VM is never touched. On platinum:
1. **The install ISO** (once):
   - Run `sudo distrobuilder repack-windows /tank/iso/Win11_x64_English.iso
     <out> --drivers=/tank/iso/virtio-win.iso --windows-version=w11
     --windows-arch=amd64`.
   - Then give the copy the no-prompt UEFI boot image.
     `xorriso -report_el_torito plain` shows where `efisys.bin` sits, and
     `efisys_noprompt.bin` is the same size; copy its sectors over with
     `dd ... conv=notrunc`.
   - The result is `/tank/iso/Win11_x64_English-virtio-noprompt.iso`.
2. **The answers.**
   - Fill in the templates `docs/runbook/forge-windows-autounattend.xml`
     (saved as `autounattend.xml`) and `forge-windows-firstlogon.ps1`
     (saved as `dpl-firstlogon.ps1`). `@@PASSWORD@@` comes from
     `~/.config/dpl-ci/dpl-ci-windows.password` and `@@PUBKEY@@` from
     `~/.ssh/dpl_ci_windows.pub`.
   - Build them into a small ISO with `genisoimage -J -r`. Delete it after
     the install: it holds the password.
3. **The VM, with its boot order set at creation:**
   - `incus init dpl-ci-windows --empty --vm --storage fast -c limits.cpu=48 -c limits.memory=96GiB -c security.secureboot=true -c boot.autostart=true -c image.os=Windows -d root,size=400GiB -d root,boot.priority=20 < /dev/null`
   - add `tpm`, the install ISO (`boot.priority=10`) and the answer ISO;
   - `incus start`.

   Setup takes about 20 minutes, including the first logon and installing
   OpenSSH. Then `ssh -i ~/.ssh/dpl_ci_windows ci@<vm address>`.
4. **The toolchain and the runner.**
   - Copy the pinned installers and `docs/runbook/forge-windows-bootstrap.ps1`
     to `C:\ci\installers`.
   - Run the script with `-Url`, `-Token` (a registration token scoped to
     `hades/devpulselabs`) and `-PasswordFile`.
   - `-VerifyOnly` audits without changing anything.

**Postgres for the backend tests** (plan `backend-postgres` BE1,
2026-12-06). `cargo green` needs a Postgres it may make scratch databases
on, named in `DPL_TEST_BACKEND`. Each forge runner supplies its own, through
its bootstrap. Both scripts are idempotent, so on a runner that already
exists, re-running them adds Postgres and keeps everything else. On
platinum:
- **Linux:** push `forge-runner-bootstrap.sh` in again and run it with the
  same `--url` (no token: the runner is registered). It installs Postgres 19
  from the Postgres project's apt repository, makes the role `dpl_ci`, and
  writes `DPL_TEST_BACKEND` into the runner's `config.yml`.
- **Windows:** copy `postgresql-19.0-1-windows-x64-binaries.zip` (inventory
  row 70; pinned in the script) and `forge-windows-bootstrap.ps1` to
  `C:\ci\installers`. Then run the script with `-Url` and `-PasswordFile`. It
  makes the service `dpl-ci-postgres` and writes `DPL_TEST_BACKEND` and
  `DPL_TEST_POSTGRES_BIN` (the carried-mode test runs those binaries).
- **Check both** with `--verify-only` and `-VerifyOnly`. They name Postgres
  in their last line.

## Historical estate recovery reference

The sections below document the former private-repository estate. They
preserve proven rebuild procedures and incident lessons; they are not the
current CI setup and do not authorize registering runners for this public
repository. Any future estate use needs a separately approved plan that
preserves the public-PR prohibition above. Local developers install the
packages listed in [README](../../README.md#requirements), not a runner.

The former self-hosted runners were rebuilt from scripts in this directory,
verified by those scripts and backed by known-good hypervisor snapshots.

### Estate topology (2026-07-28, PR #122)

| Runner | Guest | Labels | Install root | Bootstrapped by |
|---|---|---|---|---|
| `devpulse-runner-win-01` | Proxmox VM 119 (win x64) | `dpl-win` | `C:\actions\runner-devpulselabs` | `win-runner-bootstrap.ps1` |
| `devpulse-runner-lnx-01` | Proxmox LXC 121 (x64) | `dpl-linux`, `rust` | systemd unit is the truth | `linux-runner-bootstrap.sh` |
| `dpl-linux-clyffy-lab` | ARM64 guest | `dpl-linux` | systemd unit is the truth | `linux-runner-bootstrap.sh` |

Host: the dedicated server (server1 / `ssh.clyffy.ai`, Proxmox; `qm` /
`pct` as root). The dev laptop is NOT a runner. Guests hosting more
than one repo's runner use PER-REPO roots — `C:\actions\runner-<repo>`
on VM 119 (the `platform_devpulse` neighbor lives beside it; separate
directory + service, separate lifecycles, never touch each other's).
Two runner installs must NEVER share or hand off a directory — a
half-moved install left a service pointing at a hollow directory once
(2026-07-28), and the lane only failed when the VM next restarted.

### Rebuild from blank (historical private-repository procedure)

Do not execute this registration procedure against the public repository.

1. Create/restore the guest (or `qm rollback 119 <snapshot>` /
   `pct rollback 121 <snapshot>` to the last known-good).
2. Mint a fresh registration token (expires in ~1 h, single-purpose):
   `gh api -X POST repos/EonsofStupid/devpulselabs/actions/runners/registration-token --jq .token`
3. Run the matching bootstrap script with `--token` / `-Token`.
   Both scripts are idempotent (safe on an already-provisioned guest)
   and end with verify-or-die.
4. Confirm the roster:
   `gh api repos/EonsofStupid/devpulselabs/actions/runners`
   then prove the lane: `gh workflow run green` → both jobs succeed.

Windows guest access without credentials: from the Proxmox host,
`qm guest exec 119 -- <cmd>` (guest agent runs as SYSTEM). Quote
Windows paths — bare backslashes die in the ssh/sh layers; for
anything with embedded quotes, base64 a `.cmd` across and decode with
`certutil`. SYSTEM's installer logs live in `C:\Windows\SystemTemp`,
not `C:\Windows\Temp`.

### Snapshot policy (estate)

After ANY toolchain change that turns the lane green (new MSVC, LLVM,
rust pin, runner major), take a fresh known-good snapshot and name it
by date: `qm snapshot 119 known-good-YYYY-MM-DD` /
`pct snapshot 121 known-good-YYYY-MM-DD`. Keep the last two; delete
older ones. The snapshot is the rollback path when a toolchain bump
breaks the lane.

### Heartbeat (registered estate runners only)

A runner that is registered but offline fails silently — PRs just
queue forever. Check when a job sits queued > ~2 min:

- Roster: `gh api repos/EonsofStupid/devpulselabs/actions/runners`
  (any `"status": "offline"` is an incident).
- On-guest audit, no token needed:
  `win-runner-bootstrap.ps1 -VerifyOnly` /
  `linux-runner-bootstrap.sh --verify-only`.
- Online but jobs stay queued → the listener session predates a
  re-registration: restart the runner service
  (`Restart-Service actions.runner.*` / `./svc.sh stop && ./svc.sh start`).
- Online, but a PR's Windows job sits queued while the runner is busy: that
  is the one Windows slot taken by another run (main's run after each
  merge, a dependabot PR, or the `platform_devpulse` neighbour on VM 119).
  `gh run list` shows which.

### The estate build cache (2026-10-24 configuration)

Each estate lane kept its cargo build folder **outside the checkout**.
`actions/checkout`'s `git clean -ffdx` used to delete `target/` before every
run, so every Windows run rebuilt all ~600 crates twice and took 45–58
minutes. A warm run rebuilds only what changed.

**Where it lived** (the former `green.yml` set `CARGO_TARGET_DIR`):
- **on the runner's data disk** when its `.env` sets `DPL_CI_CACHE_ROOT`:
  `<root>\devpulselabs`, e.g. `D:\ci\cargo\devpulselabs` on VM 119 once
  `-DataDisk` has run;
- otherwise **beside the checkout**, at `<runner workspace>\cargo-target`
  (`C:\actions\runner-devpulselabs\_work\devpulselabs\cargo-target`,
  `/opt/actions-runner/_work/devpulselabs/cargo-target`).

The guard and its limits:
- **The guard:** each run prints the cache size and its disk's free space.
  It wipes the cache, so that run builds cold, when the cache passes 50 GB
  or the disk has under 15 GB free.
- **Wipe it by hand** (e.g. after a toolchain bump, or if a run looks
  haunted): delete the cache folder on the guest. The next run builds cold
  and refills it.
- **Never point two runner installs at one cache.** A cache belongs to one
  runner directory, like the install itself. A shared cache across runners
  is sccache tier 2 (`sccache-shared-build-cache.md`), not a shared folder.

### Scaling an estate runner (the data disk)

A runner guest has two disks:
- **the OS disk**, which is never resized;
- **a data disk** that holds the build cache and nothing else.

The data volume is the only partition on its disk, so growing it is always
one host command and one online resize — no recovery partition in the way.
That is why the cache never lives on C:.

**Give a runner its data disk** (once; it works online, with no reboot):

```sh
# on the Proxmox host, as root
qm config 119 | grep -E '^(scsi|virtio|sata|ide)[0-9]+:'   # the bus in use
pvesm status                                               # a storage with room
qm set 119 --scsi1 <storage>:150                           # a new 150 GB disk
qm guest exec 119 --timeout 600 -- powershell -ExecutionPolicy Bypass -File \
  C:/actions/runner-devpulselabs/_work/devpulselabs/devpulselabs/docs/runbook/win-runner-bootstrap.ps1 -DataDisk
```

`-DataDisk` does the guest side:
- formats only a blank (RAW) disk, as NTFS labelled `ci-data`;
- writes `DPL_CI_CACHE_ROOT=<letter>:\ci\cargo` into this runner's `.env`;
- waits for any running job to finish, then removes the old cache on C:
  and restarts the service.

The next run builds cold onto the data disk; every run after it is warm.

**Grow it** later:

```sh
qm resize 119 scsi1 +100G
```

Then run `-DataDisk` again: it finds the `ci-data` volume and grows it
into the new space.

**Check it:** `win-runner-bootstrap.ps1 -VerifyOnly` reports the data volume
and its free space, and fails if the volume exists but `.env` does not
point at it.

**Add a runner** (more capacity, more slots):
1. Clone the runner VM, or rebuild from blank (§Rebuild).
2. Attach its own data disk.
3. Run the bootstrap with a fresh token, then `-DataDisk`.

The former workflow named no drive and no machine, so a new runner needed only its
own `.env`. Each runner's cache is its own: one cold run, then warm.

**Linux (LXC 121)** is the same pattern:
1. Mount a volume: `pct set 121 -mp0 <storage>:100,mp=/ci-data`.
2. Add `DPL_CI_CACHE_ROOT=/ci-data/cargo` to `/opt/actions-runner/.env`.
3. Restart with `./svc.sh stop && ./svc.sh start` between jobs.

Until then its cache stays beside its checkout (65 GB free, 2026-10-24).

## Security history and lessons

**2026-08-07: the repo returned to PRIVATE** (operator ruling — personal
tool, no open-source exposure) and both estate runners were re-registered
from this runbook's recipe, exactly as §"kept because" below promised. The
lanes moved back to `dpl-win`/`dpl-linux` in `green.yml` the same day
(hosted minutes are metered on private repos — the first private-repo
hosted run burned 67 billable Windows-lane minutes on a docs PR's main
push). The rule's precondition — private repo, every PR author is the
operator — held during that private period. The 2026-10-30 public transition
ends that precondition and requires deregistration before visibility changes.

Re-registration lesson (2026-08-07, the 2026-07-28 hollow-directory failure
RECURRED): LXC 121's rebuild registered on GitHub fine, but the guest still
carried the pre-deregistration systemd unit pointing at the OLD root
(`/home/runner/runner-devpulselabs`), and the bootstrap's
`./svc.sh install || true` swallowed the "already exists" failure — so the
service started the stale install, the listener died with "Not configured",
and the roster showed the runner registered-but-offline. Cure: from the NEW
root, `./svc.sh uninstall` then `install` + `start`, and move the stale
directory aside (`*.stale-<date>`). OPEN hardening: the bootstrap should
detect a unit whose ExecStart is not `$RUNNER_HOME` and refuse loudly
instead of `|| true`-ing past it.

**The rule below was hit for real on 2026-07-30, and the resolution then
was: the estate runners are gone.** The repo went public on 2026-07-30
while both self-hosted runners were still wired to `pull_request`. Both
were deregistered within minutes and `green.yml` moved to GitHub-hosted
images (`windows-latest`, `ubuntu-latest`), which was the rework this rule
demanded.

The rule stands for any future self-hosted runner:

> These runners execute PR code with real privileges (the Windows one ran as
> SYSTEM). That is acceptable ONLY while this repo is private and every PR
> author is the operator. **Never wire a self-hosted runner to
> `pull_request` on a public repo** — fork PRs would run arbitrary code on the
> estate. A label gate or low-privilege account does not authorize an
> exception to this repository's public-PR prohibition.

Everything in this runbook about registering, bootstrapping and rebuilding
was proven again on 2026-08-07: the repo returned to private and both
runners were stood back up from these exact recipes (Windows re-registered
in place; Linux rebuilt from blank into `/opt/actions-runner`).

### Paid-for estate gotchas (2026-07-28, each from a real failing run)

- PowerShell `Restricted` policy silently kills every runner step
  ("running scripts is disabled") — the bootstrap sets RemoteSigned.
- rustup installs per-user: a SYSTEM service needs SYSTEM's profile
  cargo on the MACHINE PATH (and a service restart to see it).
- The Linux twin (2026-08-07, first proof run): the runner snapshots PATH
  into `/opt/actions-runner/.path` AT CONFIG TIME. `config.sh` run via
  `sudo -u runner` from root's non-login shell captures a PATH without
  `/home/runner/.cargo/bin` → every job dies `cargo: command not found`.
  Cure: prepend it to `.path`, restart the service. The bootstrap should
  eventually write `.path` itself after config.sh.
- VS Build Tools does NOT ship `libclang.dll` — bindgen needs the
  standalone LLVM install; the pin matches the dev laptop (18.1.8).
- khronos-egl needs the full apt dep set on Linux — a runner with only
  rustup dies at `pkg-config egl` in the first clippy.
- The 16 GB estate's LNK1318/PDB cures were `green.yml` env (`debug=0`,
  `jobs=8`). Hosted images need their own memory-appropriate build settings;
  a green run must prove a change to those settings.
- **One linker setting for every phase** (2026-10-24, #293). cargo
  fingerprints the target linker. When the test phase overrode
  `.cargo/config.toml`'s `rust-lld.exe` with the full sysroot path, clippy
  and tests rebuilt each other's build scripts and proc-macros (and the ~470
  crates above them) on every run. CI's dev `debug=0` makes the two phases'
  units share file names, so they overwrite each other. A warm run
  rebuilds nothing it already has only while every phase passes cargo the
  same settings — check with `CARGO_LOG=cargo::core::compiler::fingerprint=info`
  (`ConfigSettingsChanged` = a setting differs between invocations).
- **The artifact storage quota** (2026-10-29; the exe-upload pass, now in
  `green.yml`).
  `upload the windows exe` failed with "Artifact storage quota has been hit"
  while the gate itself was green, and the merge law made every code PR red.
  - Private repos share 500 MB, billed by average use over the billing
    month. Deleting artifacts stops future use but does not undo the month's
    count, so a block mid-month lasts until the reset.
  - The usage report needs the `user` auth scope, which is not added.
  - The policy since then: upload from main only, kept 1 day. Don't add
    `continue-on-error` to the upload; it would hide a real failure.
