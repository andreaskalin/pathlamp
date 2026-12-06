# The reload-watch debounce test does not race the clock

As a maintainer
I want the "three rapid writes post once" test not to depend on the
writes landing within one debounce window
so that a loaded or pinned run does not fail it.

## Refinement

* **Found 2026-12-05** in commit-show's stress run (1 of 10 runs):
  `three_rapid_writes_post_once_and_a_later_write_posts_again`
  (`crates/codeless-core/tests/reload_watch.rs` line 58): "the three
  writes made more than one post". Pinned to one CPU, the three writes
  can span two windows, and two posts are then right. The same class
  as tree-watch-window-flaky.
* Test the debounce rule without wall-clock timing (feed events into
  one window by construction, as tree-watch-window-flaky does for the
  tree watcher), and keep the file-based test to what holds whatever
  the windows (at least one post, and a later write posts again).
* **Split roles:** none (the main loop's code is not changed, only its
  tests; if the code needs a seam, then yes). **Points:** 2.
  **Model:** sonnet.

## Acceptance criteria

- [ ] The debounce rule is tested by construction and passes 50 runs
      pinned to one CPU.
- [ ] `cargo xtask stress` passes the reload-watch tests every run.

## Execution notes

* **Files:** `crates/codeless-core/tests/reload_watch.rs`, perhaps a
  test seam in `crates/codeless-core/src/watch.rs`.

## As built

* The debounce rule already had a by-construction test: `coalesce` in
  `crates/codeless-fs/src/watch.rs` is a pure step, tested without a
  clock in `crates/codeless-fs/tests/watch.rs` (batches, window edge,
  non-sliding window, property tests). No production change, no seam,
  so no `red:` commit.
* `three_rapid_writes_post_and_a_later_write_posts_again` in
  `crates/codeless-core/tests/reload_watch.rs` now asserts only what
  holds whatever the windows: at least one post, then (after draining
  any second window's post) a later write posts again.
* Not changed (outside this story's files): the same race exists in
  `three_writes_within_the_window_are_one_report_and_a_later_write_another`
  in `crates/codeless-fs/tests/watch.rs`.
