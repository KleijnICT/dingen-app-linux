#!/bin/sh
# Builds Dingen and installs it for this user: the program in ~/.local/bin and
# an entry in the app launcher. Run it again to update; scripts/install.sh
# --remove takes it away.
set -eu
cd "$(dirname "$0")/.."
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
id=io.github.kleijnict.Dingen

if [ "${1:-}" = "--remove" ]; then
  rm -f "$bin/dingen" "$share/applications/$id.desktop" "$share/icons/hicolor/512x512/apps/$id.png" "$share/metainfo/$id.metainfo.xml"
  echo "Dingen is removed. Your data in $share/dingen is kept."
  exit 0
fi

cargo build --release
install -Dm755 target/release/dingen "$bin/dingen"
install -Dm644 "data/$id.desktop" "$share/applications/$id.desktop"
install -Dm644 "data/$id.png" "$share/icons/hicolor/512x512/apps/$id.png"
install -Dm644 "data/$id.metainfo.xml" "$share/metainfo/$id.metainfo.xml"
# dingen://task/<id> links open the task in the app.
update-desktop-database "$share/applications" 2>/dev/null || true
echo "Dingen is installed. Start it from the app launcher, or run: dingen"
