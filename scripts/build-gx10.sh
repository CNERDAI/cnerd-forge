#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
node scripts/verify-version.mjs
version=$(node -p 'JSON.parse(require("fs").readFileSync("package.json", "utf8")).version')
output="$PWD/artifacts/gx10"
snapshot=$(mktemp -d "${TMPDIR:-/tmp}/cnerd-gx10.XXXXXX")
trap 'rm -rf "$snapshot"' EXIT
mkdir -p "$output"

# Copy only build inputs, including current uncommitted source. Never mount
# the working tree, Git metadata, user databases, or credentials into Docker.
COPYFILE_DISABLE=1 tar -czf "$snapshot/source.tar.gz" \
  --no-xattrs --no-acls \
  --exclude='.DS_Store' --exclude='src-tauri/target' \
  --exclude='src-tauri/binaries' --exclude='src-tauri/gen' \
  package.json pnpm-lock.yaml pnpm-workspace.yaml index.html \
  tsconfig.json tsconfig.node.json vite.config.ts eslint.config.js \
  LICENSE prompts src src-tauri scripts

docker build --platform linux/arm64 --tag cnerd-gx10-builder:ubuntu24.04 scripts/gx10
docker run --rm --platform linux/arm64 \
  --mount "type=bind,src=$snapshot,dst=/input,readonly" \
  --mount "type=bind,src=$output,dst=/output" \
  --mount type=volume,src=cnerd-gx10-cargo-registry,dst=/opt/cargo/registry \
  --mount type=volume,src=cnerd-gx10-target,dst=/build/src-tauri/target \
  --env "CNERD_RELEASE_VERSION=$version" \
  cnerd-gx10-builder:ubuntu24.04 bash -euc '
    tar -xzf /input/source.tar.gz -C /build
    test "$(uname -m)" = aarch64
    pnpm install --frozen-lockfile
    pnpm version:check
    pnpm tauri build --bundles deb --config scripts/gx10/tauri.conf.json
    package="src-tauri/target/release/bundle/deb/CNerd Forge_${CNERD_RELEASE_VERSION}_arm64.deb"
    test "$(dpkg-deb -f "$package" Architecture)" = arm64
    test "$(dpkg-deb -f "$package" Version)" = "$CNERD_RELEASE_VERSION"
    artifact="CNerd-Forge_${CNERD_RELEASE_VERSION}_linux_arm64.deb"
    cp "$package" "/output/$artifact"
    cd /output
    sha256sum "$artifact" > "$artifact.sha256"
  '
printf 'GX10 installer: %s/CNerd-Forge_%s_linux_arm64.deb\n' "$output" "$version"
