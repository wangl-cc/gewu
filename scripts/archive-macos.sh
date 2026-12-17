#!/usr/bin/env bash
# Verify the app as extracted by the updater. Signed builds also need a matching helper.
set -euo pipefail

if [[ $# -lt 3 || $# -gt 4 ]]; then
  echo "Usage: $0 Gewu.app ARCH ARCHIVE.zip [UPDATE_JSON]" >&2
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
lipo "$contents/MacOS/Gewu" -verify_arch "$arch"

if [[ $# -eq 4 ]]; then
  test -x "$contents/Helpers/gewu-update"
  lipo "$contents/Helpers/gewu-update" -verify_arch "$arch"
  version=$(plutil -extract CFBundleShortVersionString raw "$plist")
  build=$(plutil -extract CFBundleVersion raw "$plist")
  minimum=$(plutil -extract LSMinimumSystemVersion raw "$plist")
  while [[ "$minimum" != *.*.* ]]; do minimum=$minimum.0; done
  jq -n --arg version "$version" --argjson build "$build" --arg minimum "$minimum" \
    '{version: $version, build: $build, minimum_macos: $minimum}' > "$4"
fi
mv "$work/Gewu.zip" "$archive"
