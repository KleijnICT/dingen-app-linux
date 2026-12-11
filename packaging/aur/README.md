# The AUR package `dingen-bin`

`dingen-bin/PKGBUILD` installs Dingen for Linux from the release archive on
GitHub (x86_64): the program in `/usr/bin`, the desktop entry, the icons (512×512 PNG,
scalable and symbolic SVG), the AppStream file, the licence and the README. It builds nothing. `.SRCINFO` is
generated from it.

Until a version is released, the checksum in `PKGBUILD` is a placeholder
(`set-by-update.sh-after-the-release`) and makepkg refuses it; that keeps an
unreleased version from being published by accident.

## Publishing it the first time (Martien, with your own AUR account)

1. Make an account on <https://aur.archlinux.org/register> and add an SSH
   public key under *My Account* → *SSH Public Key*. A key just for the AUR:
   `ssh-keygen -t ed25519 -f ~/.ssh/aur -C aur`, then paste `~/.ssh/aur.pub`.
2. Tell SSH to use it, in `~/.ssh/config`:
   ```
   Host aur.archlinux.org
     IdentityFile ~/.ssh/aur
     User aur
   ```
3. Wait until the release `v1.0.0-beta.5` is on GitHub (the release run on
   `main` made it), then, in this repository on `develop`:
   ```sh
   packaging/aur/update.sh 1.0.0-beta.5
   git diff packaging/aur          # the version and the checksum only
   ```
4. Check that it builds, in a scratch folder (this downloads the archive and
   checks its checksum; it does not install anything):
   ```sh
   tmp=$(mktemp -d) && cp packaging/aur/dingen-bin/PKGBUILD "$tmp" && (cd "$tmp" && makepkg -f)
   ```
   If you like, install that package once to try it:
   `sudo pacman -U "$tmp"/dingen-bin-*.pkg.tar.zst` (remove it again with
   `sudo pacman -R dingen-bin`).
5. Put your contact in the first line of `PKGBUILD`, as the AUR does it
   (an address made harder to harvest is usual):
   `# Maintainer: Martien de Kleijn <name at example dot org>`.
6. Clone the (still empty) AUR repository, which creates the package, and
   push the two files:
   ```sh
   git clone ssh://aur@aur.archlinux.org/dingen-bin.git ~/aur/dingen-bin
   cp packaging/aur/dingen-bin/PKGBUILD packaging/aur/dingen-bin/.SRCINFO ~/aur/dingen-bin/
   cd ~/aur/dingen-bin
   git add PKGBUILD .SRCINFO
   git commit -m "dingen-bin 1.0.0beta.5-1"
   git push
   ```
   The package is then at <https://aur.archlinux.org/packages/dingen-bin>.
7. Commit the updated `packaging/aur` (and your Maintainer line) on
   `develop` here, so the next update starts from it.

## Every later release

After the release run for version `X` is green:

```sh
packaging/aur/update.sh X
tmp=$(mktemp -d) && cp packaging/aur/dingen-bin/PKGBUILD "$tmp" && (cd "$tmp" && makepkg -f)
cp packaging/aur/dingen-bin/PKGBUILD packaging/aur/dingen-bin/.SRCINFO ~/aur/dingen-bin/
cd ~/aur/dingen-bin && git commit -am "dingen-bin X-1" && git push
```

and commit `packaging/aur` here. A fix to the package alone (same version)
raises `pkgrel` in `PKGBUILD` by hand, then `makepkg --printsrcinfo > .SRCINFO`.

## Notes

- `pkgver` is the version without its `-` (`1.0.0-beta.5` → `1.0.0beta.5`):
  pacman sorts that before `1.0.0`, so the final version is an update.
- `depends` are the libraries the program links (`readelf -d`) and
  `libsecret` for `secret-tool`, which keeps the session in the keyring.
- `namcap PKGBUILD` and `namcap dingen-bin-*.pkg.tar.zst` (package `namcap`)
  check the package for common mistakes.
