#!/bin/sh
# guard.sh <pid>: the app's window must open on the test monitor's
# workspace, alone. Anything else stops the app at once.
. "$(dirname "$0")/lib.sh"
PID=$1
for i in $(seq 1 100); do
  kill -0 "$PID" 2>/dev/null || { echo "GUARD: the app ended"; exit 1; }
  WS=$(hyprctl clients -j | json "print(next((c['workspace']['id'] for c in d if c.get('pid')==$PID), ''))")
  if [ -n "$WS" ]; then
    if [ "$WS" != "$(test_workspace)" ]; then kill "$PID"; echo "GUARD: window on workspace $WS, not the test one: stopped"; exit 1; fi
    OTHER=$(hyprctl clients -j | json "print(sum(1 for c in d if c['workspace']['id']==$WS and c.get('pid')!=$PID))")
    [ "$OTHER" = 0 ] || { kill "$PID"; echo "GUARD: other windows on the test workspace: stopped"; exit 1; }
    exit 0
  fi
  sleep 0.1
done
kill "$PID"; echo "GUARD: no window seen: stopped"; exit 1
