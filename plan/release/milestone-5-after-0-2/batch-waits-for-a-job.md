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

- [ ] `search.tree` and then `job.wait` in one batch give the job's result, every time; `timeout_ms` is kept, and an unknown
      job is the error it was.
- [ ] The files that the job left out are said on standard error before the batch ends.
- [ ] The documentation of `job.wait` and the scripting guide say what holds in each mode.

## Execution notes

* **Crates:** pathlamp-core, pathlamp. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.
