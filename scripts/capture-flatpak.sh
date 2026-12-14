#!/usr/bin/env bash
# Run under dbus-run-session with the user bundle already installed.
set -euo pipefail

if [[ $# != 1 || $1 != *.png ]]; then
    echo "Usage: $0 OUTPUT.png" >&2
    exit 2
fi

capture_window() {
    # Xvfb has no DRI3 presentation surface, even on a runner with a GPU.
    # Feed the same fixture as the headless scenes through stdin. The sandbox
    # needs no host file access and the QA file never enters the user's history.
    # Expand the shell variables inside the sandbox.
    # shellcheck disable=SC2016
    flatpak run --user --nodevice=dri --nosocket=wayland --env=LIBGL_ALWAYS_SOFTWARE=1 \
        --command=sh cc.loongw.Gewu -ec '
        test "$FLATPAK_ID" = cc.loongw.Gewu
        test -s /app/share/applications/$FLATPAK_ID.desktop
        test -s /app/share/metainfo/$FLATPAK_ID.metainfo.xml
        test -s /app/share/icons/hicolor/512x512/apps/$FLATPAK_ID.png
        work=$(mktemp -d)
        export XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state"
        sample="$work/Harbor observations.csv"
        cat > "$sample"
        gewu "$sample" &
        pid=$!
        trap "kill $pid 2>/dev/null || true" EXIT
        # A file enters the recent list only after its table loads.
        state=${XDG_STATE_HOME:-$XDG_DATA_HOME}/gewu/state.json
        until test -f "$state" && grep -Fq "$sample" "$state"; do
            kill -0 "$pid"
            sleep 0.2
        done
        echo loaded
        wait "$pid"
    ' < "$1" > "$2/status" &
    job=$!
    trap 'kill "$job" 2>/dev/null || true' EXIT
    until [[ -f "$2/status" ]] && grep -Fxq loaded "$2/status"; do
        kill -0 "$job" || { echo "Gewu exited before loading the CSV" >&2; exit 1; }
        sleep 0.2
    done

    window=$(xdotool search --sync --onlyvisible --limit 1 --name '^Harbor observations[.]csv$')
    [[ $window =~ ^[1-9][0-9]*$ ]] || { echo "Expected one CSV window ID" >&2; exit 1; }
    xdotool windowfocus --sync "$window"
    # Loading can finish before X11 presents a frame. Look for antialiased
    # glyphs in the table body, away from the toolbar and loading message.
    local convert=convert
    if command -v magick >/dev/null; then convert=magick; fi
    while true; do
        import -silent -window "$window" "$2/frame.png"
        shades=$("$convert" "$2/frame.png" -crop 380x240+80+160 +repage -colorspace Gray -depth 8 -format '%k' info:)
        if (( shades > 16 )); then return; fi
        sleep 0.2
    done
}

fixture="$(dirname "$0")/../tools/ui-capture/fixtures/Harbor observations.csv"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
unset WAYLAND_DISPLAY WAYLAND_SOCKET
# xvfb-run may use dash, which drops exported Bash functions.
declare -f capture_window > "$tmp/capture.sh"
echo 'capture_window "$@"' >> "$tmp/capture.sh"
timeout -k 5s 90s xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" \
    bash -euo pipefail "$tmp/capture.sh" "$fixture" "$tmp" || {
        echo "Failed to capture the loaded Gewu window on Xvfb within 90 seconds" >&2
        exit 1
    }
mkdir -p "$(dirname "$1")"
mv -T -- "$tmp/frame.png" "$1"
