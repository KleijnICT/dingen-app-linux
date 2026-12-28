#!/bin/sh
# S3, a reminder that goes off without a server (spec/standalone.md §12.5):
# a local profile, a task in Today with a reminder at the next minute, and
# the app's own check sends it (logged, not shown: DINGEN_NOTIFY_LOG).
# dev/standalone-reminder.sh <work dir>  (headless, the debug build)
set -eu
work=${1:?work dir}
repo=$(cd "$(dirname "$0")/.." && pwd)
# Start just after a minute begins, so the reminder (the next minute)
# comes due well within the run's two minutes.
while [ "$(date +%S | sed 's/^0//')" -gt 2 ]; do sleep 1; done
at=$(date -d '+1 minute' +%H:%M)
mkdir -p "$work"
run="$work/reminder-run.txt"
cat >"$run" <<RUN
resize:1280x900
wait:1500
click:#signin:local
wait:2500
answer:ok
click:Today
wait:800
action:win.new-task
wait:800
fill:#edit:title=Reminder without a server
blur
wait:400
click:#field:when
wait:600
click:#when:Today
wait:800
click:#add:time
wait:800
fill:#edit:reminder-time=$at
enter:#edit:reminder-time
wait:800
windowshot:reminder-set
action:win.close-panel
wait:75000
quit
RUN
DINGEN_NOTIFY_LOG=1 "$repo/dev/headless.sh" "$run" "$work/app" plain
if grep -q "^notify: reminder-.* | Reminder without a server | Reminder · $at" "$work/app/app.log"; then
  grep "^notify: reminder-" "$work/app/app.log"
  echo "OK: the reminder for $at went off"
else
  echo "FAIL: no reminder for $at" >&2
  grep "^notify:" "$work/app/app.log" >&2 || true
  exit 1
fi
