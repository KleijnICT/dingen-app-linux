#!/bin/sh
# launch.sh [args]: the debug build with its own XDG dirs, a stand-in
# secret-tool (never the real keyring) and the test application id.
. "$(dirname "$0")/lib.sh"
mkdir -p "$DIR/run/config/dingen" "$DIR/run/data" "$DIR/run/state"
# A fresh start shows the sign-in screen for our own server, never Dingen's.
PREFS="$DIR/run/config/dingen/prefs.json"
[ -f "$PREFS" ] || printf '{"selfHosted":true,"server":"http://localhost:%s"}\n' "$PORT" > "$PREFS"
export PATH="$HERE/bin:$PATH" SECRET_STORE="$DIR/run/secrets" \
  XDG_CONFIG_HOME="$DIR/run/config" XDG_DATA_HOME="$DIR/run/data" XDG_CACHE_HOME="$DIR/run/cache" \
  XDG_STATE_HOME="${DINGEN_STATE_HOME:-$DIR/run/state}" DINGEN_APP_ID="$TEST_APP_ID"
exec "$REPO/target/debug/dingen" "$@" >> "$DIR/run/app.log" 2>&1
