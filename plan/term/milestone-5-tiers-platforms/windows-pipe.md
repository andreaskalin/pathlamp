# The control socket as a named pipe on Windows

As a script author on Windows
I want `pathlamp ctl` to reach a `pathlamp serve --headless` session
so that the command API, the one way to drive pathlamp, works there
as it does on Linux and macOS.

Split from [windows.md](windows.md) on 2026-10-18, when that story
was adjusted against the code: the pipe is the one part of Windows
support with a new dependency and a contract cell of its own, and it
can be dropped or postponed without taking the build and the smoke
test with it.

## Refinement

* `docs/command-api.md`: "Transport: a Unix stream socket. On Windows,
  a named pipe." Today `pathlamp_platform::ipc` (`crates/pathlamp-platform/src/ipc.rs`)
  has the Unix listener and stream behind `Listener` and `Stream`
  types that need no `cfg` in their callers, and a Windows `imp` whose
  every function is `Unsupported`, with `MAX_PATH_LEN` 256 for pipe
  names. `pathlamp-rpc` (`lib.rs::Server`, `client.rs`) uses
  `Listener::bind`, `accept`, `Stream::connect`, `try_clone`,
  `shutdown_read` and `shutdown_write`, and lists running sessions by
  reading `<runtime dir>/*.sock` and connecting to each. `dirs::runtime_dir`
  is `Unsupported` on Windows too.
* **The transport.** The `interprocess` crate (0BSD OR Apache-2.0, in
  `deny.toml`'s allow-list; research section 11) abstracts named
  pipes, added under `[target.'cfg(windows)'.dependencies]` of
  `pathlamp-platform` only, so the Linux and macOS trees are
  unchanged; the alternative is `windows-sys` (already in `Cargo.lock`)
  with hand-written `CreateNamedPipeW`/`ConnectNamedPipe`, more code
  nobody here can run (question 10). The Windows `imp` of `ipc.rs`
  gets the same five operations; `try_clone` and the two `shutdown`s
  must exist on the pipe stream or the implementer stops and reports
  before changing `pathlamp-rpc`. `Listener::remove` is a no-op: a
  pipe has no file to remove. Every resolved crate goes into
  `THIRD-PARTY.md` and `cargo deny check` passes, `multiple-versions`
  included.
* **The name.** Pipe names live in one flat namespace, `\\.\pipe\`,
  up to 256 characters, and a backslash inside the name is accepted by
  the pipe file system (`\\.\pipe\LOCAL\name` is documented). So
  `dirs::runtime_dir()` on Windows returns `\\.\pipe\pathlamp-<USERNAME>`
  without creating anything, `pathlamp_rpc::socket_path_in` joins
  `<session>.sock` as it does everywhere, and the pipe is
  `\\.\pipe\pathlamp-<USERNAME>\<session>.sock`; the implementer
  verifies the backslash on the runner and falls back to a `-` if NPFS
  refuses it, reporting up. Listing sessions reads the directory
  `\\.\pipe\` with `std::fs::read_dir`, which Windows supports, and
  keeps the entries under this user's prefix; no `cfg` leaves the
  platform crate. The Windows cell of the "Socket path" row of
  `command-api.md` is the orchestrator's edit (question 10).
* **Discovery.** `pathlamp ctl`'s order (`--socket`, `--session`,
  `PATHLAMP_SOCKET`, the only session) is unchanged; `--socket` takes a
  full pipe name.
* Out of scope: the viewer, mouse, suspend (see windows.md); a pipe
  with per-user security descriptors beyond the name prefix (the
  default descriptor lets any local user connect; noted as a Windows
  limitation in the guide, since the Unix socket is mode 0600).

## Adjusted (2026-12-16, against the code)

* **Security: the pipe is the owner's only** (security first; the
  refinement above had left it as a documented limitation). The Unix
  socket is mode 0600; a pipe with the default descriptor lets every
  local user connect, and the command API runs `user.*` commands,
  which start programs. So:
  * the listener's pipe gets a security descriptor that grants access
    to the current user only (owner SID; no Everyone, no
    Authenticated Users), and remote clients are refused
    (`PIPE_REJECT_REMOTE_CLIENTS`);
  * the first instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`,
    so a pipe another process created first under the same name is
    `AddrInUse`, not joined (pipe squatting);
  * if `interprocess` cannot set these, the implementer uses
    `windows-sys` for the listener (in `pathlamp-platform` only) or
    stops and reports; it does not ship a pipe open to every user.
* **Tests that only run on Windows** are `#[cfg(windows)]` (in
  `pathlamp-platform`, the one crate that may say so) or steps of
  `xtask smoke` on Windows. `cargo xtask red` on Linux cannot see them
  fail; the red proof is the orchestrator's Windows CI run of the
  test writer's commit (the job builds the tests; the orchestrator
  adds a temporary step on a CI-only branch to run
  `cargo test -p pathlamp-platform` there if the job does not).
  The orchestrator pushes branches and runs CI; agents do not push.
