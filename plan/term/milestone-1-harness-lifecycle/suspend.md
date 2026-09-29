# Suspend and resume

As a keyboard user
I want Ctrl-Z to suspend codeless like any other terminal program
so that I can drop to the shell, run a command, and come back to
exactly where I was.

## Refinement

* Command `term.suspend` runs the suspend sequence from research
  section 2 in order: pop kitty keyboard flags, disable mouse,
  bracketed paste and focus reporting, show the cursor and reset SGR,
  leave the alternate screen, disable raw mode, flush, then stop the
  process. It reuses `lifecycle`'s restore primitives rather than
  duplicating them.
* Raw mode clears ISIG, so Ctrl-Z is read as a key event (0x1A, or
  `CSI 122;5u` under the kitty keyboard protocol), not delivered as
  `SIGTSTP`. The key handler calls `term.suspend`, the same path a
  script can call over the socket.
* To actually stop, use `signal_hook::low_level::emulate_default_handler`
  or send `SIGSTOP` to the whole process group (as Helix does,
  referencing signal-hook #132), never `raise(SIGTSTP)` directly while
  our own handler is installed — that just re-enters our handler.
* On `SIGCONT`: enable raw mode, re-enter the alternate screen,
  re-enable the modes that were disabled, re-query the terminal size,
  clear and do a full redraw. This runs identically whether `SIGCONT`
  follows our own suspend or arrives unsolicited (for example after an
  external `SIGSTOP`), so resume is idempotent.
* No-job-control refusal: when codeless is the direct command of a
  multiplexer pane (for example `zellij run -- codeless`), there is no
  shell to return to and suspending would freeze the pane. Detect this
  by checking whether the process is its own session leader, or
  whether its parent is not a job-control shell, and refuse
  `term.suspend` with a clear error instead of stopping. This
  detection is inferred in the research, not verified against a real
  zellij pane; verifying it against the harness (spawning codeless as
  a pane-equivalent child with no controlling shell) is part of this
  story.
* The shell restores its own termios on `fg`; codeless must not assume
  its raw-mode settings survived and must re-enable them explicitly on
  resume rather than trusting prior state.

## Acceptance criteria

- [x] Harness test: sending SIGTSTP to the child (simulating the
      suspend key path) is followed by the terminal leaving raw mode
      and the alternate screen, observed on the modelled screen.
- [x] Harness test: sending SIGCONT afterwards restores raw mode, the
      alternate screen, and produces a full redraw.
- [x] Harness test: sending SIGCONT with no prior suspend does not
      corrupt the screen (idempotent resume).
- [x] `term.suspend` is registered and callable as a command. (Reaching
      it through `codeless ctl` against a headless session moved to
      core/milestone-2 `ctl-client`: there was no `ctl` yet.)
- [x] When the harness spawns codeless with no job-control parent,
      `term.suspend` returns error code 1004 (unavailable) instead of
      stopping the process.

## Execution notes

* **Crates:** codeless-term, codeless-platform (signals), codeless-core
  (command registration).
* **Commands:** term.suspend.
* **Depends on:** lifecycle, pty-harness.
* **Model:** opus.
