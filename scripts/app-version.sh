#!/usr/bin/env bash
set -euo pipefail

cargo metadata --locked --no-deps --format-version 1 |
  jq -er '.packages[] | select(.name == "gewu-gpui") | .version'
