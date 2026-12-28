#!/bin/bash
# Runs the debug build with a DINGEN_DO script and nothing of the desktop:
# in a user and network namespace (loopback only, so no other server can be
# reached), with its own D-Bus, HOME, folders and stand-in keyring, on a
# Broadway display of its own, against a Dingen server it starts itself on
# port 8183. windowshot:/sheetshot: steps save into <work>/shots.
#
#   dev/headless.sh <run file> <work dir> [plain|demo|mail|mail-refuse] [light|dark] [requests]
#
# plain: a server with the account test@example.com ("correct horse
# battery"); demo: a demo server; mail / mail-refuse: plain, with outgoing
# mail to a local sink that keeps every mail as a file in <work>/mail, or
# refuses it. `requests`: registration "invite" and invitation requests
# mailed to invites@example.com (api.md §5.5). Needs a built Dingen server in
# DINGEN_SERVER_REPO (default ~/Projects/dingen-app).
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
run_file=$(realpath "$1"); [ -n "${DINGEN_THEN:-}" ] && DINGEN_THEN=$(realpath "$DINGEN_THEN"); work=$(realpath -m "$2"); kind=${3:-plain}; scheme=${4:-light}; setup=${5:-}
server_repo=${DINGEN_SERVER_REPO:-$HOME/Projects/dingen-app}
[ -x "$repo/target/debug/dingen" ] || { echo "build first: cargo build -j2"; exit 1; }
mkdir -p "$work"

if [ "${DINGEN_IN_NAMESPACE:-}" != 1 ]; then
  exec unshare -rn env DINGEN_IN_NAMESPACE=1 DINGEN_SERVER_REPO="$server_repo" "$0" "$run_file" "$work" "$kind" "$scheme" "$setup"
fi

ip link set lo up
# A stand-in network that gio's NetworkMonitor reads (netlink): a dummy
# link with a default route. DINGEN_NET=<script> runs beside the app, as
# root of this namespace, to take it away and give it back (dev/net.sh).
ip link add net0 type dummy && ip link set net0 up && ip addr add 10.77.0.1/24 dev net0 \
  && ip route add default via 10.77.0.2 dev net0 || echo "no stand-in network"
run=$(mktemp -d /tmp/dghl.XXXX)            # short: socket paths have a limit
pids=()
stop() {
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$run"
}
trap stop EXIT

smtp=()
case "$kind" in
mail|mail-refuse)
  refuse=; [ "$kind" = mail-refuse ] && refuse=refuse
  python3 -I "$repo/dev/screen/smtp-sink.py" 2526 "$work/mail" $refuse >"$work/smtp.log" 2>&1 &
  pids+=($!)
  smtp=(SMTP_HOST=127.0.0.1 SMTP_PORT=2526 "SMTP_FROM=Dingen test <dingen@example.com>")
  sleep 0.5
  ;;
esac
demo=; [ "$kind" = demo ] && demo=1
data="$work/server"; rm -rf "$data"; mkdir -p "$data"
(cd "$server_repo/apps/server" && exec env PORT=8183 DATA_DIR="$data" DINGEN_DEMO=$demo "${smtp[@]}" node dist/index.js >"$work/server.log" 2>&1) &
echo $! >"$work/server.pid"   # for a script beside the app that stops it
pids+=($!)
for _ in $(seq 1 80); do curl -sf localhost:8183/api/health >/dev/null && break; sleep 0.25; done
api() { curl -sf -H 'content-type: application/json' -b "$work/cookies" -c "$work/cookies" "$@"; }
if [ -z "$demo" ]; then
  api -X POST localhost:8183/api/auth/register -d '{"email":"test@example.com","password":"correct horse battery"}' >/dev/null
fi
if [ "$setup" = requests ]; then
  api -X PUT localhost:8183/api/admin/registration -d '{"mode":"invite"}' >/dev/null
  api -X PUT localhost:8183/api/admin/invitation-request -d '{"address":"invites@example.com","language":"en"}' >/dev/null
fi
rm -f "$work/cookies"

