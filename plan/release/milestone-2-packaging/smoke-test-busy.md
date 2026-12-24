# The flaky xtask smoke test

As a maintainer
I want the full suite to fail only for a fault
so that a red run is worth reading.

## Refinement

* **Found 2026-12-24** in the full run of search-place-mode-off, which does not
  touch xtask: `the_binary_runs_without_a_terminal_on_its_standard_input` in
  `xtask/tests/smoke.rs` failed with "Text file busy (os error 26)".
* The pattern of docs-test-busy: a test writes a script and runs it at once,
  and a child that another thread has just forked holds the script open.
  `xtask/src/smoke.rs` started its binary without `retry_busy`.

## Acceptance criteria

- [x] `xtask smoke` tries a start again that fails as busy, for a step and for
      the server.
- [x] The test's binary run 8 at a time for 25 s: 18 of 7,552 runs failed
      before, none of 6,616 after.

## Execution notes

* **Crates:** xtask. **Split roles:** none: the helper has its tests.
* **Points:** 1. **Model:** opus (the orchestrator).

**Verified (orchestrator, 2026-12-24):** one branch with its neighbours
(cells-without-leading-pipe, front-matter-after-bom, smoke-test-busy): `xtask
red` passed; full `xtask ci` passed. The acceptance tests are unchanged by the
implementer; the diff was read by the orchestrator. `anchor_literal`'s search
and `code_end` stay: a paragraph above a table with definitions and then an
underline still reaches them.
