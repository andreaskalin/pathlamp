# A request in run --batch that reads standard input does not hang

As a script author
I want `pathlamp run --batch` to answer every request
so that my script does not hang.

## Refinement

* **Found 2026-12-23** by the review of stdin-read-on-loop; older.
* `pathlamp run --batch` with a request that reads `path=-` hangs. `batch()`
  in `crates/pathlamp/src/main.rs` holds the lock of standard input, which
  the command then waits for (cause from reading). The requests themselves
  come on standard input, so there is no document there to read.

## Acceptance criteria

- [ ] Such a request is answered with an error at once, and the requests
      after it are answered; `run` without `--batch` is unchanged.

## Execution notes

* **Crates:** pathlamp, pathlamp-core. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.
