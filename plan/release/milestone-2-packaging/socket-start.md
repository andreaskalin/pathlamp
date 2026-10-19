# Two sessions starting at once from a stale socket

As a scripter
I want two sessions started with the same name at the same moment to
end with one of them running and the other told so
so that `codeless ctl --session NAME` always reaches the session that
says it is running, and a busy session is never thrown out by a
newcomer.

Found by an external review on 2026-10-19, reproduced with a stress
program: sixteen threads calling `Listener::bind` on one stale socket
path, round after round, gave **four live listeners for one path on
round 3**, each `bind` returning `Ok`. The path then reaches only the
last one; the others accept nothing and are not listed by
`session.list` (one socket file, so one name), yet the programs behind
them believe they serve.

## Refinement

* **Why.** `codeless-platform/src/ipc.rs`, `imp::Listener::bind`
  (Unix): the probe of an existing socket file (`UnixStream::connect`),
  `remove_file` and `UnixListener::bind` are three steps with nothing
  between starters. From a stale socket, A and B both see the connect
  fail; A removes the stale file and binds; B removes *A's* new file
  and binds. Both succeed. The identity capture for `remove` (device
  and inode, read after the bind) and `remove` itself are part of the
  same unguarded sequence.
* **Also.** Any failed connect counts as "stale". A live server whose
  socket refuses for another reason (a full backlog, `EAGAIN`; a
  permission error on a socket that is not ours, `EACCES`; an
  interrupted call) has its file removed, and the clients that come
  later find a newcomer instead.
* **Fix (recommended).** An advisory lock, `flock(2)` through `libc`
  (already a dependency of codeless-platform; `cfg(unix)` lives only
  there), held across probe, unlink, bind, `chmod` and identity
  capture, and again in `remove` around the identity check and the
  unlink. `flock` and not `fcntl`: a `flock` lock belongs to the open
  file, so two threads of one process exclude each other too, which is
  what the test below relies on. The lock file is opened with
  `O_CREAT`, 0600, and never removed: removing a lock file while
  another starter may hold it open is the classic way to get two
  lockers on two inodes. Recommended default: **one lock file per
  directory**, `<dir>/.lock`, hidden, shared by every session there;
  starts are rare, so serialising them costs nothing, and the runtime
  directory does not fill with `NAME.sock.lock` files for every
  pid-named session. (The alternative, `NAME.sock.lock` beside each
  socket, is one file per session that ever ran. Either fits the
  review's recommendation; the orchestrator's choice, not blocking.)
  `list_sessions` strips `.sock`, so a lock file is never listed as a
  session.
* **Stale means refused.** After the lock is taken, the probe decides:
  `ConnectionRefused` (`ECONNREFUSED`) means nobody listens and the
  file is replaced; `NotFound` (`ENOENT`) means the file went away
  between the metadata read and the probe, and the bind proceeds; a
  connect that succeeds is `AddrInUse` as today; **any other failure
  is returned as is and the file is left alone**. `UnixListener::bind`
  failing with `AddrInUse` after all that (a party that does not take
  the lock) is passed through unchanged; `Server::bind_inner` already
  maps `AddrInUse` to `Error::AlreadyRunning`.
* **Windows.** `ipc.rs`'s Windows `imp` returns `Unsupported` from
  every function (named pipes are not built yet), so nothing there
  changes and nothing there needs a lock; the lock is inside the Unix
  `imp` module, and the test file `tests/ipc.rs` is already
  `#![cfg(unix)]`. The crate must keep compiling for Windows
  (`cargo check --target x86_64-pc-windows-gnu` if the target is
  installed; else by inspection: no Unix item outside `imp`).
* **The documentation** of `Listener::bind` (its doc comment and the
  module doc) says what the lock is, where the file is, and that only
  a refused connection counts as stale. `docs/command-api.md`'s
  session section does not describe this level; no contract changes.

## Acceptance criteria

