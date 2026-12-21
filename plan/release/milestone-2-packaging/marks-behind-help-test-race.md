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

- [ ] The cause is shown with a delay put in for the purpose, and fixed where
      it is; 200 runs under load pass.
- [ ] `wait_git` gives up after a time, saying what it waited for.

## Execution notes

* **Crates:** pathlamp-tui.
* **Points:** 1. **Model:** opus.
