#!/bin/bash
# The restart after an update (src/update.rs, src/ui/restart.rs), headless:
# Dingen runs from a copy in <work>/bin; while it runs a new program is
# installed there (dev/screen/update-beside.sh). The new program is a script
# that notes its start (arguments and process id) in <work>/successor.log
# and then runs the debug build with the run file for after the restart.
#
#   dev/update-test.sh <work dir> window|background
#
# window: the banner shows, Restart saves the title typed in the panel and
# starts the new program with its window. background: the window is closed
# (Dingen keeps running), and the restart happens by itself, --background.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
work=$(realpath -m "$1"); case=${2:-window}
[ -x "$repo/target/debug/dingen" ] || { echo "build first: cargo build -j2"; exit 1; }
rm -rf "$work"; mkdir -p "$work/bin" "$work/new" "$work/real"
cp "$repo/target/debug/dingen" "$work/bin/dingen"
cp "$repo/target/debug/dingen" "$work/real/dingen"
cat > "$work/new/dingen" <<SCRIPT
#!/bin/sh
[ "\${1:-}" = --version ] && exec "$work/real/dingen" --version
echo "\$\$ \$*" >> "$work/successor.log"
echo \$\$ > "$work/successor.pid"
DINGEN_DO="\$(cat "$repo/dev/screen/runs/update-after-$case.txt")" exec "$work/real/dingen" "\$@"
SCRIPT
chmod 755 "$work/new/dingen"
DINGEN_UPDATE_SECS=2 DINGEN_PROGRAM="$work/bin/dingen" DINGEN_BESIDE="$repo/dev/screen/update-beside.sh" \
  "$repo/dev/headless.sh" "$repo/dev/screen/runs/update-$case.txt" "$work"
echo "--- successor.log"; cat "$work/successor.log" 2>/dev/null || echo "(no restart)"
