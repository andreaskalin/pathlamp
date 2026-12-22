# The test of change marks behind the help passes every time

As a developer
I want the test to wait for what it looks at
so that a busy machine does not fail it.

## Refinement

* **Found 2026-12-21** by `cargo xtask red` on a busy machine:
  `change_marks_that_arrive_behind_the_help_keep_the_text_on_its_row`
  (`crates/pathlamp-tui/tests/pane_close_place_marks.rs`) failed once with
  "the mark column is drawn" (help, mode true, edit true). Then 40 of 40 runs
  of the file passed on the branch, and 40 of 40 on `main`.
* The test waits for the `git.marks` that is done for the revision shown; the
  marks were not in the view when it drew. Not known: whether a later `git`
  answer took them away, or the view had not taken them yet. If the marks can
  stay away for a reader, it is a bug of the product.

* **The same file also hung**, the same day, in `cargo xtask red` for
  fa1683ba (which does not touch the marks): a test whose name begins with
  `change_marks_th` waited for almost an hour without using the processor,
  until it was stopped. `wait_git` turns the loop until a `git.finished` it
  wants comes, with no limit: the one it waited for never came, or had come
  for another revision. So `xtask red` has no time limit for a test either.

## Acceptance criteria

- [x] The cause is shown with a delay put in for the purpose, and fixed where
      it is; 200 runs under load pass.
- [x] `wait_git` gives up after a time, saying what it waited for.

## As built (2026-12-22)

* **Cause: a second reload by the file watcher, not a fault of the
  product.** The test's `EventLoop` has a file watcher, as the viewer
  does. In the cases with `edit`, the test writes the file and reloads
  it itself (revision 2); the watcher sees the write too and, about
  100 ms later (its debounce), posts a `doc.reload` of its own
  (revision 3, the same text). When that reload came before the test
  looked, revision 3 had no marks yet, so the mark column was gone: the
  failure of 2026-12-21. When it came before the job of revision 2 had
  finished, that job was cancelled (a job of an older revision is), its
  `git.finished` said `cancelled`, not `done`, and `wait_git` waited
  for revision 2 for ever: the hang. A reader is not hurt: the job of
  revision 3 starts at once and its marks are drawn when it ends, as
  for any new revision.
* **Shown with a delay:** a sleep of 500 ms in the test after the marks
  arrived, before it looks, failed both tests every time with "the mark
  column is drawn" (pane and help, mode true, edit true); the revision
  went from 2 to 3 during the sleep. A sleep of 500 ms at the start of
  the `git.marks` job (`work` in
  `crates/pathlamp-core/src/commands/git_marks.rs`) made `wait_git`
  wait for revision 2 while a cancelled job and the done job of
  revision 3 came: the hang, now ended by the bound below. With the fix
  and both sleeps in, both tests passed. The sleeps are removed.
* **Fix, in the test only** (`crates/pathlamp-tui/tests/pane_close_place_marks.rs`):
  the fixture gives the session a change poster that posts nothing, so
  the test's own `doc.reload` is the only one.
* **Bound:** `wait_git` dispatches `job.list` every 5 ms instead of
  turning a loop that sleeps until an event, and gives up after 20 s,
  the `TIMEOUT` of the crate's other git tests (`git_marks.rs`,
  `git_diff.rs`, `hunk_motion.rs`). The panic names what it waited for
  (the command, and for `git.marks` the path and revision) and every
  `git.finished` that came instead.
* **Loop:** 200 runs of the test binary in a row passed, while eight
  busy shell loops ran beside it, all at `nice -n 19` on the CPUs other
  than 8 and 9 (load average 9 to 28, with other work on the machine),
  in 373 s.
* **Not fixed here:** `after_a_reload_the_old_revision_s_marks_are_never_drawn`
  in `crates/pathlamp-tui/tests/git_marks.rs` has the same pattern
  (write, `doc.reload`, wait for the marks of that revision) with the
  watcher on; its wait is bounded, so it would fail after 20 s, not
  hang.

## Execution notes

* **Crates:** pathlamp-tui.
* **Points:** 1. **Model:** opus.

**Orchestrator, 2026-12-22:** `git_marks.rs` had the same pattern; its
`Viewer` now turns the watcher's reload off the same way. No test there
relies on the watcher.
