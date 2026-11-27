#!/bin/sh
# server.sh up [demo] | down: a Dingen server of your own on port 8183 with
# a fresh data directory in the work directory; `up` also makes the test
# account (test@example.com). Only the process started here is stopped.
. "$(dirname "$0")/lib.sh"
case "${1:-}" in
up)
  ss -ltn | grep -q ":$PORT " && { echo "REFUSED: port $PORT is in use"; exit 1; }
  DATA="$DIR/server-$(date +%s)"; mkdir -p "$DATA"
  DEMO=; [ "${2:-}" = demo ] && DEMO=1
  (cd "$SERVER_REPO/apps/server" && PORT=$PORT DATA_DIR="$DATA" DINGEN_DEMO=$DEMO exec node dist/index.js >> "$DIR/server.log" 2>&1) &
  echo $! > "$DIR/server.pid"
  for i in $(seq 1 40); do curl -sf "localhost:$PORT/api/health" >/dev/null && break; sleep 0.25; done
  [ -z "$DEMO" ] && curl -s -X POST "localhost:$PORT/api/auth/register" -H 'content-type: application/json' \
    -d '{"email":"test@example.com","password":"correct horse battery"}' >/dev/null
  echo "server on $PORT, data in $DATA"
  ;;
down)
  P=$(cat "$DIR/server.pid" 2>/dev/null)
  if [ -n "$P" ] && ps -o args= -p "$P" | grep -q "node dist/index.js"; then kill "$P"; echo "server stopped"; fi
  rm -f "$DIR/server.pid"
  ;;
*) echo "usage: server.sh up [demo] | down"; exit 2 ;;
esac
