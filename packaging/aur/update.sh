#!/bin/sh
# Points the AUR package at a release: sets the version, takes the SHA-256
# from the release's .sha256 file and writes .SRCINFO again.
# Usage: packaging/aur/update.sh 1.0.0-beta.5
# Needs curl and makepkg (Arch). Changes only files in packaging/aur/dingen-bin.
set -eu
version="${1:?usage: update.sh <version, such as 1.0.0-beta.5>}"
dir="$(cd "$(dirname "$0")" && pwd)/dingen-bin"
name="dingen-$version-x86_64-linux.tar.gz"
url="https://github.com/KleijnICT/dingen-app-linux/releases/download/v$version/$name.sha256"
sum=$(curl -fsSL "$url" | awk '{print $1}')
case "$sum" in
  [0-9a-f][0-9a-f][0-9a-f][0-9a-f]*) ;;
  *) echo "No checksum at $url: is v$version released?" >&2; exit 1 ;;
esac
cd "$dir"
sed -i -e "s/^_relver=.*/_relver=$version/" \
       -e "s/^pkgrel=.*/pkgrel=1/" \
       -e "s/^sha256sums=.*/sha256sums=('$sum')/" PKGBUILD
makepkg --printsrcinfo > .SRCINFO
echo "dingen-bin is now $version ($sum). Check it with makepkg in a scratch copy, then publish (README.md)."
