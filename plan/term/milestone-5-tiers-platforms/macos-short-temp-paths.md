# The tests' sockets and homes fit macOS's temporary directory

As a developer
I want tests that make sockets and homes under `$TMPDIR` to work
with macOS's long `/var/folders/…/T/`
so that the `macos` job tests behaviour, not path lengths.

## Refinement

* Found in GitHub run 49739070710 (2026-12-16), job `macos`; sorted in [notes](notes.md), "GitHub run 49739070710".
* `tier_c.rs` `the_same_keys_leave_the_cursor…`: "path must be
  shorter than SUN_LEN" for `…/cl-tier-c-keys-vt100-…/pathlamp/k1.sock`.
* `pathlamp-ptytest` `harness.rs`
  `the_child_sees_exactly_the_documented_environment` and
  `startup_budget.rs` `the_conditions_are_printed_and_the_home_is_isolated`:
  `HOME=…/pathlamp-ptyte is not a directory`: the home path printed
  is cut. Find where (the screen is 80 columns, a row may cut it;
  then the test reads the screen and the fix is the test's), and
  whether the harness itself cuts anything.
* `user_foreground.rs` (5 tests) time out after 20 s with the viewer
  on screen; read whether its user command's socket path is too long
  too (the same `$TMPDIR`), before treating it as a harness bug.
* **Fix:** short scratch roots for sockets (as macos-test-assumptions
  did for others), and tests that do not read a value a screen row can
  cut. No product change unless the reading finds one (then stop and
  report).

## Acceptance criteria

- [x] The tests named above pass in the `macos` job (or the ones
      that are not path lengths have their own story, named here).

## Execution notes

* **Crates:** pathlamp, pathlamp-ptytest (tests). **Points:** 3.
  **Model:** sonnet.

## As built (2026-12-16)

* `tier_c`'s scratch roots come from `common::scratch` (short, checked
  for a macOS runner); `harness.rs` and `startup_budget.rs` spawn the
  one test that reads `HOME` 240 columns wide (an 80-column row cut
  it; the harness cuts nothing).
* Reproduced on Linux with a 67-character `TMPDIR` (the runner's plus
  6): all three failed as on macOS before, pass after.
* `user_foreground` is not path length: moved to
  [macos-pty-harness](macos-pty-harness.md).

## Verified (2026-12-17)

* GitHub run 49880498835 on `main` (f244f9fa): the story's tests pass in the macos job. Ticked.
