# Ctrl-C in a program pathlamp started does not end pathlamp on Windows

As a reader on Windows
I want Ctrl-C to reach only the program I am in
so that the viewer is there when I come back.

## Refinement

* **Found 2026-12-25** by the review of the Windows viewer's merge (31f5db72), by reading.
* While a program has the terminal, Ctrl-C is a signal again and goes to every process of
  the console. On a Unix pathlamp ignores it (`signals::ignore_interrupts`); on Windows
  that function answers `Unsupported`, the answer is dropped (`commands/user.rs`), and
  pathlamp ends, with the program and the shell left reading the same console.
* A handler function that answers "handled" while the program runs. Not
  `SetConsoleCtrlHandler(NULL, TRUE)`: the program would inherit it. Shares its handler
  with windows-ctrl-break: do that one first or both together.

## Acceptance criteria

- [x] On the Windows runner: a program in the foreground gets Ctrl-C and goes on, then
      ends, and the viewer is drawn again.
- [x] A program that does not handle Ctrl-C is ended by it, and the viewer comes back.
- [x] Ctrl-C afterwards is a key in the viewer, as before.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). Before 0.2.0.

## As built (2026-12-25)

* `signals::ignore_interrupts` works on Windows: while its guard is held the handler of
  windows-ctrl-break (that story's file has the design) swallows Ctrl-C and Ctrl-Break.
  `commands/user.rs` needed no change but a comment.
* Windows starts a thread in each process for one Ctrl-C, and pathlamp's may come after the
  program it ended is seen to be gone. So in the viewer Ctrl-C is still the program's for a
  second after it (`signals::terminal_user`, tested on every system). Ctrl-Break never is:
  it is the reader's way to end the viewer. Without a viewer both end pathlamp at once.

**On Windows (orchestrator, 2026-12-25):** the tests failed on the red commits (run
51758569778) and passed in eleven rounds of eleven (run 51764445294). A window for
Ctrl-Break too, tried in between, kept the reader's own press from ending the viewer (run
51763045066).

**Verified (orchestrator, 2026-12-25):** `xtask red` passed; full `xtask ci` passed on 3def2bd6,
where the day's stories were merged together.
