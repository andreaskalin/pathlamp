# Ctrl-Break gives the Windows console back

As a reader on Windows
I want my shell back whole when I press Ctrl-Break
so that I do not have to close the window.

## Refinement

* **Found 2026-12-24** by the implementer of windows-viewer, read in the code and in
  Microsoft's documentation, not seen: in raw mode Ctrl-C is a key, but Ctrl-Break is still
  a signal. Its default ends the process at once, with raw mode on, the alternate screen
  shown and the mouse reported.
* On a Unix the signals that end pathlamp (`lifecycle::guard`) restore the terminal first
  and run the clean-ups. The same is to happen here: a handler of
  `SetConsoleCtrlHandler`, as `tty::output_sequences` has one for printed output. The
  closed window, a log-off and a shutdown come the same way.
* The handler runs on a thread of its own, and Windows waits only some seconds for it.

## Acceptance criteria

- [x] In a pseudo-console on the Windows runner: Ctrl-Break in the viewer ends it, and the
      console's modes, the shell's screen, the cursor and the mouse are as before.
- [x] The control pipe is gone afterwards, and the exit status says it was interrupted.
- [x] Ctrl-C stays a key; a program the viewer has handed the terminal to gets its own.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-term. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). After windows-viewer.

## As built (2026-12-25)

* One control handler per process (`pathlamp-platform`, `signals.rs`), which follows
  `answer_console_event`; `tty::output_sequences` uses it too. In the viewer it hands the
  event, as `SIGINT`, `SIGHUP` or `SIGTERM`, to the thread that receives the signals on a
  Unix (`signals::listen`, `lifecycle::guard`), waits four seconds and then ends the process
  itself. A headless server and printed output leave the events to Windows, as before.
* On every system: once the process is ending, a thread that enters, leaves or panics as the
  owner of the terminal waits for the end. Before, it could take the terminal again or exit
  first with another status.
* On Windows only (`signals::END_LIMIT`): when a frame has held the lock for two seconds, the
  terminal is given back past it, what else would write there is dropped, and once the frame
  is over the terminal is given back once more. A Unix waits without a limit, since a terminal
  that is not read takes nothing past the lock either. The forced end is tested on Linux, with
  a limit set by the fixture (`crates/pathlamp-term/tests/ending.rs`).

**On Windows (orchestrator, 2026-12-25):** red in run 51758569778; passed in eleven rounds of
eleven in run 51764445294. An opus review with random signals against a pseudo-terminal
found five faults in the forced end, mended; the forced end is for Windows only.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed; full `xtask ci` passed on 3def2bd6,
where the day's stories were merged together.
