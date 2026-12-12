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

- [ ] The cause is named in "As built", with the stacks of a hang.
- [ ] A test that hangs (or fails within a bound) before the fix and
      passes after; the budget tests pass 10 of 10 under
      `cargo xtask stress` for codeless-tui.

## Execution notes

* **Files:** `crates/codeless-tui/tests/paste_search_budget.rs`, and
  wherever the wait is.
* **Depends on:** paste-search-budget. Touches the same tests as
  search-keystroke-cost: after it.
