#!/bin/sh
# Packs a release build into dist/dingen-<version>-<arch>-linux.tar.gz with
# its .sha256 (<arch>: this machine's, x86_64 or aarch64; it is built here,
# never cross-compiled): the program, the desktop entry, the icons, install.sh, the
# README, the CHANGELOG and the licence. Run after cargo build --release.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m)
case "$arch" in
  x86_64|aarch64) ;;
  *) echo "package.sh: no archive for $arch" >&2; exit 1 ;;
esac
name="dingen-$version-$arch-linux"
id=app.dingen.client
rm -rf "dist/$name" "dist/$name.tar.gz" "dist/$name.tar.gz.sha256"
mkdir -p "dist/$name"
install -m755 target/release/dingen "dist/$name/dingen"
strip "dist/$name/dingen" 2>/dev/null || true
install -m644 "data/$id.desktop" "data/$id.png" "data/$id.svg" "data/$id-symbolic.svg" "data/$id.metainfo.xml" README.md CHANGELOG.md LICENSE "dist/$name/"
# install.sh knows the processor it is for.
sed "s/^built_for=.*/built_for=$arch/" scripts/install-release.sh > "dist/$name/install.sh"
chmod 755 "dist/$name/install.sh"
tar -C dist -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "dist/$name.tar.gz"
