#!/bin/sh
# S15 and S16 in the running app (headless, plain test server):
# - the app ends right after each phase of a link is written and starts
#   again: signed-in goes back to stand-alone, importing sends again (once,
#   no doubles), switching goes on;
# - the server stops before the import: stand-alone, with the task.
# dev/standalone-link-tests.sh <work dir>
set -u
work=${1:?work dir}
cd "$(dirname "$0")/.."
show() { grep -E "^dev: (print|labels|link) |panicked" "$1" || true; }
for phase in signed-in importing switching; do
  echo "== app ends in $phase, then starts again"
  DINGEN_LINK_STOP=$phase DINGEN_THEN=dev/screen/runs/standalone-link-restart.txt \
    dev/headless.sh dev/screen/runs/standalone-link.txt "$work/$phase" plain >/dev/null 2>&1
  show "$work/$phase/app.log"
  echo "-- second start"
  show "$work/$phase/app2.log"
  ls "$work/$phase/home-light/data/dingen" | sed 's/^/   file: /'
done
echo "== the server stops before the import"
DINGEN_LINK_PAUSE_MS=3000 DINGEN_BESIDE=dev/screen/stop-server-beside.sh \
  dev/headless.sh dev/screen/runs/standalone-link-server-gone.txt "$work/gone" plain >/dev/null 2>&1
cat "$work/gone/beside.log"
show "$work/gone/app.log"
ls "$work/gone/home-light/data/dingen" | sed 's/^/   file: /'
echo "== the import reached the server, the link ended; linked again: no question"
DINGEN_LINK_STOP=importing DINGEN_BESIDE=dev/screen/forget-link-beside.sh \
  DINGEN_THEN=dev/screen/runs/standalone-link-again.txt \
  dev/headless.sh dev/screen/runs/standalone-link.txt "$work/again" plain >/dev/null 2>&1
cat "$work/again/beside.log"
show "$work/again/app.log"
echo "-- second start"
grep -E "^dev: (print|labels|asked) |panicked" "$work/again/app2.log" || true
