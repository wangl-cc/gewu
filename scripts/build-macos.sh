#!/usr/bin/env bash
# Build and assemble from the repository root. Distribution bundles always
# include the updater and require the release signing identity.
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: $0 debug|release|distribution BUILD_NUMBER OUTPUT_DIRECTORY" >&2
  exit 2
fi

case "$1" in
  debug) profile=debug ;;
  release) profile=release ;;
  distribution)
    : "${SIGNING_IDENTITY:?Configure SIGNING_IDENTITY}"
    profile=release
    ;;
  *) echo "Unknown macOS build mode: $1" >&2; exit 2 ;;
esac

version=$(scripts/app-version.sh)
binaries="${CARGO_TARGET_DIR:-target}/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}$profile"
build=(cargo build --locked -p gewu-gpui)
package=(scripts/package-macos.sh "$binaries/gewu-gpui" "$version" "$2" "$3")
if [[ "$profile" == release ]]; then
  build+=(--release)
fi
if [[ "$1" == distribution ]]; then
  build+=(-p gewu-update)
  package+=("$binaries/gewu-update")
fi
"${build[@]}"
"${package[@]}"