- [ ] *Forced interleaving, socket level* (`crates/codeless-platform/tests/ipc.rs`):
      the test makes a stale socket, takes the lock file itself with
      `flock(LOCK_EX)` (through `libc`, a dependency of the crate's
      tests too), and starts `Listener::bind` on a thread. While the
      test holds the lock, `bind` has not returned (checked with a
      bounded `recv_timeout` on a channel the thread signals when it
      is done; today `bind` returns `Ok` at once, so this fails today).
      The test then replaces the stale file with a live
      `std::os::unix::net::UnixListener` of its own, releases the lock,
      and `bind` returns `AddrInUse`; the test's socket is untouched
      (same device and inode as before).
- [ ] *Many starters, socket level:* from a stale socket, sixteen
      threads bind the same path behind a `Barrier`, for a bounded
      number of rounds (the review's program found the race on round 3
      of at most 500; the test writer confirms the test fails on
      today's code in ten runs out of ten, raising the rounds if it
      does not); in every round exactly one `bind` returns `Ok`, the
      others `AddrInUse`, and the one listener accepts a connection.
- [ ] *Not stale, socket level:* a probe that fails for another reason
      than refusal leaves the file alone. Connecting to a Unix socket
      needs write permission on its file (`unix(7)`), so the test
      binds a socket, sets its file to mode 0000, and calls
      `Listener::bind` on the path: the probe fails with
      `PermissionDenied`, `bind` returns that error, and the file is
      still there with the same device and inode (today it is removed
      and replaced). Which kinds mean stale (`ConnectionRefused`,
      `NotFound`) and which do not is a unit test of the function that
      decides, in `ipc.rs` (`#[cfg(test)]` inside the Unix `imp`
      module), where the rule lives.
- [ ] *Removal under the lock:* `dropping_a_listener_leaves_a_socket_that_replaced_its_file`
      and `a_stale_socket_is_replaced` (existing) still pass; a
      dropped listener still removes its own file.
- [ ] *Command level* (`crates/codeless/tests/serve.rs`): from a stale
      socket of session `NAME`, two `codeless serve --headless
      --session NAME` processes started at the same moment: one serves
      and `codeless ctl --session NAME session.info` reaches it; the
      other exits with its "session already running" message (the
      existing single-process case at `serve.rs:265` is the model).
      Accepted as a regression test: across processes the window is
      too small to fail reliably today; the red test is the forced
      interleaving above.
- [ ] The lock file is not listed by `session.list` and not removed by
      `Listener`'s drop.

## Execution notes

* **Crates:** codeless-platform (`src/ipc.rs`: `imp::Listener::bind`,
  `imp::Listener::remove`, the module doc; `tests/ipc.rs`), codeless
  (`tests/serve.rs`). codeless-rpc's `Server::bind_inner` is read, not
  changed.
* **Commands:** none new. `serve --headless`, `codeless ctl` at the
  command level.
* **Depends on:** nothing in the milestone. Can run beside
  [event-forwarders](event-forwarders.md).
* **Model:** opus (sockets, a cross-process lock).
* **Points:** 3.
* **Split roles:** yes (sockets). One agent writes the `red:` commits:
  the tests above, plus at most stubs so the crate compiles; the
  orchestrator runs `cargo xtask red`; a second agent implements on
  the same branch and does not change those tests.
* **Open question (not blocking):** one lock file per directory
  (`<dir>/.lock`, recommended) or one beside each socket
  (`NAME.sock.lock`). The implementer takes the default unless told
  otherwise before the red commit, since the test writer needs the
  path.

## As built

* One lock file per directory, `<dir>/.lock` (a relative path with no
  directory locks `./.lock`). `imp::DirLock` in `ipc.rs` opens it
  `O_CREAT`, 0600, takes `flock(LOCK_EX)` (retrying on `EINTR`) and
  releases it on drop; the file is never removed.
* `imp::Listener::bind` holds it across the probe, the unlink of a
  stale file, the bind, the `chmod` and the identity capture. A
  `NotFound` from the unlink is ignored. `imp::Listener::remove` takes
  it around the identity check and the unlink; when the lock cannot be
  taken (the directory gone), the check is still made.
* `probe_means_stale` is true for `ConnectionRefused` and `NotFound`
  only; any other probe error is returned and the file left alone.
* `list_sessions` (codeless-rpc) needed no change: it lists only names
  ending in `.sock`. The Windows `imp` is unchanged.
* The module doc and `Listener::bind`'s doc describe the lock;
  `docs/command-api.md` is not changed.
