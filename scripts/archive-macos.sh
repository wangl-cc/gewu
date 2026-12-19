#!/usr/bin/env bash
# Verify the app as extracted by the updater.
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: $0 Gewu.app ARCH ARCHIVE.zip" >&2
  exit 2
fi
app=$1
arch=$2
archive=$3
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

ditto -c -k --sequesterRsrc --keepParent "$app" "$work/Gewu.zip"
ditto -x -k "$work/Gewu.zip" "$work/expanded"
bundle="$work/expanded/Gewu.app"
contents="$bundle/Contents"
plist="$contents/Info.plist"
codesign --verify --deep --strict "$bundle"
test "$(plutil -extract CFBundleIdentifier raw "$plist")" = cc.loongw.Gewu
test -s "$contents/Resources/Gewu.icns"
test -s "$contents/Resources/Assets.car"
test -x "$contents/MacOS/Gewu"
test "$(lipo -archs "$contents/MacOS/Gewu")" = "$arch"

# Both release jobs run on a native runner. Cross-builds can still check the bundle.
if [[ "$(uname -m)" == "$arch" ]]; then
  "$contents/MacOS/Gewu" --gewu-build-info > "$work/build.json"
  plutil -convert json -o - "$plist" | jq -e --slurpfile app "$work/build.json" '
    .GewuVersion == $app[0].version and
    .CFBundleShortVersionString == ($app[0].version | split("-")[0]) and
    .CFBundleVersion == ($app[0].build | tostring) and
    .GewuChannel == $app[0].channel and .GewuCommit == $app[0].commit
  ' > /dev/null
fi
mv "$work/Gewu.zip" "$archive"
