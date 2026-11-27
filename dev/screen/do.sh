#!/bin/sh
# do.sh <run.txt> [VAR=value...]: runs the app with a DINGEN_DO script on the
# test monitor until it quits (at most 120 s). Refuses a sign-in that does
# not tick Self-hosted first, and runs only with the test monitor up.
. "$(dirname "$0")/lib.sh"
RUN=$1; shift
# Never Dingen's own server: a sign-in must tick Self-hosted (with `check:`,
# which cannot untick it), and `click:` on it is refused as it toggles.
grep -q "^click:Self-hosted" "$RUN" && { echo "REFUSED: use check:Self-hosted, click toggles"; exit 1; }
grep -qE "#submit|#demo:" "$RUN" && ! grep -q "^check:Self-hosted" "$RUN" && { echo "REFUSED: sign-in without Self-hosted"; exit 1; }
monitor_up || { echo "REFUSED: no test monitor (testenv.sh up)"; exit 1; }
[ -f "$DIR/app.pid" ] && kill -0 "$(cat "$DIR/app.pid")" 2>/dev/null && { echo "REFUSED: a test run is still going"; exit 1; }
mkdir -p "$DIR/shots" "$DIR/run"
: > "$DIR/run/app.log"
export DINGEN_DO="$(cat "$RUN")" DINGEN_SHOTS="$DIR/shots" DINGEN_NOTIFY_LOG=1
env "$@" "$HERE/launch.sh" &
PID=$!
echo $PID > "$DIR/app.pid"
"$HERE/guard.sh" $PID || { rm -f "$DIR/app.pid"; exit 1; }
for i in $(seq 1 240); do kill -0 $PID 2>/dev/null || break; sleep 0.5; done
kill $PID 2>/dev/null; wait $PID 2>/dev/null
rm -f "$DIR/app.pid"
grep -E "^dev: .*: |GUARD|panicked|no screenshot" "$DIR/run/app.log" | head -20
