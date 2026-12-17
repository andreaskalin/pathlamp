# A socket where a lock file should be is no lock file on macOS

As a reader starting a viewer on macOS
I want a stray socket at `<session>.lock` to count as no lock file
so that binding a session never fails on it.

## Refinement

* **Found 2026-12-16** by GitHub run 49739070710 (job `macos`):
  `crates/pathlamp-platform/tests/ipc_lock.rs`
  `a_socket_file_at_the_lock_file_is_no_lock_file` (line 386):
  `Listener::bind` fails with error 102, "Operation not supported on
  socket" (`EOPNOTSUPP`).
* **Why:** `lock_state` in `crates/pathlamp-platform/src/ipc.rs`
  opens the lock file before it checks it is a regular file. Opening a
  socket is `ENXIO` on Linux, which is mapped to `Lock::Absent`;
  macOS answers `EOPNOTSUPP`, which is returned as an error.
* **Fix:** `EOPNOTSUPP` from the open is `Lock::Absent` too (or check
  the type with `symlink_metadata` before opening).

## Acceptance criteria

- [x] A unit test feeds `lock_state`'s open error mapping both errors
      (red first), and the test above passes in the `macos` job.

## Execution notes

* **Crates:** pathlamp-platform. **Split roles** (P100).
* **Points:** 1. **Model:** haiku (writer), sonnet (implementer).

## As built (2026-12-16)

`open_means_no_lock_file` (NotFound, ENXIO, EOPNOTSUPP) used by
`lock_state`. Merged after `ci --affected`; ticked once the `macos`
job passes `ipc_lock`.

## Verified (2026-12-17)

* GitHub run 49880498835 on `main` (f244f9fa): the story's tests pass in the macos job. Ticked.
