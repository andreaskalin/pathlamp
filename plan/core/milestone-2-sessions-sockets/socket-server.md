# Socket server

As a user on a remote machine
I want a control socket that speaks newline-delimited JSON-RPC and
never crashes on bad input
so that any language on the same host — including over an ssh
forward — can drive a codeless session safely.

## Refinement

* A Unix stream socket at `$XDG_RUNTIME_DIR/codeless/<session>.sock`;
  else `$TMPDIR/codeless-<uid>/` (macOS); else
  `/tmp/codeless-<uid>/`. Directory mode 0700, socket mode 0600.
* `codeless-platform` gains `ipc` and `dirs`, which export their own
  listener and stream types (P5), so `codeless-rpc` contains no `cfg`.
  This story creates `codeless-rpc` (workspace member; depends on
  `codeless-command` and `codeless-platform` only); it takes no new
  third-party dependency.
* Path length is checked before binding against the limit of the
  platform (108 on Linux, 104 on macOS; `docs/research/terminal-
  compatibility.md`, section 11); a longer path fails to start with a
  message naming the path, never truncated.
* Stale socket detection: an existing socket file is probed by
  connecting; no listener means it is stale and is replaced; a live
  listener fails startup with "session already running".
* Framing and batch handling are `wire::handle_line`'s, reached through
  a sink built from the core loop's sender and its line event
  (`main-loop-in-core`). This story owns reading lines,
  writing response lines and the connection threads, which never touch
  the `Session`.
* Malformed input never crashes the server; it gets the error
  `handle_line` gives and the connection keeps serving.
* Shutdown scope here is the listener: removing the socket file on
  normal exit. SIGTERM is `serve-headless`'s.

## Acceptance criteria

- [x] One request followed by a newline gets exactly one JSON-RPC
      response line, with the sink stubbed.
- [x] A batch line gets one batch response line, in order.
- [x] Invalid JSON on a connection yields a parse-error response, and
      the same connection still answers a subsequent valid request.
- [x] A second server bound to the same session name while the first
      runs fails clearly, without disturbing the first server's
      socket.
- [x] A server started after a prior instance was killed without
      cleanup succeeds, replacing the stale socket file.
- [x] The bound socket has mode 0600 and its directory mode 0700,
      checked with a filesystem stat.
- [x] A session name long enough to push the path past the limit fails
      at startup, naming the path; the test sets `XDG_RUNTIME_DIR` so
      the limit is deterministic.
- [x] With `XDG_RUNTIME_DIR` unset the directory is
      `/tmp/codeless-<uid>/` with mode 0700.
- [x] Ten connections in parallel each get their own responses in
      order.

## Execution notes

* **Crates:** codeless-rpc, codeless-platform (`ipc` and `dirs`).
* **Commands:** none (transport only).
* **Depends on:** main-loop-in-core.
* **Model:** opus.
