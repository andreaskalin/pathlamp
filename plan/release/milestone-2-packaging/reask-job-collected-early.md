# The re-ask after indexing waits for the loop's own job end

As a reader who asked for a definition before the index was ready
I want an action I take meanwhile to win over the re-ask
so that a list never opens over what I moved to.

## Refinement

* **Found 2026-12-17** in GitHub run 49988679302 on `main`, job
  `macos`: `crates/pathlamp-tui/tests/reask_after_indexing.rs`
  `a_mouse_wheel_tick_meanwhile_leaves_the_reader_where_they_are`
  (line 332) and `a_script_moving_the_session_meanwhile_is_not_asked_again`
  (line 401): a results list was open.
* **Cause (investigated from the code):** when the key is applied,
  `indexing::keys_ran` (`crates/pathlamp-tui/src/indexing.rs`, about
  line 197) dispatches `job.list` (about line 211) to find the job to
  wait for. `job.list` collects finished workers
  (`crates/pathlamp-core/src/commands/job.rs`, about lines 97-98) and
  publishes `sym.finished`. On a two-file project the index can end
  before that call; the same key's apply then runs `catch_up` →
  `indexing::reask` (`front_end.rs`, about lines 246-247), which asks
  again before the wheel event or the script's `nav.goto` waiting in
  the channel is applied. The tests' premise ("keys are in the channel
  before the job's JobFinished") holds only if the end is seen through
  the loop's `JobFinished`.
* **Fix:** `keys_ran` finds the awaited job without collecting (a
  read-only look at the job table), so `sym.finished` is published
  only when the loop applies `JobFinished`, after the meanwhile event.
* **Confirm:** a sleep of 50 ms before the `job.list` dispatch makes
  both tests fail on Linux every time.

## Acceptance criteria

- [x] A test that holds the index job's end until after `keys_ran`
      (or the sleep above as a test hook) fails on Linux before the
      fix (red first) and passes after.
- [x] `reask_after_indexing` passes in the `macos` job.

## Execution notes

* **Crates:** pathlamp-tui, maybe pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-17)

* `keys_ran` no longer dispatches `job.list`. It reads the job table with a new hidden, read-only `Session::jobs_as_known()` (id, command, state; collects nothing, publishes nothing). `job.list` and its documented behaviour are unchanged; no new command.
* `awaited_job` now takes that list; it still accepts `running` or `done`. A finished but uncollected job shows as `running`, so it is found, and its `sym.finished` reaches the loop as `JobFinished`, after the meanwhile event.
* The `before_job_lookup` hook is still called in `keys_ran`, before the lookup; renamed from the writer's `before_job_list` by the orchestrator, since no `job.list` follows it now.
* `window_tests/oracle/indexing.rs` has its own `keys_ran` copy that still dispatches `job.list`; it is an independent oracle and was left alone.
* Own unit test (red first): `the_known_jobs_are_listed_without_collecting_a_finished_one` in `crates/pathlamp-core/tests/jobs.rs`.
* Orchestrator, 2026-12-17: `xtask red` showed 8aca5ed6 and 178e6823
  red; `ci --affected` passed. Merged; ticked once the `macos` job
  passes `reask_after_indexing`.

## Verified (2026-12-17)

GitHub run 50014536856 on `main` (a2358711), job `macos`: passed. Ticked.
