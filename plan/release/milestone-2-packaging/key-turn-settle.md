# A key runs the same after-steps as a command

As a reader
I want a command run by a key to finish as the same command run over
the socket does
so that what a key starts (a follow-up, a growing results document)
does not wait for the next tick.

## Refinement

* **Found 2026-12-05** by an external refactoring review
  (Antigravity, checked by the orchestrator): `Session::dispatch`
  (`crates/codeless-core/src/session.rs`) runs `jobs::follow_up`,
  `publish_entered`, `run_hooks`, `grow` and `sync_watch` after the
  command; `feed_key` and `key_timeout` skip `follow_up` and `grow`.
  They happen at the next `collect_jobs`, a tick later, so a key and
  the same command over the socket differ for a moment.
* One private `Session::settle` runs the after-steps; `dispatch`,
  `feed_key`, `key_timeout`, `collect_jobs` and `wait_job` call it
  (`collect_jobs` keeps syncing the watch only when a follow-up ran).
* **Split roles:** yes (the main loop). **Points:** 2. **Model:** opus
  for the tests, sonnet for the implementation.

## Acceptance criteria

- [x] A key bound to a command whose job has finished before the key's
      turn ends has its follow-up applied when `feed_key` returns, as
      `dispatch` has (a test that fails today).
- [x] A key that grows a results document (`search.tree` already
      collected) shows the grown document when `feed_key` returns.
- [x] `cargo xtask stress` passes.

## Execution notes

* **Files:** `crates/codeless-core/src/session.rs`, tests.

## As built

* `Session::settle(always_sync)` in `crates/codeless-core/src/session.rs`
  runs `jobs::follow_up`, `publish_entered`, `run_hooks`, `grow`, then
  `sync_watch`. `dispatch`, `feed_key`, `key_timeout` and `wait_job` call
  `settle(true)`; `collect_jobs` calls `settle(false)`, which syncs the
  watch only when a follow-up ran, as before.
* Gained: `feed_key` and `key_timeout` now run `follow_up` and `grow`.
* `wait_job` keeps its own `follow_up` in the wait loop (it must run
  after each wait); the one in `settle` is then a no-op unless a hook
  left a follow-up ready, so nothing runs twice in effect.
