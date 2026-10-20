# Shutdown never hangs when the socket file was replaced

As a reader
I want quitting codeless to end the program within a bounded time
so that a session whose socket file was removed or replaced behind
its back (by hand, by a cleanup, or by another session started at the
same path) does not leave a process that never exits.

Found by a second external review on 2026-10-19, reproduced with a
program that bound a server, renamed its socket file away, bound a
plain listener at the old path and called `shutdown()`: shutdown did
not return. Connecting to the renamed socket released it, which shows
that the server's own `accept()` was the wait. The orchestrator
confirmed it in the code.

## Refinement

* **Why.** `codeless-rpc/src/lib.rs`, `Server::shutdown`: it sets
  `stop`, then wakes the accept thread by connecting to the path
  (`Stream::connect(&self.path)`) and, when that connect succeeds,
  joins the thread without a bound. A successful connect only proves
  that *some* listener is at the path. When the socket file has been
  replaced (removed and another server bound there, renamed, or the
  race [socket-start](socket-start.md) closes inside one process),
  the connect wakes the other listener, the server's own thread stays
  blocked in `accept()`, and the join never returns. `Drop for Server`
  calls `shutdown`, so dropping hangs too. The five-second drain of
  the connections (`SHUTDOWN_TIMEOUT`) comes after the join, so it
  does not help. For the reader: `q` in the viewer (after
  `lifecycle::leave`, so the terminal is restored but the process is
  still there) and SIGTERM or `session.close` to `codeless serve`
  both hang in `server.shutdown()`.
* **Fix (recommended), two halves.** The wake must not go through a
  name that anyone can rebind; and quitting must have a bound even if
  a wake ever fails again.
  1. **The listener wakes itself.** `codeless-platform/src/ipc.rs`:
     `Listener` gains `waker() -> Waker`, a `Send + Clone` handle, and
     `Waker::wake()` returns a blocked `accept()` on that listener,
     before or after the call (a wake issued before `accept` is not
     lost; each wake returns one `accept`). On Unix: a self-pipe,
     `std::io::pipe()` (stable since 1.87, the workspace needs 1.88;
     close-on-exec, which matters: a forked child must not hold the
     pipe, see the module doc of `tests/ipc.rs`), with the write end
     set non-blocking through `libc::fcntl`; `accept` calls
     `libc::poll` on the listening socket and the pipe's read end,
     retrying `EINTR`; when the pipe is readable it drains it and
     returns `Err` of kind `io::ErrorKind::Interrupted`; when the
     socket is readable it accepts. The listening socket is set
     non-blocking, and `WouldBlock` after a poll goes back to the
     poll: `accept(2)` can block after a successful poll when the
     pending connection was reset in between. **The accepted stream
     is set blocking again**: on macOS and the BSDs an accepted socket
     inherits the listener's non-blocking flag, on Linux it does not;
     the code must not rely on either.
     The other option, `libc::shutdown(fd, SHUT_RD)` on the listening
     socket, makes a blocked `accept` return `EINVAL` on Linux but is
     reported to fail with `ENOTCONN` on macOS and leave `accept`
     blocked, since the kernel only shuts down connected sockets.
     macOS aarch64 is first-class in `docs/architecture.md`, and there
     is no macOS in CI to tell; the self-pipe is one code path that
     works on every Unix. Not taken.
     `Server::bind_inner` takes the waker before the listener moves
     into the accept thread and keeps it in `Server`; `shutdown`
     calls `wake()` instead of connecting to the path. The accept loop
     is as today: after any return it checks `stop` first.
  2. **The join is bounded.** The accept thread holds a `Sender<()>`
     that is dropped when the thread ends, however it ends; `shutdown`
     waits on the matching receiver with `recv_timeout` (a bound of
     its own, `ACCEPT_TIMEOUT`, one second: after a wake the thread
     has nothing left to do but drop the listener), then joins, which
     returns at once. On a timeout the handle is dropped (the thread
     is detached) and `shutdown` says so: it returns `bool`, `true`
     when every thread ended, and the binaries (`serve.rs`,
     `viewer.rs`) print one line on stderr when it is `false`; the
     exit status is unchanged. `Drop` ignores the value. The
     connection drain is as today.
* **Removal of the socket file is unchanged.** The accept thread owns
  the listener; its drop runs `Listener::remove`, which removes the
  file only when it is still its own (device and inode). A file that
  replaced it is left alone, as `dropping_a_listener_leaves_a_socket_that_replaced_its_file`
  checks today. On the timeout path the listener is not dropped and
  the file stays; it is stale and the next start replaces it.
* **Windows.** The Windows `imp` in `ipc.rs` returns `Unsupported` from
  everything; it gains a `Waker` over `Infallible` like the rest, so
  the crate keeps compiling for Windows (`cargo check --target
  x86_64-pc-windows-gnu` if the target is installed; else by
  inspection: no Unix item outside `imp`). codeless-rpc and its tests
  stay free of `cfg`.
* **Not a contract change.** `docs/architecture.md` names
  codeless-platform as the owner of the local IPC endpoint and says
  nothing about its Rust API; `docs/command-api.md` does not describe
  shutdown. The waker is an internal API, and this story may add it.
  The module doc of `ipc.rs` and the doc of `Server::shutdown` say
  how the accept thread is woken and that the wait is bounded.

## Acceptance criteria

