# Socket server

As a user on a remote machine
I want a control socket that speaks newline-delimited JSON-RPC and
never crashes on bad input
so that any language on the same host — including over an ssh
forward — can drive a codeless session safely.

## Refinement

* A Unix stream socket at `$XDG_RUNTIME_DIR/codeless/<session>.sock`,
  falling back to `/tmp/codeless-<uid>/`; directory mode 0700, socket
  mode 0600.
* Path length is checked before binding: a path exceeding the
  `sun_path` limit of roughly 104-108 bytes
  (`docs/research/terminal-compatibility.md`, section 11) fails to
  start with a message naming the path, rather than being truncated.
* Stale socket detection: on startup, an existing socket file is
  probed by connecting to it; no listener means it is stale and is
  replaced; a live listener means startup fails with "session already
  running" instead of stealing the socket.
* Framing: one JSON object per line, matching
  `docs/command-api.md`'s wire protocol; batch requests (a JSON array
  on one line) produce a JSON array of responses.
* Each connection runs on its own thread but never touches `Session`
  state directly: it forwards the parsed request to the main loop
  over a channel and blocks on the reply, keeping the dispatcher
  single-threaded regardless of connection count.
* Malformed input (invalid JSON, a non-object value, missing
  `jsonrpc`/`method`) never crashes the server: it gets a JSON-RPC
  parse or invalid-request error, and the connection keeps serving.
* This story's shutdown scope is the listener only (removing the
  bound socket file on normal exit); SIGTERM handling is
  `serve-headless`'s job.
* Platform-specific code — the socket path, its permissions, the
  path length limit — lives in `codeless-platform`'s `ipc` and `dirs`
  modules, per this milestone's design notes. The listener and framing
  live in `codeless-rpc`.
* Socket directory: `$XDG_RUNTIME_DIR/codeless/`; else
  `$TMPDIR/codeless-<uid>/` (macOS); else `/tmp/codeless-<uid>/`.

## Acceptance criteria

- [ ] One request followed by a newline gets exactly one JSON-RPC
      response line.
- [ ] A batch of two requests on one line gets a JSON array of two
      responses, in order.
- [ ] Invalid JSON on a connection yields a parse-error response, and
      the same connection still answers a subsequent valid request.
- [ ] A second server bound to the same session name while the first
      runs fails clearly, without disturbing the first server's
      socket.
- [ ] A server started after a prior instance was killed without
      cleanup succeeds, replacing the stale socket file.
- [ ] The bound socket has mode 0600 and its directory mode 0700,
      checked with a filesystem stat.
- [ ] A session name long enough to push the path past the
      `sun_path` limit fails at startup, naming the path.

## Execution notes

* **Crates:** codeless-rpc, codeless-platform (`ipc` and `dirs`).
* **Commands:** none (transport only).
* **Depends on:** session-state, event-bus.
* **Model:** opus.
