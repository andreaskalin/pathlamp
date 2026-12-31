# The test with a pipe on standard input does not race on macOS

As the orchestrator
I want `a_viewer_with_a_pipe_on_standard_input_opens_dash` to test pathlamp
so that a red CI run means something.

## Refinement

* **Found 2026-12-24** on macOS 15 arm64: `/bin/sh` said "Interrupted system
  call" for the named pipe and did not start pathlamp. Likely: its open waited for
  the writer in the background and was interrupted when that one ended.
* Corrected on the branch `stdin-pipe-test`: the shell has the pipe open both
  ways and writes itself, so no open waits.

## Acceptance criteria

- [x] 40 runs in a row pass on a macOS arm64 machine.

## Execution notes

* **Crates:** pathlamp (a test only).
* **Points:** 1. **Model:** opus (the orchestrator).

**Merged 2026-12-24,** 41 of 41 on both Intel machine types; GitHub had no arm64 Mac
for it. Ticked when CI on `main` has passed it on arm64.

**Ticked 2026-12-31:** an arm64 Mac has run it since, and it passed each time (the first in run 51777784112, 12-25). The 40 in a row were run on the Intel machines only.
