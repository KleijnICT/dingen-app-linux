#!/bin/bash
# A Dingen window on the real desktop for a check by hypruse (background
# mode, the agent's workspaces 90-99), with nothing of the owner's: its own
# HOME and folders, the stand-in keyring, and a Dingen server of its own in a
# network namespace (loopback only: nothing listens on the network). Wayland
# and D-Bus are sockets in files, so the window still reaches the desktop.
#
#   hypruse launch -- dev/screen/window-run.sh <work dir> link
#   hypruse launch -- dev/screen/window-run.sh <work dir> upgrade <rc.4 program>
#
# link: the debug build (app id app.dingen.client.test, so the owner's
# Dingen is never asked) on a fresh profile, server plain (test@example.com,
# "correct horse battery") at http://localhost:8183; DINGEN_DEMO=1: a demo
# server instead (sam@example.com has data).
# upgrade: the rc.4 program signed in to that server, with a task made by
# its own CLI, from a copy in <work>/bin; on its own D-Bus, because a
# release build always takes the owner's app id. `touch <work>/install`
# installs the debug build in its place (as scripts/install.sh does);
# `touch <work>/open` starts the program in <work>/bin once more (the next
# start of the same profile). The server and the session end with the
# window's program.
# Caution (28 Dec 2026): hypruse's `ui` could not tell this window's
# accessibility tree from the owner's running Dingen and returned the
# owner's; do not click by name while the owner's Dingen runs. A locked
# session also refuses screenshots.
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$(realpath -m "${1:?work dir}"); mode=${2:?link|upgrade}; old=${3:-}
server_repo=${DINGEN_SERVER_REPO:-$HOME/Projects/dingen-app}

if [ "${DINGEN_IN_NAMESPACE:-}" != 1 ]; then
  rm -rf "$work"; mkdir -p "$work"
  exec unshare -rn env DINGEN_IN_NAMESPACE=1 DINGEN_DEMO="${DINGEN_DEMO:-}" "$0" "$work" "$mode" "$old"
fi
ip link set lo up
pids=()
trap 'for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done' EXIT

data="$work/server"; mkdir -p "$data"
demo=; [ "${DINGEN_DEMO:-}" = 1 ] && demo=1
(cd "$server_repo/apps/server" && exec env PORT=8183 DATA_DIR="$data" DINGEN_DEMO=$demo node dist/index.js >"$work/server.log" 2>&1) &
pids+=($!)
for _ in $(seq 1 80); do curl -sf localhost:8183/api/health >/dev/null && break; sleep 0.25; done
[ -n "$demo" ] || curl -sf -H 'content-type: application/json' -X POST localhost:8183/api/auth/register \
  -d '{"email":"test@example.com","password":"correct horse battery"}' >/dev/null

home="$work/home"
mkdir -p "$home/config/dingen" "$home/data" "$home/state"
printf '{"selfHosted":true,"server":"http://localhost:8183"}\n' >"$home/config/dingen/prefs.json"
export HOME="$home" XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" XDG_STATE_HOME="$home/state" \
  XDG_CACHE_HOME="$home/cache" PATH="$repo/dev/screen/bin:$PATH" SECRET_STORE="$home/secrets" \
  DINGEN_APP_ID=app.dingen.client.test DINGEN_NOTIFY_LOG=1
unset HYPRLAND_INSTANCE_SIGNATURE

case "$mode" in
link)
  exec "$repo/target/debug/dingen" >"$work/app.log" 2>&1
  ;;
upgrade)
  [ -x "$old" ] || { echo "no rc.4 program: $old" >&2; exit 1; }
  mkdir -p "$work/bin"; cp "$old" "$work/bin/dingen"
  # Signed in as rc.4 leaves it: the session file and the token in the
  # (stand-in) keyring.
  headers=$(curl -s -D - -o "$work/login.json" -H 'content-type: application/json' -X POST \
    localhost:8183/api/auth/login -d '{"email":"test@example.com","password":"correct horse battery"}')
  token=$(printf '%s' "$headers" | tr -d '\r' | sed -n 's/^[Ss]et-[Cc]ookie: dingen_session=\([^;]*\).*/\1/p' | head -1)
  user=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["user"]["id"])' "$work/login.json")
  printf '{"email":"test@example.com","server":"http://localhost:8183","userId":"%s"}\n' "$user" \
    >"$home/config/dingen/session.json"
  printf '%s' "$token" | secret-tool store --label Dingen application dingen server http://localhost:8183 user "$user"
  # Nothing of this program reaches the owner's session bus.
  unset DBUS_SESSION_BUS_ADDRESS
  # A task, written and sent by rc.4's own CLI.
  "$work/bin/dingen" add "Made with rc.4" --when today >"$work/rc4-add.log" 2>&1 || true
  cat >"$work/inside.sh" <<INSIDE
#!/bin/sh
while :; do
  [ -e "$work/install" ] && { rm -f "$work/install"; install -m755 "$repo/target/debug/dingen" "$work/bin/dingen"; echo installed >>"$work/beside.log"; }
  [ -e "$work/open" ] && { rm -f "$work/open"; "$work/bin/dingen" >>"$work/app2.log" 2>&1 & echo opened >>"$work/beside.log"; }
  sleep 0.5
done &
exec "$work/bin/dingen" >"$work/app.log" 2>&1
INSIDE
  chmod 755 "$work/inside.sh"
  # The session lasts while the program (or the one it restarted) runs.
  dbus-run-session -- sh -c '"$1" & sleep 3; while pgrep -u "$(id -u)" -f "^$2" >/dev/null; do sleep 1; done' sh "$work/inside.sh" "$work/bin/dingen"
  ;;
esac
