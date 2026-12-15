# The macOS job's second pass of test assumptions

As a maintainer
I want the last test mistakes out of the `macos` job
so that what still fails there is the watcher, the clipboard and the
PTY harness, each planned.

## Refinement

* **Found 2026-12-14** in GitHub run 49359144239 (job `macos`), after
  term 5's macos-test-assumptions:
  * `crates/pathlamp-tui/tests/back_to_the_row.rs`
    (`back_after_goto_shows_the_row_and_line_of_the_place_in_a_joined_paragraph`,
    line 74) compares `/var/…` with the canonical `/private/var/…`:
    canonicalise the temporary directory before building the expected
    value, as macos-test-assumptions did.
  * `crates/pathlamp/tests/file_list.rs`
    `back_to_the_list_then_down_and_enter_opens_the_second_file`
    (line 168): the second file is never shown. Find whether it is the
    PTY harness on macOS (then it moves to term 5's macos, say so) or
    the test.
  * `crates/pathlamp-tui/tests/file_finder.rs`
    `a_walk_event_published_while_the_accept_is_refused_is_not_a_quiet_turn`
    (line 551): the accept of `zzzzq` was not refused (`Ok({})`) on
    the runner. Find whether the test assumes the walk is still running
    (a race the slower runner loses) or pathlamp answers wrongly; a
    product bug is stopped and reported.
* Only the GitHub `macos` job can show it; start it on demand after
  merging.

## Acceptance criteria

- [x] `back_to_the_row` compares canonical paths and passes on Linux.
- [x] The cause of the `file_list` and `file_finder` failures is named
      in "As built", and each is fixed here or moved to the story that
      owns it.
- [x] `cargo xtask ci` passes on Linux.

## Execution notes

* **Crates:** pathlamp, pathlamp-tui (tests).
* **Points:** 2.
* **Model:** sonnet.

## As built

* **`back_to_the_row`**: the test compared the path it wrote
  (`/var/…`) with the canonical one pathlamp reports
  (`/private/var/…`). `viewing` now canonicalises the path.
* **`file_finder` `a_walk_event_published_while_the_accept_is_refused…`
  (the test, not the product)**: `refused_while_walking` typed `zzzzq`
  and accepted at once. With many files (5000) `search.files` answers
  with a scoring job's handle, and by design the finder keeps the list
  it has (the walked files so far) until the job's `search.finished`
  arrives (`prompt/finder.rs`, `Finder::take`). An accept before that
  follows a row of the old list, so it returned `Ok({})`. On Linux the
  job usually finishes before the test's accept; the slower macOS
  runner loses that race. The helper now turns the loop until the
  list is the empty one of `zzzzq` before it accepts. Not reproduced
  on Linux (one CPU, with busy loops on it, 5 runs): the window is
  narrow there. Observation for the orchestrator, not changed: a
  user pressing Enter in that window accepts a stale row; this is the
  documented behaviour of the finder, so it is not filed as a bug.
* **`file_list` `back_to_the_list_then_down_and_enter…`**: the cause
  could not be named from the code, and not reproduced on Linux (40
  runs on one CPU under load). What the test did not wait for:
  after `j` it sent Enter at once, though nothing showed that `j` had
  moved the cursor to the second entry. The test now waits (by
  `view.info`) for the cursor on the second row before Enter, so every
  key is observed before the next. If it still fails on macOS, the
  cause is the PTY harness there (key delivery to the child), and it
  moves to term 5's macos milestone.
* **Verified and merged 2026-12-15** on Linux (`cargo xtask ci`,
  `cargo xtask red --allow-none`). The `macos` job has not run on it
  yet: if `file_list` still fails there, it moves to term 5's macos.
* **The macOS job, 2026-12-15** (GitHub run 49486903909 on c31e940a):
  `back_to_the_row` and `file_finder` pass; `file_list` fails at the
  new wait ("the cursor never reached b.txt"): the PTY harness on
  macOS, moved to term 5's macos ("Taken over 2026-12-15").
