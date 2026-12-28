#!/bin/bash
# Upgrading from 1.0.0-rc.4 (headless): rc.4 leaves a server profile as it
# does (session file, token in the stand-in keyring, its own replica with a
# task written and sent by its command line), then this build starts on it.
# It must still be signed in, with the task, and leave the session as it was.
#   dev/upgrade-from-rc4.sh <work dir> <rc.4 program>
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
work=$(realpath -m "$1"); old=$(realpath "$2")
rm -rf "$work"; mkdir -p "$work"
cat >"$work/program" <<PROGRAM
#!/bin/bash
# Runs inside dev/headless.sh (its HOME, server and stand-in keyring).
set -eu
headers=\$(curl -s -D - -o "$work/login.json" -H 'content-type: application/json' -X POST \\
  localhost:8183/api/auth/login -d '{"email":"test@example.com","password":"correct horse battery"}')
token=\$(printf '%s' "\$headers" | tr -d '\r' | sed -n 's/^[Ss]et-[Cc]ookie: dingen_session=\([^;]*\).*/\1/p' | head -1)
user=\$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["user"]["id"])' "$work/login.json")
printf '{"email":"test@example.com","server":"http://localhost:8183","userId":"%s"}\n' "\$user" >"\$XDG_CONFIG_HOME/dingen/session.json"
printf '%s' "\$token" | secret-tool store --label Dingen application dingen server http://localhost:8183 user "\$user"
"$old" add "Made with rc.4" --when today >"$work/rc4-add.log" 2>&1
"$old" today --json >"$work/rc4-today.json" 2>"$work/rc4-today.err" || true
cp "\$XDG_CONFIG_HOME/dingen/session.json" "$work/session-before.json"
ls "\$XDG_DATA_HOME/dingen" | grep "\\.db\$" >"$work/files-before.txt"
"$repo/target/debug/dingen" "\$@"
cp "\$XDG_CONFIG_HOME/dingen/session.json" "$work/session-after.json"
ls "\$XDG_DATA_HOME/dingen" | grep "\\.db\$" >"$work/files-after.txt"
PROGRAM
chmod 755 "$work/program"
cat >"$work/run.txt" <<'RUN'
wait:5000
print:#sync:status
click:Today
wait:800
labels:task-title
windowshot:upgraded
quit
RUN
DINGEN_PROGRAM="$work/program" "$repo/dev/headless.sh" "$work/run.txt" "$work/h" plain | grep -E "^dev: (print|labels) " || true
echo "--- rc.4: $(python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); print("account", d.get("account"), "tasks", len(d.get("today", d.get("tasks", []))))' "$work/rc4-today.json" 2>/dev/null || cat "$work/rc4-today.err")"
cmp -s "$work/session-before.json" "$work/session-after.json" && echo "session file: unchanged" || { echo "session file CHANGED"; diff "$work/session-before.json" "$work/session-after.json"; }
diff "$work/files-before.txt" "$work/files-after.txt" && echo "replica: the same file (rc.4 one kept)"
