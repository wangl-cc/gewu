#!/usr/bin/env bash
# Assemble a macOS bundle from a compiled gewu executable.
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "Usage: $0 BINARY OUTPUT_DIRECTORY" >&2
  exit 2
fi
binary=$1
output=$2
root=$(cd "$(dirname "$0")/.." && pwd)
if [[ -e "$output/Gewu.app" ]]; then
  echo "$output/Gewu.app already exists. Select an empty output directory." >&2
  exit 1
fi
mkdir -p "$output"
output=$(cd "$output" && pwd)
staging=$(mktemp -d "$output/.gewu-package.XXXXXX")
trap 'rm -rf "$staging"' EXIT
app=$staging/Gewu.app
resources=$app/Contents/Resources
plist=$app/Contents/Info.plist
mkdir -p "$resources" "$app/Contents/MacOS"
install -m 755 "$binary" "$app/Contents/MacOS/Gewu"
cat "$root/LICENSE" "$root"/assets/licenses/*.txt > "$resources/LICENSE"
"$binary" --gewu-build-info > "$staging/build.json"
plutil -convert json -o - "$root/assets/macos/Info.plist" |
  jq -e --slurpfile app "$staging/build.json" '
    $app[0] as $info | . + {
      CFBundleShortVersionString: ($info.version | split("-")[0]),
      CFBundleVersion: ($info.build | tostring),
      GewuVersion: $info.version, GewuChannel: $info.channel, GewuCommit: $info.commit
    }' | plutil -convert xml1 -o "$plist" -
minimum=$(plutil -extract LSMinimumSystemVersion raw "$plist")
xcrun actool --platform macosx --target-device mac --minimum-deployment-target "$minimum" \
  --app-icon Gewu --compile "$resources" --output-partial-info-plist "$staging/icons.plist" \
  --output-format human-readable-text "$root/assets/macos/Gewu.icon"
for key in CFBundleIconFile CFBundleIconName; do
  plutil -insert "$key" -string "$(plutil -extract "$key" raw "$staging/icons.plist")" "$plist"
done
if [[ -n "${SIGNING_IDENTITY:-}" ]]; then
  codesign --force --options runtime --timestamp --sign "$SIGNING_IDENTITY" "$app"
else
  codesign --force --sign - "$app"
fi
plutil -lint "$plist"
codesign --verify --deep --strict "$app"
mv "$app" "$output/"
echo "$output/Gewu.app"
