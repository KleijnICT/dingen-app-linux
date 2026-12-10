#!/bin/bash
# Tries the command line (docs/cli.md) end to end, with nothing of the
# desktop: in a user and network namespace (loopback only), with its own
# D-Bus session, folders, HOME and stand-in keyring, on a Broadway display of
# its own, against a Dingen server it starts on 8183 and fills with seed.py.
# The debug build with the test application id; first while the app does not
# run (each command is then the only instance), then with the app running in
# the background (each command goes to it over D-Bus).
#
#   cargo build -j2 && dev/cli-test.sh <work dir>
#
# Needs a built Dingen server in DINGEN_SERVER_REPO (default ~/Projects/dingen-app).
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
work=$(realpath -m "${1:?usage: dev/cli-test.sh <work dir>}")
server_repo=${DINGEN_SERVER_REPO:-$HOME/Projects/dingen-app}
[ -x "$repo/target/debug/dingen" ] || { echo "build first: cargo build -j2"; exit 1; }
mkdir -p "$work"

if [ "${DINGEN_IN_NAMESPACE:-}" != 1 ]; then
  exec unshare -rn env DINGEN_IN_NAMESPACE=1 DINGEN_SERVER_REPO="$server_repo" "$0" "$work"
fi

ip link set lo up
# A stand-in network for gio's NetworkMonitor (see dev/headless.sh).
ip link add net0 type dummy && ip link set net0 up && ip addr add 10.77.0.1/24 dev net0 \
  && ip route add default via 10.77.0.2 dev net0 || echo "no stand-in network"
run=$(mktemp -d /tmp/dgcli.XXXX)            # short: socket paths have a limit
pids=()
stop() {
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$run"
}
trap stop EXIT

data="$work/server"; rm -rf "$data"; mkdir -p "$data"
(cd "$server_repo/apps/server" && exec env PORT=8183 DATA_DIR="$data" node dist/index.js >"$work/server.log" 2>&1) &
pids+=($!)
for _ in $(seq 1 80); do curl -sf localhost:8183/api/health >/dev/null && break; sleep 0.25; done
curl -sf -X POST localhost:8183/api/auth/register -H 'content-type: application/json' \
  -d '{"email":"test@example.com","password":"correct horse battery"}' >/dev/null
python3 -I "$repo/dev/screen/seed.py" >/dev/null

home="$work/home"; rm -rf "$home"; mkdir -p "$home/config/dingen" "$home/data" "$home/state" "$home/cache"
# Signed in the way the app keeps it: session.json and the token in the
# stand-in keyring (dev/screen/bin/secret-tool).
python3 -I - "$home" <<'EOF'
import sys, json, urllib.request, http.cookiejar
home = sys.argv[1]
jar = http.cookiejar.CookieJar()
op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
req = urllib.request.Request("http://localhost:8183/api/auth/login", method="POST",
    data=json.dumps({"email": "test@example.com", "password": "correct horse battery"}).encode())
req.add_header("content-type", "application/json")
user = json.loads(op.open(req).read())["user"]
token = next(c.value for c in jar if c.name == "dingen_session")
server = "http://localhost:8183"
json.dump({"server": server, "email": user["email"], "userId": user["id"]},
          open(f"{home}/config/dingen/session.json", "w"))
open(f"{home}/secrets", "w").write(f"application dingen server {server} user {user['id']} \t{token}\n")
EOF

# What a build with the old id left (src/migrate.rs moves it on the first
# start): its autostart entry, launcher files, and the quick-entry shortcut
# written for the old test id, with its line in a stand-in hyprland.lua.
old=io.github.kleijnict.Dingen
mkdir -p "$home/config/autostart" "$home/config/hypr" "$home/data/applications" \
  "$home/data/icons/hicolor/512x512/apps" "$home/data/metainfo"
printf '[Desktop Entry]\nExec=old --background\n' > "$home/config/autostart/$old.desktop"
touch "$home/data/applications/$old.desktop" "$home/data/icons/hicolor/512x512/apps/$old.png" \
  "$home/data/metainfo/$old.metainfo.xml"
printf 'hl.bind("SUPER + CTRL + ALT + SPACE", hl.dsp.exec_cmd("env DINGEN_APP_ID=%s.Test old capture"), { description = "Dingen quick entry" })\n' "$old" \
  > "$home/config/hypr/dingen.lua"
