#!/usr/bin/env bash
set -euo pipefail

# Run only inside the disposable Linux validation container, as its test user.
test "$(id -u)" -ne 0
test "$(uname -m)" = aarch64
mkdir -p /tmp/cnerd-smoke "$HOME/.local/share/keyrings"
eval "$(printf '\n' | gnome-keyring-daemon --unlock --components=secrets)"

app_pid=''
trap 'if [[ -n "$app_pid" ]]; then kill "$app_pid" 2>/dev/null || true; fi' EXIT

start_and_check() {
  cnerd-agent-center > "/tmp/cnerd-smoke/app-$1.log" 2>&1 &
  app_pid=$!
  for attempt in $(seq 1 30); do
    kill -0 "$app_pid"
    if cnerd status --json > "/tmp/cnerd-smoke/status-$1.json" 2>/tmp/cnerd-smoke/cli-error.log; then
      return 0
    fi
    sleep 1
  done
  cat /tmp/cnerd-smoke/cli-error.log >&2
  return 1
}

cnerd --version
start_and_check first
cnerd project list --json > /tmp/cnerd-smoke/projects.json
script -qec 'cnerd app open' /tmp/cnerd-smoke/launcher.log
sleep 3
import -window root /tmp/cnerd-smoke/desktop.png
kill "$app_pid"
wait "$app_pid" || true
app_pid=''
start_and_check reopened
echo 'Linux ARM64 desktop startup, authenticated CLI, app launcher, project listing, and reopen checks passed.'
