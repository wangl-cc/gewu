#!/bin/sh
# Release inserts the download URLs and hashes from verified release records.
set -eu

fail() {
  printf '%s\n' "$1" >&2
  exit 1
}

cleanup() {
  if [ -d "$stage/previous.app" ] && [ ! -e "$target" ]; then
    mv "$stage/previous.app" "$target" || fail "Restore Gewu from $stage/previous.app."
  fi
  rm -rf "$stage"
}

install_macos() {
  ditto -x -k "$stage/archive" "$stage"
  app="$stage/Gewu.app"
  codesign --verify --deep --strict "$app"
  if [ -e "$target" ]; then
    identifier=$(plutil -extract CFBundleIdentifier raw "$target/Contents/Info.plist")
    [ "$identifier" = cc.loongw.Gewu ] || fail "Another application occupies $target."
    mv "$target" "$stage/previous.app"
  fi
  mv "$app" "$target"
}

install_linux() {
  id=cc.loongw.Gewu
  case "${XDG_DATA_HOME:-}" in
    /*) data=$XDG_DATA_HOME ;;
    *) data="$HOME/.local/share" ;;
  esac
  icons="$data/icons/hicolor/512x512/apps"
  tar -xzf "$stage/archive" -C "$stage"
  # Check dynamic linking on this distribution before replacing a working binary.
  "$stage/gewu" --gewu-build-info >/dev/null

  # Graphical sessions may not have ~/.local/bin on PATH. Quote the absolute
  # path for both the desktop entry string and its Exec command line.
  escaped=$(printf '%s\n' "$target" | sed 's/\\/\\\\\\\\/g; s/["$`]/\\\\&/g; s/%/%%/g')
  GEWU_EXEC="$escaped" awk '/^Exec=/ { $0 = "Exec=\"" ENVIRON["GEWU_EXEC"] "\" %F" } { print }' \
    "$stage/$id.desktop" > "$stage/launcher"
  mkdir -p "$data/applications" "$icons" "$data/licenses/gewu"
  install -m 644 "$stage/LICENSE" "$data/licenses/gewu/LICENSE"
  install -m 644 "$stage/launcher" "$data/applications/$id.desktop"
  install -m 644 "$stage/$id.png" "$icons/$id.png"
  mv -f "$stage/gewu" "$target"
}

main() {
  channel=${GEWU_CHANNEL:-stable}
  arch=$(uname -m)
  case "$(uname -s)-$arch" in
    Darwin-arm64|Darwin-x86_64) platform="macos-$arch" ;;
    Linux-aarch64|Linux-x86_64) platform="linux-$arch" ;;
    *) fail "Gewu does not support this platform." ;;
  esac
  case "$channel:$platform" in
    # GEWU_ARTIFACTS
    *) url='' sha256='' ;;
  esac
  [ -n "$url" ] && [ -n "$sha256" ] || fail "No $channel release for $platform."

  case "$platform" in
    macos-*)
      dir=/Applications
      if [ -d "$HOME/Applications/Gewu.app" ] || { [ ! -e "$dir/Gewu.app" ] && [ ! -w "$dir" ]; }; then
        dir="$HOME/Applications"
      fi
      target="$dir/Gewu.app"
      ;;
    linux-*)
      dir="$HOME/.local/bin"
      target="$dir/gewu"
      [ ! -d "$target" ] || fail "A directory occupies $target."
      ;;
  esac
  [ ! -L "$target" ] || fail "Refusing to replace a symlink at $target."
  mkdir -p "$dir"
  stage=$(mktemp -d "$dir/.gewu-install.XXXXXXXX")
  trap 'cleanup' 0
  trap 'exit 1' HUP INT TERM
  curl -q -fsSL --proto '=https' --proto-redir '=https' -o "$stage/archive" "$url"
  case "$platform" in
    macos-*) digest=$(shasum -a 256 < "$stage/archive") ;;
    linux-*) digest=$(sha256sum < "$stage/archive") ;;
  esac
  [ "${digest%% *}" = "$sha256" ] || fail "Gewu download failed SHA-256 verification."
  case "$platform" in
    macos-*) install_macos ;;
    linux-*) install_linux ;;
  esac
  printf 'Installed %s\n' "$target"
}

main
