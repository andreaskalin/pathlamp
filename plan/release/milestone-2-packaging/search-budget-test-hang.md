# The paste search budget tests never hang

As a developer running the suite
I want `paste_search_budget` to finish under load as it does alone
so that `cargo xtask red` and `cargo xtask ci` never stall for hours.

## Refinement

* **Found 2026-12-12** by `cargo xtask red main..paste-start-split`
  (its red commits touch only `crates/codeless-term/tests/input.rs`, so
  the code under test is `main`'s at 981ed112): twice, in the
  workspace `cargo test` of two different red commits, the
  `crates/codeless-tui/tests/paste_search_budget.rs` binary hung. The
  first time it hung for 1 h 52 min before it was killed. The second
  time it was killed after 1 min 42 s, idle. Each time three test
  threads named `a_64_kib_paste_` (the three 64 KiB tests run at the
  same time), the main thread and the `codeless-watch` thread were all
  in `futex_wait_queue`, using no CPU. Run alone right after, the same
  binary passed 5 of 5 in 1.7 s.
* A wait on a lock or channel that never ends: in the test's `ok`
  loop (`view.turn()` until the reply comes) or in the viewer (a lock
  shared by the three tests' sessions, or the watcher). There is no
  `gdb` on the machine. Get stacks another way, e.g. a test-only
  watchdog that prints `std::backtrace` of the stuck thread, or a
  locally built `gdb`/`eu-stack`, or reproduce under load with
  `cargo xtask stress --packages codeless-tui`.
* **Read first:** reproduce under load, name the wait and who should
  have ended it, before changing anything. If the cause is in the main
  loop (`EventLoop::turn`, `codeless-core/src/runtime.rs`), report
  first: split roles then.
* **Points:** 3. **Model:** opus.

## Acceptance criteria

- [x] The cause is named in "As built", with the stacks of a hang.
- [x] A test that hangs (or fails within a bound) before the fix and
      passes after; the budget tests pass 10 of 10 under
      `cargo xtask stress` for codeless-tui.

## Execution notes

* **Files:** `crates/codeless-tui/tests/paste_search_budget.rs`, and
  wherever the wait is.
* **Depends on:** paste-search-budget. Touches the same tests as
  search-keystroke-cost: after it.

## As built (2026-12-12)

* **Reproduced.** The `paste_search_budget` binary run 120 times, 24
  at a time (default `--test-threads`), on CPUs 0-7 and 10-31: 14
  hung (killed at 90 s), all in
  `a_64_kib_paste_into_the_file_finder_stays_within_the_budget`. A
  second round of 96 with a process dump at 30 s: 4 hung, with the
  same threads as in the refinement (three named `a_64_kib_paste_`,
  the main thread, `codeless-watch`, all in `futex_wait_queue`).
* **Stacks.** Taken with `eu-stack` (elfutils, unpacked without
  installing, run as the parent of the test process because
  `ptrace_scope` is 1), 8 hangs, all the same:
  * the test thread: `Runtime::next_event` → `Receiver::recv`
    (`codeless-core/src/runtime.rs:319`), from `Runtime::turn`, from
    `finder_paste` at the loop after the paste
    (`paste_search_budget.rs:165`, `view.turn()`);
  * the other two `a_64_kib_paste_` threads are not tests: they are
    the unnamed bus listeners `tokens::listen` (`tokens.rs:385`) and
    `indexing::listen` (`indexing.rs:403`), idle on their channels;
    an unnamed thread takes its creator's name, so they look like
    tests;
  * `codeless-watch` idle on its channel (`watch.rs:88`), the notify
    thread in `epoll_wait`, the main thread in libtest waiting for
    the test.
* **Cause: the test, not the viewer.** After `prompt.edit` the test
  turned the loop until a `search.finished` came, turning before
  looking. A turn waits for an event. Under load the paste's scoring
  job (and the walk) ended while the turn that ran the paste was
  still draining the queue, so their ends were applied, and
  `search.finished` published, in that turn. A scratch copy that
  looked at the subscription before the loop showed it every time it
  hung: the paste's job (`j5` or `j6`, `done`) already published. No
  event was left to come, so the next turn waited for ever. Nobody
  was to end that wait: the loop asked for one event more than there
  was. `EventLoop::turn` does what its contract says. The `/` and
  heading tests cannot hang this way: they only use `ok`, whose
  command is itself the event the turn waits for.
* **Fix.** `settle` looks with `job.list`, a command and so an event
  of its own, until no job runs and the list is unchanged since the
  look before (an end can start another job: the finder asks again
  when its walk ends). It is used before the paste (so the paste
  meets a finished walk, where the old `settle` stopped at the first
  `search.finished`, often a partial scoring job) and after it (the
  scoring job is still part of the timed cost). The finder tests run
  within a 30 s bound (`within`), so a hang now fails instead of
  stalling the suite.
* **Red.** `waiting_for_search_work_that_has_already_ended_returns`
  sets up the state deterministically (every job ended and applied)
  and calls the wait; before the fix it failed with "still waiting
  after 30s", after it passes.
* **After.** The same load loop, 120 runs: 0 hung. 21 failed a
  budget (1.5 s), 19 of them `/` 64 KiB, at 1.50 to 2.73 s: 24 test
  binaries at once oversubscribe the 30 CPUs. The loop before the fix
  had 33 such failures in 120 runs; the hang is gone, the budget
  under that much load is a separate question.
* **Verified** (worktree, before merge): `cargo xtask ci` green (6941
  passed, 0 failed, 36 ignored); `cargo xtask stress --packages
  codeless-tui` 10 of 10 runs passed, pinned to one CPU, the budget
  tests among them.