- [x] *The replaced path, socket level* (`crates/codeless-rpc/tests/server.rs`):
      a `Server` is bound; the test renames its socket file away
      (`fs::rename`) and binds a listener of its own at the old path
      (`codeless_platform::ipc::Listener::bind`, which needs no
      `cfg`; a raw `std::os::unix::net::UnixListener` would need the
      test in a file of its own with `#![cfg(unix)]`, as
      `crates/codeless/tests/clip_both.rs` is); then `shutdown()` runs
      on a thread that sends on a channel when it returns, and the
      test's `recv_timeout` (a bound of seconds, a harness limit)
      gets the message (today it times out: the thread is in the
      join for ever). The test's listener still accepts a connection
      afterwards and its file is still at the path; the test's
      directory is removed at the end. The server is moved into the
      thread, so a hang fails the test instead of hanging its drop.
- [x] *The waker, socket level* (`crates/codeless-platform/tests/ipc.rs`):
      a thread calls `accept()` twice on a bound listener and sends
      each result's kind on a channel; the test calls `wake()` once
      and gets `Interrupted` within a bounded `recv_timeout` (the
      test cannot know whether the thread is already inside `accept`,
      and does not need to: a wake before the call is not lost);
      then the test connects, and the second result is a stream (one
      wake returns one `accept`, and the listener still accepts). The
      red commit's `wake()` does nothing, so the first wait times out.
- [x] *The accepted stream blocks* (`tests/ipc.rs`): the stream
      `accept()` returns has `O_NONBLOCK` clear (`libc::fcntl` with
      `F_GETFL`; libc is a dependency of the crate on Unix, and the
      file is `#![cfg(unix)]`). On Linux this passes before the fix;
      it is the macOS case made explicit.
- [x] *The bound, unit level* (`lib.rs`, `#[cfg(test)]`): the function
      that waits for the accept thread is given a thread that never
      ends (blocked on a channel the test holds) and returns `false`
      within its bound; given a thread that has ended, `true` at
      once. The test calls the function on a thread and waits with a
      bound, so a function that joins without one fails the test
      instead of hanging it; the held channel is released at the end.
- [x] *Still shutting down cleanly:* `shutdown_writes_the_response_owed_before_it_returns`,
      `shutdown_ends_the_connections_so_clients_read_end_of_file` and
      the other existing server, client and ipc tests pass unchanged;
      a normal shutdown still removes the socket file and returns
      `true`.
- [x] *Command level* (`crates/codeless/tests/serve.rs`): a
      `codeless serve --headless --session NAME` is started; the test
      renames its socket file away and binds a listener of its own at
      the path; SIGTERM; the process exits with status 0 within the
      harness bound (`until`; today it never exits), and the test's
      file is still at the path. `sigterm_ends_the_server_with_status_0_and_removes_the_socket`
      passes unchanged.

## Execution notes

* **Crates:** codeless-platform (`src/ipc.rs`: `Listener`,
  `imp::Listener::bind` and `accept`, the new `Waker` in both `imp`
  modules, the module doc; `tests/ipc.rs`), codeless-rpc
  (`src/lib.rs`: `Server`, `Server::bind_inner`, `Server::shutdown`,
  `accept`, a small bounded-join function, `ACCEPT_TIMEOUT`;
  `tests/server.rs`), codeless (`src/serve.rs`, `src/viewer.rs`: the
  line on stderr; `tests/serve.rs`).
* **Commands:** none new. `serve --headless`, SIGTERM and
  `session.close` at the command level.
* **Depends on:** [socket-start](socket-start.md) first (both edit
  `ipc.rs`: `bind` under the lock, then `accept` and the waker), and
  [event-forwarders](event-forwarders.md) and
  [job-wait-status](job-wait-status.md) first (all three edit
  codeless-rpc; different functions, but stories that touch the same
  crate are not run in parallel, `docs/execution-guide.md`). So this
  one is last of the four, on its own branch.
* **Model:** opus (sockets, `poll`, threads).
* **Points:** 3.
* **Split roles:** yes (sockets, threads). One agent writes the
  `red:` commits: the tests above, plus at most stubs so the crates
  compile (`Listener::waker`, `Waker::wake` doing nothing, the
  bounded-join function, `shutdown` returning `bool`); the
  orchestrator runs `cargo xtask red`; a second agent implements on
  the same branch and does not change those tests.
* **macOS note:** the self-pipe is chosen because it does not depend
  on what `shutdown(2)` does to a listening socket on macOS. The
  accepted stream being set blocking is the macOS-only behaviour this
  story handles. Nothing here is run on macOS; CI for macOS is term
  5's question.
* **Open questions (none blocking; the test writer takes the defaults
  unless told otherwise before the red commit):**
  1. How `accept` reports a wake: `Err` of kind `Interrupted`
     (recommended; the signature `io::Result<Stream>` stays, and the
     server's loop already checks `stop` after any return) or
     `Ok(None)` with `io::Result<Option<Stream>>` (clearer, and
     touches every `accept().unwrap()` in the tests).
  2. How a timed-out join is reported: `shutdown` returns `bool` and
     the binaries print one line on stderr (recommended) or nothing is
     said, as for the connection drain today.
  3. The bound: one second (recommended), or `SHUTDOWN_TIMEOUT`'s five.

## Done

2026-10-20, split roles. The three open questions took their
defaults: a wake is `Err` of kind `Interrupted`, `shutdown` returns
`bool` and the binaries print one stderr line, the bound is one
second. The accepted stream's blocking is tested by a read that must
wait, not by `fcntl`: `Stream` has no raw descriptor, and adding one
for a test was not wanted. A drain empties every pending wake, so two
wakes before one `accept` return it once. Windows checked by
inspection (no Windows target installed).
