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

## Acceptance criteria

- [ ] On the Windows CI job, `cargo xtask smoke` starts `pathlamp serve
      --headless --session smoke --size 80x24`, runs `pathlamp ctl
      --session smoke rpc.ping` and `pathlamp ctl --session smoke
      session.close`, and both succeed over the named pipe; the server
      exits 0.
- [ ] `pathlamp ctl session.list` on Windows lists the running
      session with its pipe name under `\\.\pipe\pathlamp-<USERNAME>`.
- [ ] `ipc::Listener::bind` on Windows refuses a name longer than
      `max_path_len()` with `InvalidInput`, and a name already served
      with `AddrInUse`, as the Unix form does; a Windows-side test
      covers both.
- [ ] `pathlamp-rpc` and `pathlamp` have no new platform condition; the
      `interprocess` dependency (or `windows-sys`) is Windows-only and
      every new crate is in `THIRD-PARTY.md`; `cargo deny check` passes.
- [ ] `docs/command-api.md`'s "Socket path" row has a Windows cell
      (orchestrator) and `docs/configuration.md` or the guide notes the
      pipe's default permissions.

## Execution notes

* **Crates:** pathlamp-platform (ipc, dirs), pathlamp-rpc (listing),
  xtask (`smoke`).
* **Commands:** none (the transport under all of them; `session.list`
  gains a Windows path form).
* **Depends on:** windows (the CI job and `cargo xtask smoke`);
  core/milestone-2 (the socket).
* **Model:** opus.
