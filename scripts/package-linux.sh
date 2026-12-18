#!/usr/bin/env bash
# Build the native archive on a runner of the target architecture.
set -euo pipefail

cd "$(dirname "$0")/.."
arch=$(uname -m)
case "$(uname -s)-$arch" in
  Linux-x86_64|Linux-aarch64) ;;
  *) echo "Build on Linux x86_64 or aarch64." >&2; exit 1 ;;
esac

binary=$(cargo build --locked --release -p gewu-gpui --bin gewu-gpui --message-format=json-render-diagnostics |
  jq -er 'select(.target.name == "gewu-gpui" and .executable != null) | .executable')
id=cc.loongw.Gewu
out=build/linux
archive="Gewu-linux-$arch.tar.gz"
mkdir -p "$out"
stage=$(mktemp -d "$out/.gewu-package.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT

install -m 755 "$binary" "$stage/gewu"
install -m 644 "flatpak/$id.desktop" "$stage/"
cat LICENSE assets/licenses/*.txt > "$stage/LICENSE"
install -m 644 assets/icon-light.png "$stage/$id.png"
tar -czf "$stage/$archive" -C "$stage" gewu "$id.desktop" "$id.png" LICENSE

# Run the archived binary, including dynamic linking, without a display.
mkdir "$stage/check"
tar -xzf "$stage/$archive" -C "$stage/check"
"$stage/check/gewu" --gewu-build-info |
  jq -e --arg version "${GEWU_VERSION:-$(scripts/app-version.sh)}" \
    --argjson build "${GEWU_BUILD:-0}" --arg channel "${GEWU_CHANNEL:-development}" \
    --arg commit "${GEWU_COMMIT:-unknown}" \
    '.version == $version and .build == $build and .channel == $channel and .commit == $commit' >/dev/null
mv "$stage/$archive" "$out/"
printf 'Built %s/%s\n' "$out" "$archive"
