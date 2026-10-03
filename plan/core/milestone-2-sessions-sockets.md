# Milestone 2 — Sessions and sockets

Goal: a long-lived session that remembers open documents, reachable
from any language over a control socket, with events and jobs. After
this milestone a bash script can drive a headless codeless end to
end, which is how the rest of the project — including the terminal UI
itself, once it exists — gets tested from outside.

Phase: 2
Depends on: core/milestone-1.

Demo:
```
codeless serve --headless --session demo --size 100x30 &
codeless ctl --session demo doc.open path=README.md
codeless ctl --session demo events.subscribe patterns='["doc.*"]' --stream &
codeless ctl --session demo doc.open path=prompt.md     # the event appears
codeless ctl --session demo session.close
```

## Design notes (apply to all stories)

* Wire protocol exactly as `docs/command-api.md`: JSON-RPC 2.0, one
  object per line, named parameters, batch arrays supported.
* Socket at `$XDG_RUNTIME_DIR/codeless/<session>.sock`, falling back
  to `/tmp/codeless-<uid>/`; directory mode 0700, socket mode 0600.
  Mind the `sun_path` limit of roughly 104-108 bytes
  (`docs/research/terminal-compatibility.md`, section 11): a socket
  path that would exceed it fails with a clear message rather than
  being silently truncated.
* The main loop lives in `codeless-core` after the first story (P21);
  it owns the `Session`, and the terminal or virtual client plugs in
  as a front end. Connection threads
  never touch session state: the server hands each request line to a
  sink the binary supplies (`docs/decisions.md`, P5), the loop gets an
  event carrying the line and a reply channel and runs
  `wire::handle_line`, and the thread waits for the reply. The
  dispatcher stays single-threaded, per milestone 1's design.
  `codeless-rpc` depends on neither core nor tui.
* One `Session` constructor for every mode: the binary's
  `term_commands::session()` (core, `term.*`, `view.*`), so
  `rpc.discover` and the commands available are the same under `run`,
  the viewer and `serve --headless`.
* Documents are keyed by resolved absolute path (P4). The session holds
  the current location; the view shows the session's current document
  (P1, P3).
* `events.*` are connection-level, handled by `codeless-rpc`, and also
  registered so that `rpc.discover` lists them (P7).
* Events belong on a dedicated connection; ordering between replies
  and events on one connection is not guaranteed, per the i3 lesson
  recorded in `docs/research/external-scripting.md`, section 3.
* The client must exit the moment its reply arrives. A generic tool
  such as `socat` takes about 0.5 s per call against a server that
  keeps the connection open, measured in that same research
  (section 9); a bespoke client avoids that cost entirely.
* Platform code for the socket lives in the `ipc` and `dirs` modules
  of `codeless-platform`, per the hard rule in `CLAUDE.md` that only
  that crate contains `cfg(unix)`/`cfg(windows)`. The core track owns
  those two modules, which export their own listener and stream types
  so that `codeless-rpc` contains no `cfg`. `codeless-rpc` depends on
  `codeless-platform` and not on `codeless-term`, so `codeless ctl`
  does not pull in the terminal stack.

## Stories

* [x] [Main loop in the core](milestone-2-sessions-sockets/main-loop-in-core.md) — 5 pts
* [x] [Session state](milestone-2-sessions-sockets/session-state.md) — 5 pts
* [x] [Event bus](milestone-2-sessions-sockets/event-bus.md) — 3 pts
* [x] [View follows the session](milestone-2-sessions-sockets/view-follows-session.md) — 3 pts
* [ ] [Socket server](milestone-2-sessions-sockets/socket-server.md) — 5 pts
* [ ] [Headless server](milestone-2-sessions-sockets/serve-headless.md) — 5 pts
* [ ] [The ctl client](milestone-2-sessions-sockets/ctl-client.md) — 5 pts
* [ ] [Events over the socket](milestone-2-sessions-sockets/events-over-socket.md) — 4 pts
* [ ] [Jobs](milestone-2-sessions-sockets/jobs.md) — 6 pts
* [ ] [Viewer socket](milestone-2-sessions-sockets/viewer-socket.md) — 2 pts
* [ ] [Script examples as tests](milestone-2-sessions-sockets/script-examples.md) — 3 pts

Total: 46 pts
