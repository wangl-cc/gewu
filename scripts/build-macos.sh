#!/usr/bin/env bash
# Build and assemble from the repository root.
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: $0 debug|release BUILD_NUMBER OUTPUT_DIRECTORY" >&2
  exit 2
fi

profile=$1
build=(cargo build --locked -p gewu-gpui --bin gewu-gpui)
case "$profile" in
  debug) ;;
  release) build+=(--release) ;;
  *) echo "Unknown macOS build mode: $1" >&2; exit 2 ;;
esac

export GEWU_BUILD=$2
version=${GEWU_VERSION:-$(scripts/app-version.sh)}
binaries="${CARGO_TARGET_DIR:-target}/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}$profile"
"${build[@]}"
scripts/package-macos.sh "$binaries/gewu-gpui" "$version" "$GEWU_BUILD" "$3"
