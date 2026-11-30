# Security

## Reporting a problem

Please report a security problem privately, not in a public issue: open a
[security advisory](https://github.com/KleijnICT/dingen-app-linux/security/advisories/new)
on this repository (GitHub → Security → Report a vulnerability). Say what
the problem is, how to see it, and which version (`dingen --version`) it
affects. You get an answer as soon as possible; a fix goes into a new
release and the advisory is published with it, with your name if you like.

A problem in the Dingen server or the web app belongs in the
[dingen-app](https://github.com/KleijnICT/dingen-app/security/advisories/new)
repository, in the same way.

## Supported versions

Only the latest release gets fixes.

## What the app does with your data

- Your session token is kept in the system keyring (Secret Service, through
  `secret-tool`), never in a file.
- Your tasks are kept in a local copy in `~/.local/share/dingen` and sent
  only to the Dingen server you sign in to, over the address you give
  (use `https://`).
- The app talks to no other service.