XDG_RUNTIME_DIR="$run" gtk4-broadwayd --address 127.0.0.1 --port 18130 :30 >"$work/broadway.log" 2>&1 &
pids+=($!)
sleep 1

home="$work/home-$scheme"; rm -rf "$home"
mkdir -p "$home/config/dingen" "$home/data" "$home/state" "$work/shots"
printf '{"selfHosted":true,"server":"http://localhost:8183"}\n' > "$home/config/dingen/prefs.json"
# DINGEN_HYPR=lua|conf: a stand-in Hyprland config in the test HOME, for
# the quick-entry shortcut (src/shortcut.rs writes next to it).
case "${DINGEN_HYPR:-}" in
lua) mkdir -p "$home/config/hypr"; printf -- '-- test\nrequire("hypr.bindings")\n' > "$home/config/hypr/hyprland.lua" ;;
conf) mkdir -p "$home/config/hypr"; printf '# test\nsource = ~/.config/hypr/bindings.conf\n' > "$home/config/hypr/hyprland.conf" ;;
esac
# DINGEN_QUIET=1: Omarchy's notifications on Do Not Disturb (the completion
# sound then stays silent, src/sound.rs).
if [ "${DINGEN_QUIET:-}" = 1 ]; then
  mkdir -p "$home/state/omarchy/notifications"
  printf '{"dnd":true}\n' > "$home/state/omarchy/notifications/quiet.json"
fi
if [ -n "${DINGEN_NET:-}" ]; then
  WORK="$work" sh "$DINGEN_NET" >"$work/net.log" 2>&1 &
  pids+=($!)
fi
# DINGEN_BESIDE=<script>: another script beside the app (WORK set), such as
# dev/screen/update-beside.sh, which installs a new program while it runs.
if [ -n "${DINGEN_BESIDE:-}" ]; then
  WORK="$work" sh "$DINGEN_BESIDE" >"$work/beside.log" 2>&1 &
  pids+=($!)
fi
# DINGEN_PROGRAM=<file>: start that program instead of the debug build (a
# copy that a test replaces). A program that restarts itself leaves its
# successor's process id in <work>/successor.pid; the session (its D-Bus)
# lasts until that one ends too.
program=${DINGEN_PROGRAM:-$repo/target/debug/dingen}
rm -f "$work/successor.pid"
# launch <run file> <log>: the app with that DINGEN_DO script.
launch() {
  env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u HYPRLAND_INSTANCE_SIGNATURE \
    XDG_RUNTIME_DIR="$run" GDK_BACKEND=broadway BROADWAY_DISPLAY=:30 \
    GIO_USE_NETWORK_MONITOR=netlink ADW_DEBUG_COLOR_SCHEME="prefer-$scheme" LANG="${DINGEN_LANG:-en_US.UTF-8}" \
    HOME="$home" PATH="$repo/dev/screen/bin:$PATH" SECRET_STORE="$home/secrets" \
    XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" XDG_STATE_HOME="$home/state" \
    DINGEN_APP_ID=app.dingen.client.test DINGEN_SHOTS="$work/shots" DINGEN_DO="$(cat "$1")" \
    timeout 120 dbus-run-session -- sh -c '"$1"; [ "$3" = wait ] || exit 0; sleep 1; while [ -f "$2" ] && kill -0 "$(cat "$2")" 2>/dev/null; do sleep 0.2; done' \
      sh "$program" "$work/successor.pid" "${DINGEN_PROGRAM:+wait}" >"$2" 2>&1 || true
  grep "^dev: " "$2" || true
}
launch "$run_file" "$work/app.log"
# DINGEN_THEN=<run file>: the app once more, on the same HOME (signed in
# as the first run left it), with that script. DINGEN_KEYRING=locked: in
# that start the stand-in keyring's first lookup hangs, as a locked
# keyring waiting for its prompt does (dev/screen/bin/secret-tool).
if [ -n "${DINGEN_THEN:-}" ]; then
  [ "${DINGEN_KEYRING:-}" = locked ] && touch "$home/secrets.locked"
  echo "dev: --- second start"
  launch "$DINGEN_THEN" "$work/app2.log"
fi
