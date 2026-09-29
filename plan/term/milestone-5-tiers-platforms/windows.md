# Windows, best effort

As a reader
I want codeless to at least build and run on Windows Terminal, even
without suspend
so that a Windows user isn't completely excluded, without codeless
promising more than it can honestly deliver there.

## Refinement

* Windows (Windows Terminal / ConPTY) is best-effort per
  `architecture.md`'s platform table: it must build and pass a smoke
  test, not more. This story does not chase feature parity with Linux
  or macOS.
* No `SIGTSTP` exists on Windows, so `term.suspend` reports error code
  1004 (unavailable) with a clear message on this platform, rather
  than attempting anything — matching `windows`'s row in the
  portability table ("make the key a no-op with a message"). This is
  a platform branch entirely inside `codeless-platform`'s `signals` module;
  the command itself (`term.suspend`) behaves the same everywhere,
  only its platform backend differs.
* The control socket becomes a named pipe on Windows, per
  `command-api.md`'s wire protocol ("a Unix stream socket. On Windows,
  a named pipe"). The `interprocess` crate (0BSD OR Apache-2.0)
  abstracts both transports behind one interface, used from
  `codeless-platform`'s `ipc` module and consumed by `codeless-rpc`, so
  `codeless-rpc` itself stays free of `cfg(windows)`.
* Clipboard on Windows uses `clip.exe`, following the same external-
  command pattern `native-clipboard` already established (not a
  linked library), added as a Windows entry in that story's backend
  selection.
* The `sun_path` length limit that applies to Unix sockets
  (approximately 104-108 bytes, from research section 11) does not
  apply to named pipes, but the equivalent Windows named-pipe naming
  constraints are checked, since `command-api.md`'s socket discovery
  path (`$XDG_RUNTIME_DIR`/`/tmp` based) does not make sense verbatim
  on Windows; `codeless-platform`'s `dirs` module supplies the Windows
  equivalent.
* Out of scope: any Windows-specific UI polish, mouse support beyond
  what already works through crossterm, or fixing anything beyond
  what the smoke test requires — this is explicitly the "no more than
  best-effort" tier.

## Acceptance criteria

- [ ] The project builds successfully on a Windows CI runner with no
      Windows-specific manual steps.
- [ ] A Windows smoke test (real binary, not the Unix-only PTY
      harness) starts codeless, opens a document, and observes basic
      rendered output.
- [ ] `term.suspend` on Windows returns error code 1004 with a message
      stating suspend is unavailable on this platform, verified by a
      Windows-side test.
- [ ] The control socket is reachable as a named pipe on Windows: a
      `codeless ctl` invocation against a `codeless serve --headless`
      instance succeeds over the named-pipe transport.
- [ ] `clip.copy` under policy `native` on Windows invokes `clip.exe`
      with the copied text on its stdin (using a substituted script
      rather than touching the real clipboard).

## Execution notes

* **Crates:** codeless-platform (signals, ipc, clipboard, dirs),
  codeless-term, codeless-rpc (consumes the IPC
  abstraction).
* **Commands:** term.suspend (Windows: unavailable), clip.copy
  (clip.exe backend).
* **Depends on:** term/milestone-1 (lifecycle, suspend), term/milestone-3
  (native-clipboard).
* **Model:** opus.
