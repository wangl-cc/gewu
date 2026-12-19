#!/usr/bin/env bash
# Build and assemble from the repository root.
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: $0 debug|release BUILD_NUMBER OUTPUT_DIRECTORY" >&2
  exit 2
fi

export GEWU_BUILD=$2
version=${GEWU_VERSION:-$(scripts/app-version.sh)}
binary=$(scripts/build-desktop.sh "$1")
scripts/package-macos.sh "$binary" "$version" "$GEWU_BUILD" "$3"
