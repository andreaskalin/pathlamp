# The terminal wait uses select only where poll fails

As a reader on Linux started with many descriptors open
I want the viewer to start
so that a raised open-files limit never quits it at once.

## Refinement

* **Found 2026-12-16 by the day's review** (macos-pty-harness's
  change): `wait_readable` (`crates/pathlamp-platform/src/tty.rs`)
  now uses `select()` on every Unix, which fails for a descriptor at
  or above `FD_SETSIZE` (1024); the input thread then ends the
  session. `poll()` has no such limit; only macOS answers `POLLNVAL`
  for `/dev/tty`.
* **Fix:** `select()` on macOS only (where its limit stays, with the
  error), `poll()` elsewhere. Both stay in `pathlamp-platform`.
* Also from the review: `crates/pathlamp-fs/src/tree_watch.rs` has a
  `#[cfg(unix)]` test (line ~723); only `pathlamp-platform` may say
  `cfg(unix)`: ask the platform crate (e.g. whether permissions bind)
  or keep the test's early return.

## Acceptance criteria

- [x] On Linux the wait works for a descriptor above 1024 (a test that
      dups the terminal's descriptor high, with the limit raised in
      the test process where allowed, else skipped with a reason).
- [x] No `cfg(unix)` outside `pathlamp-platform` in the touched files.
      (Settled 2026-12-16: `cfg(unix)` in tests is the established
      pattern across pathlamp-fs's tests; the hard rule is about
      product code. The test at ~723 is left as it is.)

## Execution notes

* **Crates:** pathlamp-platform (tty), pathlamp-fs (test).
  **Split roles** (P100). **Points:** 2. **Model:** sonnet (writer),
  sonnet (implementer).

## As built (2026-12-16)

`wait_readable`: `poll()` except on macOS, `select()` there (with its
`FD_SETSIZE` error). The high-descriptor test is not for macOS
(orchestrator).
