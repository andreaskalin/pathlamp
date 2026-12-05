# The tree watcher's window tests do not race the clock

As a maintainer
I want the tree watcher's window rule tested without wall-clock timing
so that a loaded machine does not fail the suite.

## Refinement

* **Found 2026-12-05** by the pane-rows implementer under load (three
  builds at once): `ten_writes_within_a_window_are_one_report_modified`
  (`crates/codeless-fs/tests/tree_watch.rs`) failed twice, then passed.
  It assumes ten writes land in one `DEBOUNCE` window (100 ms); when
  they span two, the watcher rightly reports `modified` twice.
  `a_file_created_and_removed_within_a_window_is_not_reported` has the
  same race (a create and a remove in different windows are reported).
* The window rule (one report per path per window, the last kind
  winning, created-and-removed is none) is tested on the watcher's
  window logic directly, with the fake backend tree-watcher's unit
  tests use and events fed in one window by construction. The
  integration tests keep real files but assert only what holds whatever
  the windows: ten writes give one or more `modified` and never
  `created` or `removed`; a fleeting file gives nothing or a
  `created` followed by a `removed`, never a lone `created`.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] Unit tests of the window rule feed events into one window by
      construction and pass under `cargo xtask stress --packages
      codeless-fs`.
- [ ] The two integration tests pass with the watcher's window forced
      to split (a test that sleeps past `DEBOUNCE` between writes).

## Execution notes

* **Files:** `crates/codeless-fs/src/tree_watch.rs` (tests, perhaps a
  test seam for the window), `crates/codeless-fs/tests/tree_watch.rs`.
* **Before** ext 4 tree-watch-overflow (same file).
