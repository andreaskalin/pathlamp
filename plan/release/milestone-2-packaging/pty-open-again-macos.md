# The PTY harness opens a terminal although macOS says no the first time

As the maintainer
I want the tests' terminals to open on a busy Mac
so that a release does not stop for a fault that is not pathlamp's.

## Refinement

* **Found 2026-12-25** in `main`'s run 51825672900 (108d807a), job `macos` (Intel), the only one
  of 972 groups of tests that failed: `harnesses_spawn_concurrently_when_the_test_process_has_no_shell`
  (`crates/pathlamp-ptytest/tests/harness.rs`), "failed to openpty: Device not configured"
  (`ENXIO`, 6). A publish waits for that job (P112).
* The harness opens one terminal at a time since macos-pty-harness (term 5, 2026-12-16), but
  only within its process, and terminals are closed at any time. What is likely: a terminal
  that is being closed, here or in another process, is given out again before it is ready. The
  message of 12-16, "Unknown error: -6", was then the same fault.
* `Harness::spawn` tries again, a bounded number of times with a short pause between. The last
  error is the one reported. Nothing in pathlamp itself opens a terminal.

## Acceptance criteria

- [x] A unit test, on every platform: an open that fails a few times and then succeeds gives the
      terminal; one that always fails gives its last error, after the bound.
- [x] On GitHub's Intel Mac the test runs some hundred times beside a copy of itself without
      failing; without the change it fails there, or the story says that it did not.

## Execution notes

* **Crates:** pathlamp-ptytest. **Split roles:** none (a tool of the tests).
* **Points:** 1. **Model:** sonnet. Before 0.2.0.

## Tried on GitHub's Intel Mac (2026-12-25)

The test ran 1,200 times in four loops side by side, 64 terminals each time, on `main` before the
change and with it (runs 51836485209 and 51836489190): no failure in either. So the fault was
**not** brought about, and that the second try helps is likely, not shown: it does if the error
passes within 2 seconds. In CI the test had run beside other tests, on a busier machine. If
"failed to openpty" is seen again with this change in place, the error is one that stays, and the
cause is to be looked for in the number of terminals the machine has open.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed, 1 of 1. `xtask ci --affected`: 769 of
769 groups of tests and every step.
