# Headless server

As a script author
I want `codeless serve --headless` to run a session with no terminal
attached
so that I can drive and test codeless from a script the same way any
future terminal UI would, without needing a tty.

## Refinement

* `codeless serve --headless --session NAME --size WxH` starts a
  `Session`, the socket listener from `socket-server`, and a virtual
  client of the given size, matching the mode table in
  `docs/architecture.md` ("codeless serve --headless: core yes, UI
  virtual client, socket yes").
* The virtual client is the minimal thing that makes `Session` valid
  to operate on: a client id and a size, with no rendering behaviour
  required yet (view commands and `view.render` are a later track's
  concern; this story only provides the client the session can be
  attached to).
* `--size WxH` (for example `100x30`) sets the virtual client's
  width and height; it is required, since headless mode has no
  terminal to query a size from.
* `view.resize width=... height=...` changes the virtual client's size
  after startup, since a script may want to test behaviour at more
  than one size without restarting the server. It is a layer-3 (view)
  command scoped to the calling client, per `docs/command-api.md`; in
  headless mode the virtual client is the only client, so it always
  has one to act on and never returns error 1006 here.
* Clean shutdown on two triggers: receiving SIGTERM, and receiving a
  `session.close` command over the socket. Both run the same shutdown
  path: stop accepting new connections, let in-flight requests
  finish, remove the bound socket file, and exit process code 0.
* `session.close` is dispatched like any other command and returns a
  response before the process exits, so a client issuing it gets
  confirmation rather than a broken pipe.
* On unclean termination (the process killed with SIGKILL, which
  cannot be caught), the socket file is left behind; `socket-server`'s
  stale-socket detection is what makes the next `serve --headless`
  recover from that, not this story.
* Out of scope: SIGHUP, suspend/resume and any other terminal
  lifecycle signal — those belong to the terminal UI's own lifecycle
  handling in a later track, since a headless server has no terminal
  to suspend.

## Acceptance criteria

- [ ] `codeless serve --headless --session t1 --size 100x30` binds a
      socket reachable by `codeless ctl --session t1 rpc.ping`, which
      returns a successful result.
- [ ] Sending SIGTERM to the server process causes it to exit 0
      within a bounded time, and the socket file at
      `$XDG_RUNTIME_DIR/codeless/t1.sock` no longer exists afterward.
- [ ] `codeless ctl --session t1 session.close` returns a success
      result and the server process exits 0 shortly after.
- [ ] A request in flight when `session.close` is received (issued
      concurrently in the test) receives its response before the
      socket disappears.
- [ ] Starting the server without `--size` fails with a usage error
      (exit 2) rather than starting with an undefined virtual client
      size.
- [ ] `codeless ctl --session t1 view.resize width=80 height=24`
      returns success, and a subsequent `view.info` (once the view
      track adds it) or, within this story's own test, an internal
      query of the virtual client's size reports 80x24.

## Execution notes

* **Crates:** codeless, codeless-core.
* **Commands:** session.close (dispatch handling; the CLI invocation
  itself is not a dispatcher command), view.resize (new).
* **Depends on:** socket-server, session-state.
* **Model:** sonnet.
