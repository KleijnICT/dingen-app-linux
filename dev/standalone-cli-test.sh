#!/bin/sh
# The command line without a server (spec/standalone.md §8), in a home of
# its own with the stand-in keyring (never the real one):
#  1. `dingen add` with no profile makes a local profile and writes the task;
#  2. `today`, `complete` and `add` then work on it, never offline, nothing pushed;
#  3. a server's session without its token stays signed out: nothing is
#     made local, the session file and the keyring stay as they were.
# Usage: dev/standalone-cli-test.sh <work dir>
set -eu
work=${1:?work dir}
bin=$(pwd)/target/debug/dingen
rm -rf "$work"; mkdir -p "$work"
run() {
  HOME="$work/home" XDG_CONFIG_HOME="$work/home/config" XDG_DATA_HOME="$work/home/data" \
  XDG_STATE_HOME="$work/home/state" XDG_CACHE_HOME="$work/home/cache" \
  PATH="$(pwd)/dev/screen/bin:$PATH" SECRET_STORE="$work/secrets" \
  DINGEN_APP_ID=app.dingen.client.test "$bin" "$@"
}
fail() { echo "FAIL: $*"; exit 1; }

echo "--- 1. add without a profile"
out=$(run add "Buy oat milk" --when today) || fail "add exited $?"
echo "$out"
echo "$out" | grep -q '"ok":true' || fail "add not ok"
echo "$out" | grep -q '"pushed":null' || fail "a local add says it pushed"
grep -q '"local":true' "$work/home/config/dingen/session.json" || fail "no local session"
ls "$work/home/data/dingen/" | grep -q '^local-.*\.db$' || fail "no local replica"
[ ! -e "$work/secrets" ] || fail "the keyring was asked"

echo "--- 2. today, complete, add again"
today=$(run today --json) || fail "today exited $?"
echo "$today" | grep -q '"offline":false' || fail "local is offline"
echo "$today" | grep -q '"local":true' || fail "today does not say local"
echo "$today" | grep -q 'Buy oat milk' || fail "the task is not in Today"
id=$(echo "$out" | sed 's/.*"id":"\([^"]*\)".*/\1/')
done_=$(run complete "$id") || fail "complete exited $?"
echo "$done_" | grep -q '"pushed":null' || fail "a local complete says it pushed"
run add "Second" > /dev/null || fail "second add"
[ "$(ls "$work/home/data/dingen/" | grep -c '^local-.*\.db$')" = 1 ] || fail "a second profile was made"
[ ! -e "$work/secrets" ] || fail "the keyring was asked"

echo "--- 3. a server's session without a token stays signed out"
rm -rf "$work/home"; mkdir -p "$work/home/config/dingen"
session='{"email":"me@example.org","server":"http://localhost:1","userId":"01M83XJ8801W82E44THBXM8WSS"}'
printf '%s' "$session" > "$work/home/config/dingen/session.json"
code=0; out=$(run add "Not here") || code=$?
echo "$out (exit $code)"
[ "$code" = 3 ] || fail "expected exit 3 (signed out), got $code"
[ "$(cat "$work/home/config/dingen/session.json")" = "$session" ] || fail "the session file changed"
! ls "$work/home/data/dingen/" 2>/dev/null | grep -q '^local-' || fail "a local profile was made"
[ ! -s "$work/secrets" ] || fail "something was stored in the keyring"
echo "OK"
