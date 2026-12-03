#!/usr/bin/env bash
# Provision the forge CI runner inside the Incus container `dpl-ci-linux` on
# the platinum server (docs/runbook/ci-runners.md, "Forge CI"). Run as root
# inside the container. Idempotent: safe on an already-provisioned container.
# It ends with verify-or-die.
#
#   incus exec dpl-ci-linux -- bash /root/forge-runner-bootstrap.sh \
#       --url http://<forge-ci's bridge address>:3000 --token <repo runner registration token>
#   incus exec dpl-ci-linux -- bash /root/forge-runner-bootstrap.sh --verify-only
#
# The runner serves exactly one repo, hades/devpulselabs (the token's scope),
# in host mode, with the label `dpl-linux`. The build cache lives outside
# every checkout, in /ci/cargo, so a run rebuilds only what changed.
#
# `--url` is Forgejo as the container reaches it. Jobs get it as
# DPL_FORGE_GIT, so no server address is written into the public repo's
# workflow file.
set -euo pipefail

RUNNER_VERSION=13.3.0
RUNNER_USER=ci
RUNNER_HOME=/ci/runner
RUNNER_NAME=dpl-ci-linux
RUNNER_LABEL=dpl-linux
UNIT=/etc/systemd/system/forgejo-runner.service

URL=""
TOKEN=""
VERIFY_ONLY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --url) URL="$2"; shift 2 ;;
    --token) TOKEN="$2"; shift 2 ;;
    --verify-only) VERIFY_ONLY=1; shift ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

fail() { echo "VERIFY FAILED: $*" >&2; exit 1; }

verify() {
  id "$RUNNER_USER" >/dev/null 2>&1 || fail "user $RUNNER_USER is missing"
  pkg-config --exists egl || fail "egl development files are missing"
  ffmpeg -version >/dev/null 2>&1 || fail "ffmpeg is missing"
  command -v clang >/dev/null || fail "clang is missing"
  runuser -u "$RUNNER_USER" -- bash -lc 'command -v rustup >/dev/null' \
    || fail "rustup is missing for $RUNNER_USER"
  forgejo-runner --version 2>/dev/null | grep -q "$RUNNER_VERSION" \
    || fail "forgejo-runner $RUNNER_VERSION is not installed"
  [ -f "$RUNNER_HOME/.runner" ] || fail "the runner is not registered"
  grep -q "\"$RUNNER_LABEL:host\"" "$RUNNER_HOME/.runner" \
    || fail "the runner is not labelled $RUNNER_LABEL:host"
  grep -q "^ExecStart=/usr/local/bin/forgejo-runner daemon --config $RUNNER_HOME/config.yml$" "$UNIT" \
    || fail "$UNIT does not run $RUNNER_HOME's runner"
  systemctl is-active --quiet forgejo-runner || fail "forgejo-runner.service is not active"
  grep -q "DPL_FORGE_GIT: http" "$RUNNER_HOME/config.yml" || fail "the runner gives jobs no DPL_FORGE_GIT"
  for dir in /ci/cargo /ci/src "$RUNNER_HOME"; do
    [ "$(stat -c %U "$dir")" = "$RUNNER_USER" ] || fail "$dir is not owned by $RUNNER_USER"
  done
  echo "verify: user, packages, rustup, runner $RUNNER_VERSION, registration ($RUNNER_LABEL:host), service and folders are all in place"
}

if [ "$VERIFY_ONLY" = 1 ]; then
  verify
  exit 0
fi

# 1. The build prerequisites: the same list as .github/workflows/green.yml.
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq \
  build-essential cmake pkg-config ffmpeg libssl-dev \
  libegl1-mesa-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libx11-dev libxcursor-dev libxrandr-dev \
  libxi-dev libxtst-dev libxdo-dev libudev-dev libevdev-dev \
  libasound2-dev libpipewire-0.3-dev libdbus-1-dev libgtk-3-dev \
  libgbm-dev libxcb1-dev \
  libpango1.0-dev libcairo2-dev libglib2.0-dev libv4l-dev \
  clang libclang-dev llvm-dev \
  git curl ca-certificates

# 2. The runner's user and folders.
id "$RUNNER_USER" >/dev/null 2>&1 || useradd --create-home --shell /bin/bash "$RUNNER_USER"
mkdir -p /ci/cargo /ci/src "$RUNNER_HOME/work"
chown -R "$RUNNER_USER:$RUNNER_USER" /ci

# 3. rustup with no default toolchain: each run installs the one that
#    rust-toolchain.toml pins.
runuser -u "$RUNNER_USER" -- bash -lc 'command -v rustup >/dev/null || \
  (curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none)'

# 4. The runner binary, checked against its published sha256.
if ! forgejo-runner --version 2>/dev/null | grep -q "$RUNNER_VERSION"; then
  base="https://code.forgejo.org/forgejo/runner/releases/download/v$RUNNER_VERSION"
  file="forgejo-runner-$RUNNER_VERSION-linux-amd64"
  tmp=$(mktemp -d)
  curl -sSfL -o "$tmp/$file" "$base/$file"
  curl -sSfL -o "$tmp/$file.sha256" "$base/$file.sha256"
  (cd "$tmp" && echo "$(cut -d' ' -f1 "$file.sha256")  $file" | sha256sum -c --quiet)
  install -m 0755 "$tmp/$file" /usr/local/bin/forgejo-runner
  rm -rf "$tmp"
fi

# 5. The configuration, then the registration (once).
[ -n "$URL" ] || fail "--url is needed (Forgejo as this container reaches it)"
cat > "$RUNNER_HOME/config.yml" <<YAML
log:
  level: info
runner:
  file: $RUNNER_HOME/.runner
  capacity: 1
  timeout: 3h
  labels:
    - "$RUNNER_LABEL:host"
  envs:
    DPL_FORGE_GIT: $URL
    CARGO_TARGET_DIR: /ci/cargo/devpulselabs
cache:
  enabled: false
host:
  workdir_parent: $RUNNER_HOME/work
YAML
chown "$RUNNER_USER:$RUNNER_USER" "$RUNNER_HOME/config.yml"
if [ ! -f "$RUNNER_HOME/.runner" ]; then
  [ -n "$TOKEN" ] || fail "--token is needed to register"
  (cd "$RUNNER_HOME" && runuser -u "$RUNNER_USER" -- forgejo-runner register --no-interactive \
    --config "$RUNNER_HOME/config.yml" --instance "$URL" --token "$TOKEN" \
    --name "$RUNNER_NAME" --labels "$RUNNER_LABEL:host")
fi

# 6. The service.
cat > "$UNIT" <<UNIT
[Unit]
Description=Forgejo runner for hades/devpulselabs (docs/runbook/ci-runners.md)
After=network-online.target
Wants=network-online.target

[Service]
User=$RUNNER_USER
WorkingDirectory=$RUNNER_HOME
Environment=PATH=/home/$RUNNER_USER/.cargo/bin:/usr/local/bin:/usr/bin:/bin
ExecStart=/usr/local/bin/forgejo-runner daemon --config $RUNNER_HOME/config.yml
Restart=always
RestartSec=10

[Install]
WantedBy=multi-user.target
UNIT
systemctl daemon-reload
systemctl enable --now forgejo-runner
systemctl restart forgejo-runner

verify
