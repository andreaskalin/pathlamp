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
* Connection threads never touch session state directly. They forward
  requests to the main loop over a channel and wait for the reply,
  keeping the dispatcher single-threaded per milestone 1's design.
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
  those two modules. `codeless-rpc` depends on `codeless-platform` and
  not on `codeless-term`, so `codeless ctl` does not pull in the
  terminal stack.

## Stories

* [ ] [Session state](milestone-2-sessions-sockets/session-state.md) — 5 pts
* [ ] [Event bus](milestone-2-sessions-sockets/event-bus.md) — 3 pts
* [ ] [Socket server](milestone-2-sessions-sockets/socket-server.md) — 5 pts
* [ ] [Headless server](milestone-2-sessions-sockets/serve-headless.md) — 3 pts
* [ ] [The ctl client](milestone-2-sessions-sockets/ctl-client.md) — 5 pts
* [ ] [Events over the socket](milestone-2-sessions-sockets/events-over-socket.md) — 3 pts
* [ ] [Jobs](milestone-2-sessions-sockets/jobs.md) — 5 pts
* [ ] [Script examples as tests](milestone-2-sessions-sockets/script-examples.md) — 2 pts

Total: 31 pts
