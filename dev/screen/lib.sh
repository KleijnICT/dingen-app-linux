# Shared by the screen-test scripts. Source it; never run it.
# DINGEN_SCREEN_DIR: a work directory of your own (server data, XDG dirs,
# screenshots, logs). It is required, so nothing lands in a real home.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)
: "${DINGEN_SCREEN_DIR:?set DINGEN_SCREEN_DIR to a work directory of your own}"
DIR=$DINGEN_SCREEN_DIR
mkdir -p "$DIR"
MONITOR=DINGENTEST
# Test runs are their own application (debug builds read DINGEN_APP_ID), so
# they never reach an installed Dingen and the window rule matches only them.
TEST_APP_ID=io.github.kleijnict.Dingen.Test
PORT=8183
SERVER_REPO=${DINGEN_SERVER_REPO:-$HOME/Projects/dingen-app}
json() { python3 -I -c "import json,sys; d=json.load(sys.stdin); $1"; }
monitor_up() { hyprctl monitors -j | json "print(any(m['name']=='$MONITOR' for m in d))" | grep -q True; }
test_workspace() { hyprctl monitors -j | json "print(next((m['activeWorkspace']['id'] for m in d if m['name']=='$MONITOR'), ''))"; }
