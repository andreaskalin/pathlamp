# The Windows console gives its size and goes raw and back

As a reader on Windows
I want the terminal taken over and given back whole
so that my shell works as before when pathlamp ends.

## Refinement

* `crates/pathlamp-platform/src/tty.rs`: the Windows `size`, `raw_mode` and
  `discard_input` answer `Unsupported` today. They become calls of the console
  functions of `windows-sys` (there already, for the named pipe).
* Raw mode: input without line, echo and processed input, with window events; output
  with virtual terminal processing. Both old modes come back when the guard is dropped.
* The console handles are opened by name (`CONIN$`, `CONOUT$`), since standard input
  may be a pipe with the document.
* A console that cannot process virtual terminal sequences keeps the refusal of today.

## Acceptance criteria

- [x] In a pseudo-console on the Windows runner: the size is the one it was made with;
      after raw mode is dropped, also by a panic, both modes are as before.
- [x] Without a console every function says so with an error and changes nothing.
- [x] Linux and macOS behave as before.

## Execution notes

* **Crates:** pathlamp-platform. **Split roles** (P100).
* **Red on Windows:** a test that runs only there is shown to fail by a run of the
  `windows` job on the red commit; `xtask red` on Linux covers the platform-free ones.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

* Red on Windows only (`red:` commit): `crates/pathlamp-platform/tests/console_modes.rs`:
  the size of a 97x31 pseudo-console, both modes back after a drop and after a panic.
  Each test starts the test executable again in the pseudo-console; the child sets
  shell modes first (cooked input, output without virtual terminal processing).
* Raw is asserted as: line, echo and processed input off; virtual terminal input and
  window input on; processed output and virtual terminal processing on. Nothing is
  said about `DISABLE_NEWLINE_AUTO_RETURN` or quick edit.
* Guard (`test:` commit, Windows only, passes today): a detached process gets an
  error from `size`, `raw_mode`, `open_input` and `discard_input`.
* Not tested: the refusal of a console without virtual terminal processing (there is
  none to test with), `size` with standard output redirected, raw mode taken twice.
* `lifecycle` enters raw mode through crossterm, not through `tty::raw_mode`; on
  Windows crossterm turns line, echo and processed input off and sets neither virtual
  terminal input nor window input. No test here covers that; windows-viewer must.
* Never run: there is no Windows machine. Types are checked with clippy for
  `x86_64-pc-windows-msvc`. Unsure: that `portable-pty`'s pseudo-console asks only for
  the cursor (`ESC [ 6 n`, answered by the test) before the child's output, and that
  a child started by it has console standard handles.

## Implementer's notes

* Raw mode's logic (which flags, both modes back, the first change undone, a refusal
  as `Unsupported`) is `console::RawMode` over a trait, tested on every system with a
  console of our own; `tty.rs` has only the calls.
* Windows sets an input mode that it refuses, and then gives the error
  (`SetConsoleInputModeImpl` in microsoft/terminal, for old programs' sake). So both
  modes are written back when either change fails.
* The refusal is error 87 (`ERROR_INVALID_PARAMETER`) from `SetConsoleMode`; any other
  error is passed on as it is.
* `DISABLE_NEWLINE_AUTO_RETURN` is on as well: by Microsoft's page the last cell of the
  screen can otherwise not be written without scrolling, and a Unix's raw mode does not
  translate newlines either. Quick edit and mouse input are left as they are.
* `size` on Windows is the window's wherever standard output goes, so it no longer fails
  there: `pathlamp FILE` gets past the call that gave today's refusal (`viewer::run`).
* `lifecycle` cannot simply change to `tty::raw_mode`: on a Unix that is standard
  input's, while crossterm falls back to `/dev/tty` when standard input is a document.
* Type-checked only for Windows: `size`, `discard_input`, `GetConsoleMode` and
  `SetConsoleMode`.

**Verified (orchestrator, 2026-12-24):** every red commit fails: seven by `xtask red` on
Linux, the ones that only Windows can show in runs 51660613076, 51663552025, 51665767658,
51665771375, 51665776057 and 51673421755. All tests of the console, the capabilities and
the viewer pass on GitHub's Windows (run 51665763716). Full `xtask ci` passed on Linux
(950 groups of tests). On an Intel Mac the tests of pathlamp-platform, pathlamp-term and
pathlamp-ptytest and the binary's terminal tests passed, 634 (run 51673401290). The
orchestrator read the diffs; no other review. One writer and one implementer had two
stories at a time, in one branch, since they had to be merged together.
