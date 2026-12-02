# Store material

Texts and screenshots for app stores and package pages (the AUR, GitHub,
the website; Flathub is not pursued for 1.0, see `packaging/flatpak/README.md`). The AppStream file `data/io.github.kleijnict.Dingen.metainfo.xml`
uses the same texts.

| File | What |
| --- | --- |
| `description.en.md`, `description.nl.md` | Short description (at most 80 characters) and long description |
| `screenshots/today-*.png`, `screenshots/project-*.png` | English, 1280×800, light and dark, signed in to the demo account Sam Rivera of a local demo server |

`dev/screenshots.sh` makes them again (into a work directory; copy the ones
you want here). It runs the debug build without network, on a Broadway
display of its own, against a Dingen demo server it starts itself, and has
GTK draw the window (`windowshot:`); nothing of the desktop is involved. The
sign-in screen it also saves shows the demo accounts of the demo server, so
it is not part of the store set.
