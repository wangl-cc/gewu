#!/usr/bin/env bash
# Assemble a macOS bundle from a compiled gewu-gpui executable.
set -euo pipefail

if [[ $# -ne 4 ]]; then
  echo "Usage: $0 BINARY VERSION BUILD_NUMBER OUTPUT_DIRECTORY" >&2
  exit 2
fi
binary=$1
version=$2
build_number=$3
output=$4
root=$(cd "$(dirname "$0")/.." && pwd)
if [[ ! -x "$binary" || ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-nightly-[0-9]{14})?$ || ! "$build_number" =~ ^[1-9][0-9]*$ ]]; then
  echo "Expected an executable, a stable or nightly version and a positive build number." >&2
  exit 2
fi
lipo -archs "$binary"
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
cp "$root/assets/macos/Info.plist" "$plist"
plutil -replace CFBundleShortVersionString -string "${version%%-*}" "$plist"
plutil -replace CFBundleVersion -string "$build_number" "$plist"
plutil -insert GewuVersion -string "$version" "$plist"
plutil -insert GewuChannel -string "${GEWU_CHANNEL:-development}" "$plist"
plutil -insert GewuCommit -string "${GEWU_COMMIT:-unknown}" "$plist"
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
