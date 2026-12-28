# An interrupt from outside gives the terminal back

As a reader whose viewer is ended by another program
I want my shell to look and behave as before
so that I need not type `reset` blindly.

## Refinement

* Found on 2026-12-27 by the review of pictures-in-the-viewer; older than it.
  `kill -INT` to the viewer ends it at once, and the terminal keeps the alternate
  screen, the raw mode and the mouse. `SIGTERM` and `SIGHUP` give it back.
* Ctrl-C typed in the viewer is a key there (raw mode) and is not touched by this.
* The signal thread of `pathlamp-term` (`lifecycle.rs`) receives `SIGTERM` and `SIGHUP`;
  `SIGINT` can be received beside them and end with 128 plus its number, 130. `SIGQUIT` is
  asked for by those who want a core dump: the terminal is given back, and then the
  default action follows.
* While a program runs in the foreground (`user_foreground`), pathlamp ignores both, on
  purpose (`signals::ignore_interrupts`): that stays as it is.
* The gits that still run are ended as well (`end_listed`, git-waits-on-a-pipe): after SIGINT from outside the viewer leaves one behind, and
  after Ctrl-\ (SIGQUIT) `run` does. Found by that story's review.
* `pathlamp render` and other one-shot commands have no terminal to give back: they end as
  today.
* **Settled 2026-12-27, when the tests were written:** `serve --headless` receives SIGQUIT as well, or it would leave a git behind. A SIGINT or SIGQUIT that is ignored
  when pathlamp starts (a background job of a script) stays ignored, in the viewer as in `run` and `serve`. That a suspended viewer ends when it is continued holds already.

## Acceptance criteria

- [x] `SIGINT` from outside: the terminal is as before the start, and the exit code is 130.
- [x] `SIGQUIT` from outside: the terminal is as before, and the process ends by that signal.
- [x] Ctrl-C as a key, and both signals while a foreground program runs, are as before.
- [x] A viewer that is suspended when `SIGINT` comes ends when it is continued, and writes nothing on
      the shell's screen.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-platform; tests on a PTY in the binary.
* **Depends on:** pictures-in-the-viewer, whose mends touch the same thread.
* **Split roles** (P100). **Points:** 1. **Model:** opus.

**Verified 2026-12-28:** the red commits are proven. Two rounds of review with signals in every order, idle and under load; the first found a viewer left stopped when a
SIGCONT follows a SIGTSTP within 20 ms, mended with a test: the last one sent decides. Full `ci` at d715c0ea: passed, 13,345 tests. Stress on one CPU: ten rounds of the signal
and PTY tests; of the terminal crates 9 of 10, one test took a line before all of it was written (mended, 100 of 100), then three more rounds passed.
Accepted: `fg` takes 20 ms longer; a SIGCONT in the microseconds before the stop can be lost (2 of 1,200 aimed at it). macOS is only compiled and linted here: it needs the CI.
