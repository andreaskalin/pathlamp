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
- [x] A socket file whose process is gone (its lock file free, or no
      lock file and the connect refused) is replaced as today.
- [x] A rename moves the lock file with the socket; every exit that
      removes the socket (quit, `session.close`, `SIGTERM`, `SIGHUP`)
      removes its lock file too, and leaves no lock file of the old
      name.
- [x] `session.list` shows each session once; no lock file appears as
      a session.

## Execution notes

* **Crates:** codeless-platform (`ipc.rs`), codeless-rpc (the server,
  `bind_first`, rename), codeless (the exits).
* **Depends on:** session-names (merged).

## As built (2026-12-12)

* **Design.** All in `crates/codeless-platform/src/ipc.rs` (Unix
  half): under the directory's `.lock`, a listener creates
  `NAME.lock` beside `NAME.sock` (mode 0600, `O_NOFOLLOW`), takes
  `flock(LOCK_EX|LOCK_NB)` on it, and only then binds; the file stays
  open (close-on-exec) in the endpoint's shared state. New public
  `ipc::live(path)`: a shared non-blocking `flock` try on the lock file
  says held (live) or free (stale); no lock file falls back to the
  connect probe (`ipc::listening`). `clear` (bind, `bind_first`,
  rename) judges by `live` and removes a stale socket's lock file with
  it; a lock file with no socket beside it is removed too (its
  listener, if alive, lost its socket and no longer finds the lock
  file as its own). A rename moves the lock file with the socket
  (`fs::rename`, so the lock stays held); `remove` deletes socket and
  lock file when each is still this listener's (device and inode),
  then closes the file, releasing the lock. Every exit already goes
  through `Endpoint::remove`, so the codeless binary needed no change.
  `list_sessions` (codeless-rpc) judges by `ipc::live` and still reads
  `.sock` files only. Windows: `live` is a stub like the rest.
* **AC1.** Linux: `crates/codeless-platform/tests/ipc_lock.rs` (a
  refusing socket with a held lock file is kept by bind, `bind_first`
  and rename) and `session_names.rs`
  `a_session_whose_socket_refuses_but_whose_lock_file_is_held_keeps_its_name`
  (`serve` gets `my-project-2`, `serve --session my-project` is
  refused). A refusing socket is simulated by a stale socket file, as a
  full queue answers on macOS. The literal fixture, a listener of this
  crate with a filled queue that never accepts
  (`a_listener_whose_queue_is_full_and_that_never_accepts_keeps_its_socket`),
  passes on Linux before and after; it proves the macOS half in CI
  only. **The box is left to the orchestrator** once CI's macOS job
  has run.
* **Changed test.** `ipc.rs`
  `a_socket_that_cannot_be_probed_for_another_reason_than_refusal_is_left_alone`
  removes the listener's lock file first: only a socket without one is
  probed by connecting now.
* **Edge, per the contract.** A socket whose lock file is free is
  stale even if something accepts at it (only possible when an older
  codeless bound over the socket of a killed new one).
* **Known race, on the safe side.** `ipc::live` holds a shared lock on
  a stale lock file for a moment; a starter that tries the same file
  then sees it held and passes the name over (`NAME-2`, or a refusal
  with `--session`). It never hands a live name to another session.
