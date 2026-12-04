#!/bin/sh
# Keep the forge CI's runner instances up (docs/runbook/ci-runners.md,
# "Forge CI"). Installed on platinum as /usr/local/sbin/dpl-ci-keepup and run
# every minute by dpl-ci-keepup.timer.
#
# Why: Incus handles a guest reboot as stop-then-start, and on 2026-12-03 the
# stop failed ("Failed unmounting instance ... device or resource busy"),
# which left the Windows VM STOPPED after each of Setup's reboots. A runner
# must survive its guest restarting itself, Windows Update included.
#
# To stop an instance on purpose, hold it first:
#   sudo mkdir -p /etc/dpl-ci/hold && sudo touch /etc/dpl-ci/hold/<instance>
for instance in dpl-ci-linux dpl-ci-windows; do
  [ -e "/etc/dpl-ci/hold/$instance" ] && continue
  state=$(incus list "$instance" -c s --format csv < /dev/null 2>/dev/null)
  if [ "$state" = STOPPED ]; then
    logger -t dpl-ci-keepup "starting $instance (found stopped, not held)"
    incus start "$instance" < /dev/null
  fi
done
exit 0
