#!/bin/bash
# Makes the store screenshots (store/screenshots/*-light.png, *-dark.png) of
# the debug build, signed in to a demo account of a Dingen server of its own.
# Everything runs in a user and network namespace without network (only
# loopback): the app cannot reach any other server, nor the desktop's own
# D-Bus, keyring or display; GTK draws on a Broadway display of its own and
# the windowshot: step saves what it draws. Needs a built Dingen server in
# DINGEN_SERVER_REPO (default ~/Projects/dingen-app, apps/server/dist).
# Usage: cargo build -j2 && dev/screenshots.sh [work directory]
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
work=${1:-$(mktemp -d)}
server_repo=${DINGEN_SERVER_REPO:-$HOME/Projects/dingen-app}
mkdir -p "$work"
[ -x "$repo/target/debug/dingen" ] || { echo "build first: cargo build -j2"; exit 1; }
[ -f "$server_repo/apps/server/dist/index.js" ] || { echo "no built server in $server_repo"; exit 1; }

if [ "${DINGEN_IN_NAMESPACE:-}" != 1 ]; then
  exec unshare -rn env DINGEN_IN_NAMESPACE=1 DINGEN_SERVER_REPO="$server_repo" "$0" "$work"
fi

# Inside the namespace from here on.
ip link set lo up
run=$(mktemp -d /tmp/dgshot.XXXX)          # short: socket paths have a limit
pids=()
stop() {
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$run"
}
trap stop EXIT

data="$work/server"; rm -rf "$data"; mkdir -p "$data"
(cd "$server_repo/apps/server" && PORT=8183 DATA_DIR="$data" DINGEN_DEMO=1 exec node dist/index.js >"$work/server.log" 2>&1) &
pids+=($!)
for _ in $(seq 1 80); do curl -sf localhost:8183/api/health >/dev/null && break; sleep 0.25; done
curl -sf localhost:8183/api/health >/dev/null || { echo "the server did not start"; tail "$work/server.log"; exit 1; }

XDG_RUNTIME_DIR="$run" gtk4-broadwayd --address 127.0.0.1 --port 18129 :29 >"$work/broadway.log" 2>&1 &
pids+=($!)
sleep 1

mkdir -p "$work/shots"
for scheme in light dark; do
  home="$work/$scheme"; rm -rf "$home"
  mkdir -p "$home/config/dingen" "$home/data" "$home/state"
  printf '{"selfHosted":true,"server":"http://localhost:8183"}\n' > "$home/config/dingen/prefs.json"
  script=$(sed "s/TAG/$scheme/g" "$repo/dev/screen/runs/store.txt")
  env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u HYPRLAND_INSTANCE_SIGNATURE \
    XDG_RUNTIME_DIR="$run" GDK_BACKEND=broadway BROADWAY_DISPLAY=:29 \
    ADW_DEBUG_COLOR_SCHEME="prefer-$scheme" LANG=en_US.UTF-8 LANGUAGE=en \
    HOME="$home" PATH="$repo/dev/screen/bin:$PATH" SECRET_STORE="$home/secrets" \
    XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" XDG_STATE_HOME="$home/state" \
    DINGEN_APP_ID=io.github.kleijnict.Dingen.Test DINGEN_SHOTS="$work/shots" DINGEN_DO="$script" \
    timeout 90 dbus-run-session -- "$repo/target/debug/dingen" >"$work/app-$scheme.log" 2>&1 || true
  grep "^dev: " "$work/app-$scheme.log" | grep ": " | grep -v "^dev: [a-z]*:[^:]*$" || true
done
ls -l "$work/shots"
