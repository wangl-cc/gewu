#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
id=cc.loongw.Gewu
out=build/flatpak
bundle="$out/$id.flatpak"

desktop-file-validate "flatpak/$id.desktop"
appstreamcli validate --no-net "flatpak/$id.metainfo.xml"

# Only dependency preparation uses the host Cargo. The SDK compiles offline.
mkdir -p "$out"
cargo vendor --locked --versioned-dirs "$out/vendor" > "$out/config.toml"
# The SDK has a separate environment. Pass the release identity, leaving
# installation and updates to Flatpak.
{
    echo '[env]'
    echo 'GEWU_UPDATE_KEYS = { value = "", force = true }'
    for name in GEWU_VERSION GEWU_BUILD GEWU_CHANNEL GEWU_COMMIT; do
        if [[ -n ${!name:-} ]]; then
            printf '%s = "%s"\n' "$name" "${!name}"
        fi
    done
} >> "$out/config.toml"
flatpak-builder --user --install-deps-from=flathub --disable-rofiles-fuse \
    --state-dir="$out/state" --repo="$out/repo" --force-clean \
    "$out/app" "flatpak/$id.yml"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$out/repo" "$bundle" "$id"
printf 'Built %s\n' "$bundle"
