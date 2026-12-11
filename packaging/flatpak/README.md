# Flathub: research note (not pursued for 1.0)

**Decision (Martien, 2 December 2026): Flathub is dropped for 1.0.** The
Linux channels for 1.0 are the GitHub releases (archive with `install.sh`)
and the AUR (`dingen-bin`, `packaging/aur`). This note keeps what was found,
so the question can be picked up again later. There is no manifest here and
no sandbox (portal) work was done, on purpose.

Everything below was read on 2 December 2026; check the pages again before
relying on it.

## 1. Flathub's generative AI policy

Source: <https://docs.flathub.org/docs/for-app-authors/requirements>,
section "Generative AI policy" (under "Inclusion policy").

- "Flathub manifests must not contain AI-generated or AI-assisted content."
  Disclosure does not make such a manifest acceptable.
- AI tools or agents must not open or automate Flathub submission pull
  requests, or generate their commit messages, descriptions, review comments
  or replies; submitters must not ask for AI-agent reviews.
- AI-generated code, documentation, packaging or other material in the
  application must be disclosed in the submission (which parts, roughly how
  much). Reviewers judge it at their discretion and may reject it.
- Undisclosed or misrepresented material can lead to rejection; repeated
  violations to a permanent ban.
- Requests for linter exceptions must not be handled with an LLM either
  (<https://docs.flathub.org/docs/for-app-authors/linter>).
- AI used only for research, discussion or debugging needs no disclosure
  when nothing generated ends up in the app or its packaging.

What it means for Dingen: this app and its shared core (`dingen-core`) are
largely written by AI agents. A manifest would have to be written by a
person, the submission would have to disclose the AI-written code, metadata
(AppStream, desktop entry) and documentation, and acceptance is then up to
the reviewers.

## 2. The app id

Source: <https://docs.flathub.org/docs/for-app-authors/requirements>,
section "Code hosting"; verification:
<https://docs.flathub.org/docs/for-app-authors/verification>.

(Since 3 Dec 2026 the app id is `app.dingen.client`, under the domain
dingen.app that Martien owns, so the problem below no longer applies:
Flathub would verify the domain instead. The note is kept as it was found.)

For an `io.github.` id Flathub derives the repository URL from the id,
taking the last component as it is. `io.github.kleijnict.Dingen` therefore
means `https://github.com/kleijnict/Dingen`, which does not exist (the app is
`KleijnICT/dingen-app-linux`). The linter reports `appid-url-not-reachable`;
an exception is only possible after a manual check.

The id is used everywhere in this app: the D-Bus name, the desktop entry, the
icon, the AppStream id, the autostart entry and the keyring entry. The ways
out that were noted:

- rename or move the repository to `KleijnICT/Dingen` (the id stays, no
  migration for users);
- a domain id such as `app.dingen.Dingen`, verified through dingen.app (the
  id changes everywhere: existing installations need a migration, and the
  session in the keyring is stored under the old name);
- ask for an exception for the current id.

Verification of an `io.github.` id is by the GitHub account that owns the
repository, or an admin of the organization (`KleijnICT`).

## 3. Only stable software

Source: <https://docs.flathub.org/docs/for-app-authors/requirements>,
section "Stable releases".

- "The Flathub stable repository is dedicated to hosting only stable
  software."
- "New application submissions will not be accepted directly into the
  Flathub beta repository."; the beta repository is for apps already
  accepted.

So a submission could only be made at 1.0.0, not with a release candidate or
a beta.

## Other requirements that were read

From the same requirements page and the submission and linter pages
(<https://docs.flathub.org/docs/for-app-authors/submission>,
<https://docs.flathub.org/docs/for-app-authors/linter>):

- Built entirely from source; no network during the build, so the cargo
  dependencies (including `dingen-core` from its git tag) must be listed as
  sources, with the generated list in the submission. Tools:
  <https://github.com/flatpak/flatpak-builder-tools> (`cargo`).
- Runtimes must be on Flathub and the latest version at submission.
- Static permissions kept to an absolute minimum; portals wherever one
  exists. Never granted, among others: arbitrary session or system bus
  access, an absolute home path, `x11` without `--share=ipc`. Granted only
  with an explanation: full access to `xdg-config` or home config/cache. The
  Secret Service is reached as `--talk-name=org.freedesktop.secrets`.
- A MetaInfo file that passes validation (`data/app.dingen.client.metainfo.xml`
  is valid per `appstreamcli`, checked in CI), with a default screenshot,
  releases, a developer, a content rating and a launchable; a desktop entry
  and an icon of at least 256×256 (this app has a 512×512 PNG and a
  scalable SVG).
- Submission: fork <https://github.com/flathub/flathub> with all branches,
  branch from `new-pr`, a pull request "Add <app id>" against `new-pr`
  (not `master`), then `bot, build` once review comments are resolved.
- Lint locally with
  `flatpak run --command=flatpak-builder-lint org.flatpak.Builder manifest <manifest>`
  and `… repo repo` after a build.

## What would be needed to work in the sandbox

Not done; noted for later. The app now uses, outside a sandbox: `secret-tool`
(a program) for the keyring, an autostart file it writes in
`~/.config/autostart`, notifications through GApplication, GTK's file
dialogs (portal-aware), opening links through GTK, `dingen://` links through
its desktop entry, libcanberra for the completion sound, and Omarchy's theme
state (`~/.local/state/omarchy/current/theme/colors.toml`, `omarchy-theme-color`,
`~/.local/state/omarchy/notifications/quiet.json`, `~/.config/omarchy/language`).
In a Flatpak the keyring would need libsecret instead of `secret-tool`,
autostart the Background portal, and the Omarchy theme either a narrow
read-only filesystem permission or a fallback to Dingen's own palette. The
machine used here had no `flatpak` or `flatpak-builder`, so nothing was built.
