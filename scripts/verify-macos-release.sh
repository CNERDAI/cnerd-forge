#!/usr/bin/env bash
set -euo pipefail
app=$1
cli=$2
installer=$3
for artifact in "$app" "$cli" "$installer"; do
  details=$(codesign -dv --verbose=4 "$artifact" 2>&1)
  [[ "$details" == *"Authority=Developer ID Application:"* ]]
  [[ "$details" == *"TeamIdentifier=6T5YW8BTR2"* ]]
done
details=$(codesign -dv --verbose=4 "$app" 2>&1)
[[ "$details" == *"runtime"* ]]
[[ "$(file "$app/Contents/MacOS/cnerd-agent-center")" == *"arm64"* ]]
[[ "$(file "$cli")" == *"arm64"* ]]
xcrun stapler validate "$app"
xcrun stapler validate "$installer"
spctl --assess --type execute --verbose=2 "$app"
spctl --assess --type open --context context:primary-signature --verbose=2 "$installer"
