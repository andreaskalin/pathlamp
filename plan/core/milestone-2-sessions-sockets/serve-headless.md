# Headless server

As a script author
I want `codeless serve --headless` to run a session with no terminal
attached
so that I can drive and test codeless from a script the same way any
future terminal UI would, without needing a tty.

## Refinement

* `codeless serve --headless --session NAME --size WxH` builds
  `term_commands::session()`, the core's main loop over it with the
  virtual client (`Client::new_virtual(caps)`) as its front end at the
  given size (`Caps` are the defaults, not detected), and the socket
  server from `socket-server`, with the line sink of
  `main-loop-in-core`. This is the "virtual client" of
  `docs/architecture.md`; it already exists in `codeless-tui`.
* `--size WxH` is required, since headless mode has no terminal to
  query.
* `view.resize width=... height=...` is a `view.*` command registered
  by `codeless-tui`, which owns `ViewState`. It calls
  `ViewState::attach` with the new size (the same path a terminal
  resize takes, so the document is laid out again and a full redraw is
  asked for). In headless mode the virtual client always exists, so it
  is never 1006 here; under `codeless run` it is 1006 as other `view.*`
  commands are.
* Clean shutdown on two triggers: SIGTERM (via
  `codeless_platform::signals::listen`) and `session.close` over the
  socket (the loop's `Turn::Closed`). Both stop accepting connections,
  let the queued requests finish, remove the socket file and exit 0.
* `session.close` already exists as a command; its response must reach
  the client before the process exits.
* After SIGKILL the socket file stays; `socket-server`'s stale-socket
  detection is what lets the next start recover.
* Out of scope: SIGHUP and suspend, which belong to the terminal UI.

## Acceptance criteria

- [x] `codeless serve --headless --session t1 --size 100x30` binds a
      socket reachable by `rpc.ping` through a raw client in the test,
      which returns a successful result.
- [x] SIGTERM makes the server exit 0 within a bounded time, and the
      socket file no longer exists.
- [x] `session.close` over the socket returns a success result, and the
      server process then exits 0.
- [x] A request queued before `session.close` is answered before the
      socket disappears.
- [x] Starting the server without `--size` fails with a usage error
      (exit 2).
- [x] `view.resize width=80 height=24` returns success and `view.info`
      then reports 80x24; `view.render` has 24 rows.
- [x] After `doc.open`, `view.render` over the socket shows the
      document (relies on `view-follows-session`).
- [x] `view.resize` under `codeless run` returns 1006.

## Execution notes

* **Crates:** codeless, codeless-tui (`view.resize`).
* **Commands:** view.resize (new); session.close is existing.
* **Depends on:** socket-server, view-follows-session.
* **Model:** sonnet.
