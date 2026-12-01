#!/bin/sh
# server.sh up [demo|mail|mail-refuse] | down: a Dingen server of your own on
# port 8183 with a fresh data directory in the work directory; `up` also makes
# the test account (test@example.com). `mail` gives it outgoing mail through
# a local sink on port 2526 that delivers nothing (smtp-sink.py: the mails are
# files in $DINGEN_SCREEN_DIR/mail); `mail-refuse` a sink that refuses every
# mail. Only the processes started here are stopped.
. "$(dirname "$0")/lib.sh"
case "${1:-}" in
up)
  ss -ltn | grep -q ":$PORT " && { echo "REFUSED: port $PORT is in use"; exit 1; }
  DATA="$DIR/server-$(date +%s)"; mkdir -p "$DATA"
  DEMO=; [ "${2:-}" = demo ] && DEMO=1
  SMTP_HOST=; SMTP_PORT=; SMTP_FROM=
  case "${2:-}" in
  mail|mail-refuse)
    ss -ltn | grep -q ":2526 " && { echo "REFUSED: port 2526 is in use"; exit 1; }
    REFUSE=; [ "$2" = mail-refuse ] && REFUSE=refuse
    python3 -I "$HERE/smtp-sink.py" 2526 "$DIR/mail" $REFUSE >> "$DIR/smtp.log" 2>&1 &
    echo $! > "$DIR/smtp.pid"
    SMTP_HOST=127.0.0.1; SMTP_PORT=2526; SMTP_FROM="Dingen test <dingen@example.com>"
    sleep 0.5
    ;;
  esac
  (cd "$SERVER_REPO/apps/server" && PORT=$PORT DATA_DIR="$DATA" DINGEN_DEMO=$DEMO \
    SMTP_HOST=$SMTP_HOST SMTP_PORT=$SMTP_PORT SMTP_FROM="$SMTP_FROM" \
    exec node dist/index.js >> "$DIR/server.log" 2>&1) &
  echo $! > "$DIR/server.pid"
  for i in $(seq 1 40); do curl -sf "localhost:$PORT/api/health" >/dev/null && break; sleep 0.25; done
  [ -z "$DEMO" ] && curl -s -X POST "localhost:$PORT/api/auth/register" -H 'content-type: application/json' \
    -d '{"email":"test@example.com","password":"correct horse battery"}' >/dev/null
  echo "server on $PORT, data in $DATA"
  ;;
down)
  P=$(cat "$DIR/server.pid" 2>/dev/null)
  if [ -n "$P" ] && ps -o args= -p "$P" | grep -q "node dist/index.js"; then
    kill "$P"
    # Gone before the next `up` looks at the port.
    for _ in $(seq 1 40); do kill -0 "$P" 2>/dev/null || break; sleep 0.25; done
    echo "server stopped"
  fi
  rm -f "$DIR/server.pid"
  P=$(cat "$DIR/smtp.pid" 2>/dev/null)
  if [ -n "$P" ] && ps -o args= -p "$P" | grep -q "smtp-sink.py"; then
    kill "$P"
    for _ in $(seq 1 40); do kill -0 "$P" 2>/dev/null || break; sleep 0.25; done
    echo "mail sink stopped"
  fi
  rm -f "$DIR/smtp.pid"
  ;;
*) echo "usage: server.sh up [demo|mail|mail-refuse] | down"; exit 2 ;;
esac
