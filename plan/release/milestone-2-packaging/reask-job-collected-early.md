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

- [ ] A test that holds the index job's end until after `keys_ran`
      (or the sleep above as a test hook) fails on Linux before the
      fix (red first) and passes after.
- [ ] `reask_after_indexing` passes in the `macos` job.

## Execution notes

* **Crates:** pathlamp-tui, maybe pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