* `xtask smoke` (`xtask/src/smoke.rs`, `steps(windows)`) runs
  one-shot invocations today; the server step (serve in the
  background, `ctl` twice, wait for exit 0) is new code there.
* **Split roles** (P100): a test writer (criteria 1-3 tests: the
  smoke steps, the `session.list` pipe form, the two `bind` refusals,
  and one more: a second user's connection cannot be tested on a
  runner, so the test reads the pipe's descriptor back with
  `GetSecurityInfo` and checks it grants only the owner), then the
  implementer.
* **Points 4 → 6** (the security descriptor and its test).

## Acceptance criteria

- [x] On the Windows CI job, `cargo xtask smoke` starts `pathlamp serve
      --headless --session smoke --size 80x24`, runs `pathlamp ctl
      --session smoke rpc.ping` and `pathlamp ctl --session smoke
      session.close`, and both succeed over the named pipe; the server
      exits 0.
- [x] `pathlamp ctl session.list` on Windows lists the running
      session with its pipe name under `\\.\pipe\pathlamp-<USERNAME>`.
- [x] `ipc::Listener::bind` on Windows refuses a name longer than
      `max_path_len()` with `InvalidInput`, and a name already served
      with `AddrInUse`, as the Unix form does; a Windows-side test
      covers both.
- [x] `pathlamp-rpc` and `pathlamp` have no new platform condition; the
      `interprocess` dependency (or `windows-sys`) is Windows-only and
      every new crate is in `THIRD-PARTY.md`; `cargo deny check` passes.
- [x] The pipe grants access to its owner only and refuses remote
      clients; a pipe of the same name created first by another process
      is `AddrInUse`; a Windows-side test reads the descriptor back.
- [x] `docs/command-api.md`'s "Socket path" row has a Windows cell
      (orchestrator) and the guide says the pipe is the owner's only,
      as the socket is.

## Execution notes

* **Crates:** pathlamp-platform (ipc, dirs), pathlamp-rpc (listing),
  xtask (`smoke`).
* **Commands:** none (the transport under all of them; `session.list`
  gains a Windows path form).
* **Depends on:** windows (the CI job and `cargo xtask smoke`);
  core/milestone-2 (the socket).
* **Points:** 6 (4 before 2026-12-16).
* **Model:** sonnet (test writer), opus (implementer).

## As built (2026-12-16)

* The Windows `imp` of `ipc` over `windows-sys` (no `interprocess`):
  overlapped message-mode pipes; `shutdown_write` sends an empty
  message, read as end of file; `shutdown_read` a shared flag and
  event that cancels a waiting read; the descriptor from SDDL
  `D:P(A;;FA;;;<user SID>)`, `PIPE_REJECT_REMOTE_CLIENTS`, the first
  instance with `FILE_FLAG_FIRST_PIPE_INSTANCE`; `connect` with
  `SECURITY_IDENTIFICATION`. `ipc::list` lists a runtime directory's
  sockets (pipes on Windows), used by `pathlamp-rpc`.
* `serve` ran into `signals::listen`'s `Unsupported` on Windows and
  exited 1 silently; it now runs without SIGTERM where there are no
  signals (and release 2's silent-exit-error makes such an error said).
* GitHub run 49744095278 (CI-only branch, the workflow as on
  `origin`): the Windows smoke serves over the pipe, `ctl` pings,
  lists `\\.\pipe\pathlamp-<user>\smoke.sock` and closes it;
  the server exits 0. Criteria 1 and 2.
* **Waiting:** criteria 3 and 5 are `crates/pathlamp-platform/tests/ipc_pipe.rs`,
  which the windows job runs only once the workflow change is pushed
  (the `andreaskalin` token has no `workflow` scope). Their red proof
  is a CI run of commit abcb613e with that step.
* Found: `session.rename` unsupported on Windows
  ([windows-session-rename](windows-session-rename.md)); `ctl` does
  not check the pipe server's user
  ([windows-pipe-server-check](windows-pipe-server-check.md)).

## Verified (2026-12-17)

* GitHub run 49880498835 on `main` (f244f9fa): the story's tests pass in the windows job. Ticked.
