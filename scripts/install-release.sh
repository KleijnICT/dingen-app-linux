#!/bin/sh
# Installs Dingen from a release archive for this user: the program in
# ~/.local/bin and an entry in the app launcher. Run it from the unpacked
# archive (it is install.sh there); run a newer archive's to update.
# ./install.sh --remove takes it away; your data stays.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
id=app.dingen.client
# The processor the archive is for (scripts/package.sh fills it in).
built_for=
# The id before 1.0.0-rc.1: its launcher entry, icon and metainfo go.
old=io.github.kleijnict.Dingen
remove_old() {
  rm -f "$share/applications/$old.desktop" "$share/icons/hicolor/512x512/apps/$old.png" "$share/metainfo/$old.metainfo.xml"
}

if [ "${1:-}" = "--remove" ]; then
  remove_old
  rm -f "$bin/dingen" "$share/applications/$id.desktop" "$share/icons/hicolor/512x512/apps/$id.png" "$share/metainfo/$id.metainfo.xml"
  rm -f "$share/icons/hicolor/scalable/apps/$id.svg" "$share/icons/hicolor/symbolic/apps/$id-symbolic.svg"
  echo "Dingen is removed. Your data in $share/dingen is kept."
  exit 0
fi

machine=$(uname -m)
if [ -n "$built_for" ] && [ "$built_for" != "$machine" ]; then
  echo "This archive is for $built_for, but this computer is $machine." >&2
  echo "Download dingen-<version>-$machine-linux.tar.gz instead." >&2
  exit 1
fi

install -Dm755 "$here/dingen" "$bin/dingen"
install -Dm644 "$here/$id.desktop" "$share/applications/$id.desktop"
install -Dm644 "$here/$id.png" "$share/icons/hicolor/512x512/apps/$id.png"
install -Dm644 "$here/$id.svg" "$share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "$here/$id-symbolic.svg" "$share/icons/hicolor/symbolic/apps/$id-symbolic.svg"
install -Dm644 "$here/$id.metainfo.xml" "$share/metainfo/$id.metainfo.xml"
remove_old
# dingen://task/<id> links open the task in the app.
update-desktop-database "$share/applications" 2>/dev/null || true
case ":$PATH:" in
  *":$bin:"*) ;;
  *) echo "Note: $bin is not on your PATH; the app launcher finds Dingen anyway." ;;
esac
echo "$("$bin/dingen" --version) is installed. Start it from the app launcher, or run: dingen"
# A Dingen of this user that still runs is the old version: from 1.0.0 it
# sees the new one and restarts itself; this script stops nothing.
if command -v pgrep >/dev/null 2>&1 && pgrep -u "$(id -u)" -x dingen >/dev/null 2>&1; then
  echo "Dingen is still running the old version: it restarts itself, or quit it (Ctrl+Q) and start it again."
fi
