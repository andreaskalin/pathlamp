# Milestone 2 — Web shell integration

Goal: pathlamp as an app inside the owner's separate web shell
project, so that a markdown file or a piece of code surfaced by
another app in that shell opens directly in pathlamp instead of a
plain text view.

Phase: 10
Depends on: web/milestone-1.

Demo: open a markdown file from another web shell app through an
intent; it opens in the pathlamp app.

⚠️ Depends on the web shell project's runtime API
(`/home/andreas/devel/web-shell`), which is planned in its own
repository. Andreas says when it is ready.

## Design notes (apply to all stories)

* Web shell apps must also run standalone, with a local runtime shim.
  The web client from milestone 1 already is that standalone form —
  this milestone adapts it to also run under the real runtime, it
  does not build a second UI.
* The web shell's product language is Swedish and its stack is
  TypeScript. pathlamp's own UI text stays English, per this
  project's language rule; only the thin integration layer in the web
  shell's own repository speaks the shell's conventions. This
  milestone defines what pathlamp must offer that integration layer —
  it does not itself contain TypeScript code, since pathlamp owns no
  crate in that stack.

* **Adjust before starting**: the stories say that the runtime contract
  is not defined. It is planned now; "The host it may have to fit" in the
  track's [README](README.md) says where they no longer fit it.

## Stories

* [ ] [Running under the web shell runtime](milestone-2-web-shell/runtime-shim.md) — 5 pts
* [ ] [File intents](milestone-2-web-shell/intents.md) — 5 pts
* [ ] [Packaging for the web shell](milestone-2-web-shell/web-packaging.md) — 3 pts

Total: 13 pts
