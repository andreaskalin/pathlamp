# Foreground tests take turns

As a maintainer
I want the foreground-program tests of one test binary to run one at
a time
so that one test's restored signal handling cannot kill another's.

## Refinement

* **Found** on 2026-10-30: `crates/codeless-core/tests/user_foreground.rs`
  was killed by SIGINT twice (an agent's run from a background shell,
  and the baseline of a `cargo mutants` run), and passed when rerun
  alone. `an_interrupt_meant_for_the_program_does_not_end_codeless`
  runs a program that sends SIGINT and SIGQUIT to its parent, the test
  process, relying on codeless ignoring them while a foreground
  program runs. Whether a signal is ignored is the process's, and the
  tests run in parallel threads: when another foreground test of the
  same binary restores the handling first, the signal ends the whole
  binary. mutants-gaps added two foreground tests to the file, which
  made it likelier.
* codeless runs one foreground program at a time (one terminal), so
  this is a test isolation bug, not a product one. Make the tests in
  that file that run a foreground program take turns (a `static`
  `Mutex` as in `codeless-term/src/input/mod.rs`'s `PAUSING`), and
  check for other test binaries with the same pattern (grep for
  `kill -INT`, `kill -QUIT`, `run_fg`).
* Show the race before the fix, if it can be shown reliably (for
  example many runs of the binary, or `--test-threads` high, under
  `taskset -c 0`); if it cannot, say so in "As built" and give the
  number of runs that pass after the fix.
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] The foreground tests of `user_foreground.rs` (and any other file
      found) cannot run at the same time; 50 runs of the binary
      pinned to one CPU pass.

## Execution notes

* **Crates:** codeless-core (tests only).
* **Depends on:** mutants-gaps (ext 1).
* **Model:** sonnet.
