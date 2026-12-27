# The viewer ends although the terminal takes nothing

As somebody who ends a viewer whose terminal has stopped reading
I want it to end within seconds
so that I need not kill it hard and lose what it does at its end.

## Refinement

* Found on 2026-12-27 by the second look of pictures-in-the-viewer; older than it.
  While a write to the terminal is stuck (Ctrl-S, a stopped multiplexer, a dead connection),
  `SIGTERM` and `SIGHUP` do nothing: the signal thread waits for the lock that the writing
  thread holds (`end` in `lifecycle.rs` of pathlamp-term).
* The way out exists: with a limit, the terminal is given back past the lock (`force_back`),
  and the process ends. Windows has 2 seconds; on Unix `signals::END_LIMIT` is `None`.
* `q` and Ctrl-Z do nothing either then, because the thread that would read them is the one that
  writes. That is left as it is: the signals are the way out.
* A terminal that is only slow must still get whole sequences: the limit is reached by one that
  took nothing, not by a long picture that is on its way.

## Acceptance criteria

- [ ] On a PTY that nobody reads, with a write stuck, `SIGTERM` ends the viewer within 3 seconds with
      exit code 143, and `SIGHUP` with 129; the cleanup at the end has run.
- [ ] The terminal modes (`termios`) are as before the start.
- [ ] With a terminal that reads, slowly too, both signals behave as before, and nothing is cut in the
      middle of an escape sequence.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-term; tests on a PTY in the binary.
* **Depends on:** pictures-in-the-viewer; beside interrupt-gives-the-terminal-back, which touches the same thread.
* **Split roles** (P100), and **stress** before the merge (a timeout). **Points:** 2. **Model:** opus.