printf -- '-- test\ndo local f = io.open("%s") if f then f:close() dofile("%s") end end -- Dingen: quick-entry shortcut (Settings > General); Dingen removes this line\n-- after\n' \
  "$home/config/hypr/dingen.lua" "$home/config/hypr/dingen.lua" > "$home/config/hypr/hyprland.lua"
printf '{"quickEntryShortcut":"SUPER + CTRL + ALT + SPACE","startAtLogin":true}\n' > "$home/config/dingen/prefs.json"

XDG_RUNTIME_DIR="$run" gtk4-broadwayd --address 127.0.0.1 --port 18131 :31 >"$work/broadway.log" 2>&1 &
pids+=($!)
sleep 1

cat > "$run/inside.sh" <<'EOF'
#!/bin/bash
# Inside the D-Bus session: the commands, without and with the running app.
set -u
d() { "$DINGEN" "$@"; echo "exit $?"; }
first_task() { python3 -I -c 'import json,sys; t=json.load(sys.stdin)["tasks"]; print(t[0]["id"] if t else "")'; }
echo "== migration: the first start with the new id"
"$DINGEN" today --json | python3 -I -c 'import json,sys; j=json.load(sys.stdin); print("signed in as", j.get("account"), "error", j.get("error"))'
c="$XDG_CONFIG_HOME"; old=io.github.kleijnict.Dingen
for f in "$c/autostart/$old.desktop" "$XDG_DATA_HOME/applications/$old.desktop" \
  "$XDG_DATA_HOME/icons/hicolor/512x512/apps/$old.png" "$XDG_DATA_HOME/metainfo/$old.metainfo.xml"; do
  [ -e "$f" ] && echo "STILL THERE: $f" || echo "gone: ${f##*/}"
