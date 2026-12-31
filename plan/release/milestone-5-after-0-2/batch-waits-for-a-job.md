# A batch of `pathlamp run` can wait for a job

As a writer of scripts
I want `job.wait` in `pathlamp run --batch` to wait for the job
so that a batch written beforehand can search and get the result.

## Refinement

* **Found 2026-12-27** by the tests of tags-and-ignores-in-bounds; older. In `run --batch`, `job.wait` for a job that is
  running is the error "job.wait needs a socket connection to wait on", so whether a batch gets the result of its
  `search.tree` depends on how fast the job is. `docs/command-signatures.md` says that in `pathlamp run` the process
  waits, which is so for `--wait` alone. A batch must now ask `job.status` again and again, which it cannot when it
  is written beforehand.
* **Proposed:** in `run --batch`, which has no main loop that others wait for, `job.wait` waits in the process, with
  `timeout_ms` as on a socket. In a served session it stays as it is.

## Acceptance criteria

- [x] `search.tree` and then `job.wait` in one batch give the job's result, every time; `timeout_ms` is kept, and an unknown
      job is the error it was.
- [x] The files that the job left out are said on standard error before the batch ends.
- [x] The documentation of `job.wait` and the scripting guide say what holds in each mode.

## Execution notes

* **Crates:** pathlamp-core, pathlamp. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-31)

* `job.wait` waits in `pathlamp run --batch` by the same path as `--wait` (`Session::wait_job`), also in an array; on a socket nothing changed, and an array there still gives 1004, whose text is now true wherever it is said.
* At the end of the input the reports that have come are taken in (`Session::take_last_reports`), so that what a job left out is said also after a wait that timed out. It waits for no job and runs no follow-up.
* The guide says that only the job of the first line has a number known beforehand.
* `red` proven for 67247c4b2, 6f86a886b and d9d60d2d4.
* **Verified:** a fresh review ("join it"; 600 jobs with waits of 0 to 10 ms, none lost; 20,000 lines sent during a wait answered in order; signals and a closed output as with `--wait`), whose small findings are mended.
* **Known limits:** when a walk still runs as the input ends, the line that counts further files left out is not said. A signal in the middle of an array: see "Bugs to triage".
