#!/usr/bin/env bash
# Runs the tests that need GTK (src/ui/gtk_checks.rs) on a Broadway display
# of its own: GTK draws for a web page nobody opens, never on the desktop's
# display. Usage: dev/gtk-test.sh [extra cargo test arguments]
set -euo pipefail
cd "$(dirname "$0")/.."

display=":${DINGEN_BROADWAY_DISPLAY:-27}"
port="${DINGEN_BROADWAY_PORT:-18127}"
work="$(mktemp -d)"

gtk4-broadwayd --address 127.0.0.1 --port "$port" "$display" >"$work/broadwayd.log" 2>&1 &
broadway=$!
stop() {
    # Only the broadwayd started here.
    kill "$broadway" 2>/dev/null || true
    wait "$broadway" 2>/dev/null || true
    rm -rf "$work"
}
trap stop EXIT
sleep 1

# Own folders, so prefs and themes of this machine's user are not read.
mkdir -p "$work/config" "$work/data" "$work/state" "$work/cache"
env -u WAYLAND_DISPLAY -u DISPLAY \
    GDK_BACKEND=broadway BROADWAY_DISPLAY="$display" \
    XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" \
    XDG_STATE_HOME="$work/state" XDG_CACHE_HOME="$work/cache" \
    cargo test -j2 gtk_checks "$@"
