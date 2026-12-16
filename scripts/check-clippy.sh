#!/usr/bin/env bash
# Pass the package selection for the default backend. The alternate backend
# needs a separate invocation so Cargo does not unify the two GPUI features.
set -euo pipefail

cargo clippy --locked "$@" --all-targets -- -D warnings
cargo clippy --locked -p gewu-gpui --no-default-features --all-targets -- -D warnings
