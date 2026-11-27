#!/bin/sh
# testenv.sh up|down: the headless test monitor and the window rule.
# up: creates DINGENTEST, gives the focus straight back to the owner's
#     monitor, and refuses unless the test workspace is >= 20 and empty.
# down: removes the rule and the monitor (safe to run more than once).
. "$(dirname "$0")/lib.sh"
case "${1:-}" in
up)
  monitor_up && { echo "REFUSED: $MONITOR exists already"; exit 1; }
  OWN=$(hyprctl monitors -j | json "print(next(m['name'] for m in d if m['focused']))")
  echo "$OWN" > "$DIR/owner-monitor"
  hyprctl output create headless "$MONITOR" >/dev/null
  hyprctl dispatch focusmonitor "$OWN" >/dev/null
  hyprctl eval "hl.monitor({ output = \"$MONITOR\", mode = \"1920x1080\", position = \"auto\", scale = 1 })" >/dev/null
  hyprctl dispatch focusmonitor "$OWN" >/dev/null
  sleep 1
  hyprctl dispatch focusmonitor "$OWN" >/dev/null
  WS=$(test_workspace)
  N=$(hyprctl clients -j | json "print(sum(1 for c in d if str(c['workspace']['id'])=='$WS'))")
  if [ -z "$WS" ] || [ "$WS" -lt 20 ] || [ "$N" != 0 ]; then
    echo "REFUSED: test workspace '$WS' has $N windows"; "$0" down; exit 1
  fi
  hyprctl eval "hl.window_rule({ name = \"dingen-test\", enabled = true, match = { class = \"$TEST_APP_ID\" }, workspace = \"$WS silent\" })" >/dev/null
  echo "test workspace $WS on $MONITOR; the owner stays on $OWN"
  ;;
down)
  hyprctl eval "hl.window_rule({ name = \"dingen-test\", enabled = false, match = { class = \"$TEST_APP_ID\" }, workspace = \"20 silent\" })" >/dev/null 2>&1
  monitor_up && hyprctl output remove "$MONITOR" >/dev/null
  OWN=$(cat "$DIR/owner-monitor" 2>/dev/null)
  [ -n "$OWN" ] && hyprctl dispatch focusmonitor "$OWN" >/dev/null
  echo "test monitor and rule removed"
  ;;
*) echo "usage: testenv.sh up|down"; exit 2 ;;
esac
