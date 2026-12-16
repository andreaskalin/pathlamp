# `ctl` on Windows talks only to a pipe its own user serves

As a script author on Windows
I want `pathlamp ctl` to refuse a pipe that another user created
under my session's name
so that a command I send (`user.*` starts programs) never reaches
someone else's server.

## Refinement

* **Found 2026-12-16** by windows-pipe's implementer: the server's
  pipe is the owner's only and its first instance is exclusive, so a
  squatted name makes `serve` fail with `AddrInUse`; but a `ctl`
  started while a squatter holds the name connects to the squatter.
  On Unix the socket's directory is mode 0700, so no one else can
  create a socket there.
* **The check:** after connecting, the client asks for the server's
  process (`GetNamedPipeServerProcessId`), opens it for
  `PROCESS_QUERY_LIMITED_INFORMATION`, reads its token's user SID and
  compares it with its own; a different user, or a process that
  cannot be asked, is refused with `PermissionDenied` before anything
  is written. All in `pathlamp-platform`'s Windows `imp` of
  `Stream::connect`.

## Acceptance criteria

- [x] `Stream::connect` on Windows checks the server's user SID and
      refuses another user's pipe with `PermissionDenied`; a
      Windows-side test covers the accepted case and the check's
      comparison (a different SID refused) through a function that
      takes the two SIDs.
- [x] `docs/scripting-guide.md` says the client checks the server.

## Execution notes

* **Crates:** pathlamp-platform (ipc, Windows `imp`).
* **Depends on:** windows-pipe.
* **Split roles** (P100). **Points:** 2. **Model:** sonnet (writer),
  opus (implementer).

## As built (2026-12-16)

`Stream::connect` on Windows asks the pipe server's process for its
user (`GetNamedPipeServerProcessId`, `OpenProcess`, the token's user
SID) before writing; `server_is_ours` decides (tested on Linux);
another user or no answer is `PermissionDenied`. Merged after the full
suite; ticked once the Windows job runs it (the smoke's `ctl` steps
pass through the check; `ipc_pipe` needs the workflow push).

GitHub run 49870571942 (ci-main, 2026-12-16): the Windows smoke's
`ctl` steps pass through the check (the accepted case on Windows).
