# Milestone 1 — Web client

Goal: read and navigate a pathlamp session in a browser, reached over
an ssh port forward, secured from the first story rather than
patched afterwards, and sharing history and position with the
terminal client of the same session.

Phase: 8
Depends on: core/milestone-2, nav/milestone-3, search/milestone-1.

Demo: `pathlamp-web --session demo` prints a one-time URL; open it
through `ssh -L`; follow links, go back, search; the terminal client
of the same session follows along.

⚠️ This milestone touches security-sensitive design (the socket, the
token exchange, sanitising markdown-embedded HTML) and is treated
under the execution guide's escalation policy from the first story,
not only for the `web-security` story.

## Design notes (apply to all stories)

* Security, from research section A3
  (`docs/research/web-and-navigator-ux.md`): bind to `127.0.0.1`
  only; a random token per launch in a one-time URL, exchanged for an
  `HttpOnly`, `SameSite=Strict` cookie and then removed from the URL;
  validate the `Host` header against an allow-list and check the
  `Origin` header on the WebSocket upgrade; never put a token in a
  WebSocket URL; raw HTML embedded in markdown is sanitised and a
  strict content security policy is set; file access is confined to
  the project root with symbolic links resolved before the check.
* The wide-table cascade from `docs/architecture.md` does not apply
  here: an HTML `<table>` with horizontal overflow is enough, since
  the browser already gives real tables for free.
* Key handling reads the same key map data the terminal uses, through
  the existing `keys.effective` command — this track does not
  maintain a second keymap.
* `pathlamp-web` is a separate binary/crate; the core gains no new
  dependency and still never listens on TCP.

* **Adjust before starting** to "The host it must fit" in the track's
  [README](README.md): the client is a module mounted into an element,
  and the standalone page wraps it.

## Stories

* [ ] [Web server as a client](milestone-1-web-client/web-server.md) — 5 pts
* [ ] [Security](milestone-1-web-client/web-security.md) — 5 pts
* [ ] [Rendering to HTML](milestone-1-web-client/html-rendering.md) — 8 pts
* [ ] [Keyboard navigation](milestone-1-web-client/web-keys.md) — 5 pts
* [ ] [Panes](milestone-1-web-client/web-panes.md) — 3 pts
* [ ] [Sharing a session with the terminal](milestone-1-web-client/shared-session.md) — 3 pts

Total: 29 pts
