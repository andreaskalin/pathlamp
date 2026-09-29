# Web track

An optional web interface: the same core, read and navigated from a
browser instead of a terminal. It exists because a human reviewing
agent-written work is not always at the terminal that started the
session — a phone, a machine without the right terminal emulator, or
simply a second window benefit from the same navigable document
without reimplementing it.

It owns one crate and binary, `codeless-web`, which is a separate
program: it connects to a running session's control socket as an
ordinary client and serves HTTP and one WebSocket. Nothing in the core
changes for it. That the core already exposes a semantic model of
blocks, spans and links — not a grid of characters — is what makes a
second, structurally different client cheap: `codeless-web` turns the
same document the terminal renders into classed HTML instead of
styled cells.

The track stays separate from `tui` because it is optional in the same
sense git support is: a host that never runs `codeless-web` pays
nothing for it, and the core's "no TCP listener, ever" rule
(`docs/architecture.md`) means the feature cannot accidentally widen
the core's attack surface even if this crate is never built into a
given release.

Execution order: both milestones are phase 6. Until they land,
`ttyd codeless FILE` gives a browser view of the terminal UI at no
engineering cost, which the research (`docs/research/web-and-navigator-ux.md`,
section A1) explicitly endorses as "acceptable as a zero-cost stopgap
… not as the web interface."

Design stances:

* **A real web front end, not a terminal in a browser.** A character
  grid in a browser has no proportional fonts, no real tables, poor
  accessibility, and the browser itself steals Ctrl-W, Ctrl-T and
  Ctrl-N from any page that tries to bind them. Research section A1
  names neovim's grid-based UI protocol, whose graphical clients "stay
  terminal-like," as the cautionary example this track deliberately
  avoids: codeless-web renders semantic HTML, not a repainted grid.
* **A separate program.** The core never listens on TCP
  (`docs/architecture.md`, hard rules); `codeless-web` is the only
  thing that does, and it does so by attaching to the existing Unix
  socket like any other client, the pattern research section A2
  recommends over embedding a web server in the core.
* **Rendered on the server, with little script.** The document becomes
  HTML with classed spans, server-side, reusing the core's highlighter
  output. Research section A2 concludes an SPA "buys little for a
  read-only viewer," so the browser gets a small amount of vanilla JS
  for keys, hints and pane state, not a client-side application
  framework.
* **Security from the start.** Loopback only, and a token required
  even on loopback, because — as research section A3 puts it — "any
  local user can reach a loopback port." This is treated as
  security-sensitive design under the execution guide's escalation
  policy from the first story, not bolted on once the feature works.
* **The same navigation.** History, marks and search already live in
  the core session, not in any one client (`docs/architecture.md`,
  "Views and clients"), so the web client and the terminal client of
  the same session can follow the same navigation state without this
  track building a second history or mark store.

## Milestones

* [ ] **Milestone 1 — Web client** ([milestone-1-web-client.md](milestone-1-web-client.md)) — 29 pts
  A secured, server-rendered web client that reads and navigates a
  session over an ssh port forward, sharing the session with the
  terminal.
  Demo: `codeless-web --session demo` prints a one-time URL; open it
  through `ssh -L`; follow links, go back, search; the terminal client
  of the same session follows along.
* [ ] **Milestone 2 — Web shell integration** ([milestone-2-web-shell.md](milestone-2-web-shell.md)) — 13 pts
  codeless as an app inside the owner's separate web shell project,
  built on the standalone web client from milestone 1.
  Demo: open a markdown file from another web shell app through an
  intent; it opens in the codeless app.

Total: 42 pts across 2 milestones.
