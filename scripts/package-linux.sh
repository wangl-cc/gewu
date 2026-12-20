#!/usr/bin/env bash
# Run from the repository root after building the native executable.
set -euo pipefail

binary=${1:?Expected the path to gewu}
archive=${2:?Expected the output tarball path}
id=cc.loongw.Gewu
out=build/linux
mkdir -p "$out"
install -m 755 "$binary" "$out/gewu"
install -m 644 "assets/linux/$id.desktop" "$out/"
install -m 644 assets/icon-light.png "$out/$id.png"
cat LICENSE assets/licenses/*.txt > "$out/LICENSE"
tar -czf "$archive" -C "$out" gewu "$id.desktop" "$id.png" LICENSE
