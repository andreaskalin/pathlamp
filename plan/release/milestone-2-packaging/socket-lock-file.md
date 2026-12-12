# A suspended viewer keeps its session name on macOS

As a reader who suspends a viewer (Ctrl-Z) on a Mac
I want a new viewer never to take the suspended one's name
so that `codeless ctl --session NAME` still reaches the viewer I
mean when I bring it back.

## Refinement

* **Found 2026-12-09** by the security review of session-names. A
  socket file is judged live or stale by a non-blocking connect
  (`codeless_platform::ipc::listening`). On Linux a full accept queue
  answers `EAGAIN`, so a suspended viewer whose queue filled with
  probes counts as live. On macOS and the BSDs a full queue answers
  `ECONNREFUSED`, exactly as a socket nobody listens at, so a starting
  viewer replaces the suspended one's socket file and takes its name;
  the suspended viewer then runs on without a reachable socket.
* **Andreas, 2026-12-09:** did not know; contract changes are allowed
  before 1.0. The orchestrator chose to build it (security first: a
  name must not move to another viewer silently).
* **The fix:** each listener holds an exclusive `flock` on a lock file
  of its own beside its socket (`NAME.lock`, mode 0600), taken before
  binding and held while the socket lives; it moves with a
  `session.rename` and is removed with the socket. A socket file whose
  lock file is held is live, whatever a connect says; one whose lock
  is free is stale. The connect probe stays as a second opinion for a
  socket of an older codeless without a lock file. The directory's
  `.lock` (one for the directory) is unchanged.
* **Contract:** `docs/architecture.md` (the runtime directory: one
  lock file per session beside its socket) and P6/D5 in
  `docs/decisions.md` if they describe the directory's files; the
  orchestrator edits them before dispatch. **Written 2026-12-12:** the
  runtime directory's files are described in `docs/command-api.md`
  (Discovery, the socket path row), not in `docs/architecture.md` or
  D5; that row now has the per-session lock file. `session.list` does not
  list `.lock` files (it lists `.sock` files).
* **All `cfg` stays in `codeless-platform`.** Windows: the endpoint is
  not built yet; stubs as today.
* **Split roles:** none by the guide's triggers; it touches the socket
  and its exits, so the model is opus. **Points:** 3. **Model:** opus.

## Acceptance criteria

- [ ] A listener whose accept queue is full and that never accepts
      (session-names' test fixture) keeps its socket file: a new
      viewer asking for that name gets `NAME-2` (default) or a refusal
      (`--session NAME`), on Linux and on macOS (CI).
- [ ] A socket file whose process is gone (its lock file free, or no
      lock file and the connect refused) is replaced as today.
- [ ] A rename moves the lock file with the socket; every exit that
      removes the socket (quit, `session.close`, `SIGTERM`, `SIGHUP`)
      removes its lock file too, and leaves no lock file of the old
      name.
- [ ] `session.list` shows each session once; no lock file appears as
      a session.

## Execution notes

* **Crates:** codeless-platform (`ipc.rs`), codeless-rpc (the server,
  `bind_first`, rename), codeless (the exits).
* **Depends on:** session-names (merged).
