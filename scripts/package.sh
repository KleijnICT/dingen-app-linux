#!/bin/sh
# Packs a release build into dist/dingen-<version>-x86_64-linux.tar.gz with
# its .sha256: the program, the desktop entry, the icon, install.sh, the
# README, the CHANGELOG and the licence. Run after cargo build --release.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name="dingen-$version-x86_64-linux"
id=io.github.kleijnict.Dingen
rm -rf "dist/$name" "dist/$name.tar.gz" "dist/$name.tar.gz.sha256"
mkdir -p "dist/$name"
install -m755 target/release/dingen "dist/$name/dingen"
strip "dist/$name/dingen" 2>/dev/null || true
install -m644 "data/$id.desktop" "data/$id.png" "data/$id.metainfo.xml" README.md CHANGELOG.md LICENSE "dist/$name/"
install -m755 scripts/install-release.sh "dist/$name/install.sh"
tar -C dist -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "dist/$name.tar.gz"
