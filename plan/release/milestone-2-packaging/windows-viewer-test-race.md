# The tests of the Windows viewer do not catch it between two drawings

As the maintainer
I want the job `windows` to fail only when something is wrong
so that a release is not held up by its own test.

## Refinement

* **Found 2026-12-25** in the run of the tag `v0.2.0` (51855329441): the job `windows` failed at
  `a_resize_lays_the_document_out_again` (`crates/pathlamp/tests/windows_viewer.rs`), and nothing
  was published. The same commit had passed an hour before.
* The test waited until the document was shown and then read the screen once more, which was
  empty: the screen is drawn again shortly after the start.
* **Shown on GitHub's Windows** by running the file again and again for 15 minutes: the tests of
  the tag failed in 25 of 439 runs, always at one of the two such places; with what is to be seen
  waited for, 0 of 374 (runs 51857292086 and 51857295866). The viewer always came back.

## Acceptance criteria

- [x] No test of the file reads the screen again and expects something on it without waiting.
- [x] Some hundred runs on GitHub's Windows without a failure.

## Execution notes

* **Crates:** pathlamp (tests). **Split roles:** none.
* **Points:** 1. **Model:** opus (the orchestrator).

**Verified (orchestrator, 2026-12-25):** by the runs above; clippy for Windows and fmt pass. The
file is empty on other systems.
