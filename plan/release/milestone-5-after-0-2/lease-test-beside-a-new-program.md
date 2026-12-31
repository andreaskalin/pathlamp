# The test that takes a lease waits for a program that is being started

As the orchestrator
I want the tests of leases to pass while other tests start programs
so that a red run means something.

## Refinement

* **Found 2026-12-31** in a red check of the 0.5 session: `files_whose_leases_are_kept_are_waited_for_together` (`crates/pathlamp-platform/src/regular.rs`) failed once in its helper `lease`: `fcntl(F_SETLEASE)` answered EAGAIN.
* **Cause, by reading:** a write lease is refused while anybody else has the file open. A test beside it that starts a program forks, and until the new program runs, that process has every open file of the tests too, the leased one among them.
* **Settled:** the helper asks again while the answer is EAGAIN, for ten seconds at the most. The viewer takes no leases, so nothing of it is touched.

## Acceptance criteria

- [x] With programs started all the time beside it, the test passes many times in a row; without the mend it fails.

## Execution notes

* **Crates:** pathlamp-platform (a test's helper only; no red commit, `--allow-none`).
* **Points:** 1. **Model:** opus (the orchestrator).

**Verified 2026-12-31:** with six threads that start programs beside it (a probe, not kept) the helper was refused 6 of 400 times before, and 0 of 20,000 after.
