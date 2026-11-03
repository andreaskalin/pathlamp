# The flaky reload-window test

As a reader (or a maintainer, for a test)
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **Found 2026-11-03** by tree-sitter-segfault's agent: one `cargo
  xtask ci` run, with the load average about 31 (other agents
  building), failed in `crates/codeless/tests/reload.rs`,
  `three_rewrites_within_the_window_fire_one_event_and_a_later_one_another`:
  a second `doc.reloaded` came where the test expects one. The rerun
  passed.
* A likely cause, not yet shown: the test writes the file three times
  in a row and expects the watcher's 100 ms debounce (`Runtime::new`,
  `watch.rs`) to fold them into one event. On a loaded machine the
  three writes, or the watcher's first notice and the rest, can be
  more than the window apart, and two reloads are then correct
  behaviour. If so, the test is wrong, not the code: it must not
  depend on the writes' timing (for example, assert that the last
  event carries the last text and the revisions only grow, or hold
  the writes inside the window by a means the test controls). If the
  debounce itself misbehaves, fix the code.
* Test first: for a flaky test, the failure made reliable (for
  example, by a delay between the writes) or its rate before and
  after, then the fix. Say what the cause was in "As built".
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] The cause is named in "As built"; the test (or the code) no
      longer depends on how far apart the writes land, and 50 runs of
      `codeless --test reload` pass under load (beside a `cargo build`
      of another worktree, or `cargo xtask stress`'s pinning).

## Execution notes

* **Crates:** codeless (`tests/reload.rs`), possibly codeless-core
  (`watch.rs`).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.
