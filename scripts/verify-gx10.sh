#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
version=$(node -p 'JSON.parse(require("fs").readFileSync("package.json", "utf8")).version')
output="$PWD/artifacts/gx10"
test -f "$output/CNerd-Forge_${version}_linux_arm64.deb"

# This installs only inside a disposable container. The test user has a fresh
# home directory and credential store; no host application data is mounted.
docker run --rm --platform linux/arm64 \
  --mount "type=bind,src=$output,dst=/output" \
  --mount "type=bind,src=$PWD/scripts/gx10,dst=/checks,readonly" \
  --env "CNERD_RELEASE_VERSION=$version" \
  ubuntu:24.04@sha256:224a1869083a311ef3f13648a154ba79832fbef6364d31493642ca03082da254 bash -euc '
    cd /output
    artifact="CNerd-Forge_${CNERD_RELEASE_VERSION}_linux_arm64.deb"
    sha256sum -c "$artifact.sha256"
    apt-get update
    DEBIAN_FRONTEND=noninteractive apt-get install --no-install-recommends --yes \
      ca-certificates file imagemagick dbus-x11 gnome-keyring \
      libgtk-3-bin xauth xvfb fonts-dejavu-core "/output/$artifact"
    dpkg-deb --info "$artifact" > package-info.txt
    dpkg-deb --contents "$artifact" > package-contents.txt
    file /usr/bin/cnerd-agent-center /usr/bin/cnerd > executable-types.txt
    ldd /usr/bin/cnerd-agent-center > shared-libraries.txt
    if grep -q "not found" shared-libraries.txt; then exit 1; fi
    useradd --create-home --uid 10001 cnerd-smoke
    result=0
    runuser -u cnerd-smoke -- xvfb-run -a -s "-screen 0 1440x1000x24" \
      dbus-run-session -- bash /checks/desktop-smoke.sh || result=$?
    if test -d /tmp/cnerd-smoke; then cp -R /tmp/cnerd-smoke /output/; fi
    exit "$result"
  '
