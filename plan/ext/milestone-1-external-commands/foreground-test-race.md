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

## As built

* **Cause confirmed** by reading `ignore_interrupts`
  (`codeless-platform/src/signals.rs`): each guard saves the current
  `SIGINT`/`SIGQUIT` action and puts it back on drop. Two guards alive
  at once in one process nest wrongly: the first saves the default,
  the second saves "ignored"; when the first drops it restores the
  default while the second program is still running, and its
  `kill -INT $PPID` ends the test binary. Test isolation only, as the
  story says; the platform's own `tests/foreground.rs` already takes a
  `SIGNALS` lock for the same reason.
* **Race shown before the fix:** not with the default thread count
  under `taskset -c 0` (one test thread: 0 of 100 runs failed), but
  with `--test-threads=16` under `taskset -c 0`, each run in its own
  session: 12 of 50 runs killed. No deterministic test is possible
  (it is a timing race between tests), so there is no `red:` commit;
  the fix is an ordinary commit.
* **Fix:** a `static FOREGROUND: Mutex<()>` in
  `crates/codeless-core/tests/user_foreground.rs`, whose guard the
  `Config` fixture holds for its lifetime (poisoning ignored), so every
  test of the file takes its turn. Other test binaries checked (grep
  for `kill -INT`, `kill -QUIT`, `run_fg`, `Handover`, `ignore_interrupts`):
  only `codeless-platform/tests/foreground.rs`, which is locked
  already; `codeless-ext` only declares the mode.
* **After the fix:** 50 of 50 runs pass pinned to one CPU with the
  default thread count, and 50 of 50 with `--test-threads=16`.

## Execution notes

* **Crates:** codeless-core (tests only).
* **Depends on:** mutants-gaps (ext 1).
* **Model:** sonnet.
