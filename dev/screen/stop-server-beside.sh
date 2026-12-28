# Beside a link run (DINGEN_BESIDE, with DINGEN_LINK_PAUSE_MS): stops the
# test server once the link pauses before its import (S16). WORK is set.
for _ in $(seq 1 400); do
  grep -q "^dev: link pauses" "$WORK/app.log" 2>/dev/null && break
  sleep 0.25
done
kill "$(cat "$WORK/server.pid")" && echo "server stopped"