done
ls "$c/autostart"; grep -o 'Icon=.*' "$c/autostart/"*.desktop
grep -o 'DINGEN_APP_ID=[^ ]*' "$c/hypr/dingen.lua"
echo "hyprland.lua lines: $(wc -l < "$c/hypr/hyprland.lua"), Dingen lines: $(grep -c 'Dingen removes this line' "$c/hypr/hyprland.lua"), line 2 is ours: $(sed -n 2p "$c/hypr/hyprland.lua" | grep -c 'Dingen removes')"
python3 -I -c 'import json,sys; p=json.load(open(sys.argv[1])); print("appId", p.get("appId"), "shortcut", p.get("quickEntryShortcut"))' "$c/dingen/prefs.json"
sum1=$(cat "$c/hypr/"* "$c/autostart/"* | md5sum)
echo "== migration: a second start changes nothing"
"$DINGEN" today --json >/dev/null
[ "$(cat "$c/hypr/"* "$c/autostart/"* | md5sum)" = "$sum1" ] && echo "unchanged" || echo "CHANGED"
echo "== not running: today --json"
d today --json | tee "$WORK/today-alone.json" | head -c 600; echo
id=$("$DINGEN" today --json | first_task)
echo "== not running: complete $id"; d complete "$id"
echo "== not running: complete again (nothing to do)"; d complete "$id"
echo "== not running: reopen"; d reopen "$id"
echo "== not running: unknown id"; d complete NOPE
echo "== not running: add to the Inbox, and for This Evening with notes"
d add -- "Buy milk"
d add --when evening --notes "two
lines" -- "-5 kg of flour"
echo "== not running: add, usage"; d add --when tomorrow -- x; d add -- "   "
echo "== not running: add --stdin (the first line; a second line is not read)"
printf 'Pay the bill\nnot this line\n' | d add --stdin --when today --notes "from stdin"
echo "== not running: add --stdin, no line break at the end"; printf 'Water the fern' | d add --stdin
echo "== not running: add --stdin, refused (empty, blank, 501 characters, not UTF-8, a title too)"
printf '' | d add --stdin; printf '  \n' | d add --stdin
python3 -I -c 'print("x" * 501)' | d add --stdin; printf '\xff\n' | d add --stdin
d add --stdin "Buy milk" </dev/null
echo "== not running: the evening task is in today, commands listed"
"$DINGEN" today --json | python3 -I -c 'import json,sys; j=json.load(sys.stdin); print([ (t["title"], t["evening"]) for t in j["tasks"] if "flour" in t["title"]], j.get("commands"))'
echo "== usage"; d today; d complete
echo "== start the app in the background"
"$DINGEN" --background >"$WORK/app.log" 2>&1 &
app=$!
sleep 4
echo "== running: today --json"
d today --json | tee "$WORK/today-running.json" | head -c 300; echo
echo "== running: complete $id"; d complete "$id"
echo "== running: reopen"; d reopen "$id"
echo "== running: add"; d add --when today -- "Ring the glazier"
"$DINGEN" today --json | python3 -I -c 'import json,sys; j=json.load(sys.stdin); print("running", j["running"], [(t["id"], t["evening"]) for t in j["tasks"] if "glazier" in t["title"]])'
echo "== running: add --stdin; stdin stays open after the line"
{ printf 'Feed the cat\n'; sleep 3; } | {
  start=$(date +%s%N); "$DINGEN" add --stdin --when today; code=$?
  echo "exit $code in $(( ($(date +%s%N) - start) / 1000000 )) ms (the writer keeps stdin open 3000 ms)"
}
echo "== running: while one add --stdin waits for its line, the app answers others"
{ sleep 2; printf 'Slow line\n'; } | "$DINGEN" add --stdin --when today >"$WORK/slow.json" &
slow=$!
sleep 0.5; start=$(date +%s%N)
"$DINGEN" today --json >/dev/null; echo "today answered in $(( ($(date +%s%N) - start) / 1000000 )) ms"
wait "$slow"; echo "slow add: exit $? $(cat "$WORK/slow.json")"
printf '' | d add --stdin
"$DINGEN" today --json | python3 -I -c 'import json,sys; j=json.load(sys.stdin); print([t["title"] for t in j["tasks"] if t["title"] in ("Pay the bill","Feed the cat","Slow line")])'
echo "== running: capture (the drawer)"; d capture
sleep 2; "$DINGEN" today --json | python3 -I -c 'import json,sys; j=json.load(sys.stdin); print("later", [t["id"] for t in j["tasks"] if "glazier" in t["title"]])'
sleep 1
echo "== running: open"; d open
echo "== running: a dingen:// link still opens the task"; d "dingen://task/$id"
echo "== running: a plain second start"; d
sleep 1
kill "$app" 2>/dev/null; wait "$app" 2>/dev/null
echo "== shortcut: no Hyprland config, then a stand-in one (own XDG_CONFIG_HOME)"
d shortcut "SUPER + CTRL + ALT + SPACE"
mkdir -p "$XDG_CONFIG_HOME/hypr"; printf -- '-- test\n' > "$XDG_CONFIG_HOME/hypr/hyprland.lua"
d shortcut "SUPER + CTRL + ALT + SPACE"
tail -n1 "$XDG_CONFIG_HOME/hypr/dingen.lua"; tail -c 120 "$XDG_CONFIG_HOME/hypr/hyprland.lua"
d shortcut off
cat "$XDG_CONFIG_HOME/hypr/hyprland.lua"; ls "$XDG_CONFIG_HOME/hypr"
echo "== signed out"
mv "$XDG_CONFIG_HOME/dingen/session.json" "$XDG_CONFIG_HOME/dingen/session.json.off"
d today --json
mv "$XDG_CONFIG_HOME/dingen/session.json.off" "$XDG_CONFIG_HOME/dingen/session.json"
EOF
chmod +x "$run/inside.sh"
env -u WAYLAND_DISPLAY -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u HYPRLAND_INSTANCE_SIGNATURE \
  XDG_RUNTIME_DIR="$run" GDK_BACKEND=broadway BROADWAY_DISPLAY=:31 GIO_USE_NETWORK_MONITOR=netlink \
  HOME="$home" PATH="$repo/dev/screen/bin:$PATH" SECRET_STORE="$home/secrets" \
  XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" XDG_STATE_HOME="$home/state" \
  XDG_CACHE_HOME="$home/cache" DINGEN_APP_ID=app.dingen.client.test \
  DINGEN="$repo/target/debug/dingen" WORK="$work" \
  timeout 120 dbus-run-session -- "$run/inside.sh" 2>&1 | grep -v -E "dbus-daemon|portal|xdph|fusermount|fuse init|wayland|^$|Gdk-WARNING|broadway server"
