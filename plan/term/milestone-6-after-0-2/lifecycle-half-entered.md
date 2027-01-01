# A terminal taken half way is given back

As a reader
I want my shell back whole also when the viewer fails to start
so that I need not type `reset`.

## Refinement

* **Found 2026-12-25** by the review of the Windows viewer's merge (31f5db72), by reading; it is
  older than that merge and the same on a Unix.
* `viewer.rs` returns on an error from `lifecycle::enter` without `leave`, though `enter`
  asks for it: when a write or the size query fails after raw mode is taken, the terminal
  stays raw.
* `restore` clears `entered` first, so after a failed `give_back` a second `leave` does
  nothing, against the comment on `give_back_raw_mode` ("the next restore tries again").
* **Two more, found 2026-12-25** by the review of ctrl-signals with random signals against a
  pseudo-terminal, both older than that branch:
  * SIGCONT or SIGTSTP and then SIGTERM while the terminal takes no output (a stalled ssh):
    the signal thread waits in `resume` or `on_tstp` for the lock and never reads the
    SIGTERM, so the process does not end even when it could. The ending signals need a
    thread that waits for nothing else.
  * The main thread panics just after `suspend()`, before the signal thread has resumed:
    nothing is restored, `resume` takes the terminal, and the process ends with it raw.

## Acceptance criteria

- [x] An error after raw mode is taken, injected: the modes are back when the viewer has
      ended, and the error is said.
- [x] A `leave` after one that failed tries again; a `leave` after one that did not does
      nothing.
- [x] A pseudo-terminal that is not read, SIGCONT, then SIGTERM: once it is read again, the
      terminal is given back and the process ends with 143.
- [x] `suspend()` followed at once by a panic, repeated: the modes are back each time.

## Execution notes

* **Crates:** pathlamp-term, pathlamp. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet.

## Verification

* 2026-12-31. Of the four faults the first two were still there; the last two had been mended by other stories and got guards. Red `ccfafbfbf`, `e6f6a6a7d`, and after a review `2ce998af3`, `9a4ab4757`.
* The first mend's new try ran in the background too: after a failed giving back `kill %1` left the process stopped, and all sequences were written again after the shell's prompt. Now only what failed is tried again, and only in the foreground.
* A normal start, Ctrl-Z, `fg` and quit write byte for byte what they wrote before (compared by the reviewer in pseudo-terminals).
* Left as it is: raw mode that failed to go off, an end forced past a held lock, and the background, all three at once, can stop the process.
