# The serve test replaces the socket file only once the server is up

As a developer
I want the test that replaces a server's socket file to wait until the
server has finished binding
so that a slow runner is not a red job.

## Refinement

* **Found 2026-12-17** in GitHub run 50036947085 on `main` (c2c480c2),
  job `linux-glibc`: `crates/pathlamp/tests/serve.rs`
  `sigterm_ends_the_server_whose_socket_file_was_replaced_and_leaves_the_replacement`
  (line 185): exit status 1, not 0. The same commit passed in run
  50277223886.
* **Probable cause (from the code, not reproduced; the log has no
  stderr of the server):** `Server::start` in the test returns once a
  connect succeeds, which it does as soon as `UnixListener::bind` has
  returned. `bind_locked` (`crates/pathlamp-platform/src/ipc.rs`, about
  line 711) then still sets the mode and reads the identity of the file
  by its path. The test renames the file in between, so one of them
  fails with "not found" and `serve` exits 1.
* **Fix:** the test calls `rpc.ping` before it renames the file: an
  answer means that binding is over. The program is unchanged: losing
  the file in that moment is an error it reports.
* **Confirm:** a sleep before `set_permissions` (scratch, reverted)
  makes the test fail every time before the fix, and pass after.

## Acceptance criteria

- [x] The test waits for an answer before it renames the file; with the
      scratch sleep it fails before the change and passes after.
- [x] `serve` passes in the next CI run.

## Execution notes

* **Crates:** pathlamp (tests only; `xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-19)

Cause confirmed: with a scratch sleep of 200 ms before
`set_permissions` the test failed 3 of 3 runs as on the runner (line
185, status 1). With `rpc.ping` before the rename it passed 3 of 3 with
the sleep still in. The sleep is reverted.

## Verified (2026-12-19)

GitHub run 50495106883 on `main` (fb6b4a23): the test passed in `macos`,
`linux-glibc` and `linux-musl`; every other job passed. The run failed on
one other test (cursor-definition-index-race). Ticked.
