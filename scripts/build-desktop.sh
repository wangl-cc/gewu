#!/usr/bin/env bash
# Print the application executable selected by this Cargo invocation.
set -euo pipefail

case "${1:-}" in
  debug) profile=dev ;;
  release) profile=release ;;
  *) echo "Usage: $0 debug|release" >&2; exit 2 ;;
esac

cargo build --locked --profile "$profile" -p gewu-gpui --bin gewu-gpui --message-format=json-render-diagnostics |
  jq -ser '[.[] | select(.reason == "compiler-artifact" and .target.name == "gewu-gpui") | .executable // empty]
           | if length == 1 then .[0] else error("Expected one Gewu executable") end'
