# A new helper file does not make `xtask red` run the whole package

As the maintainer
I want the red check of a commit that brings its own helpers to be as quick as any other
so that a writer may put them where they belong.

## Refinement

* **Found 2026-12-26** at the first use of red-runs-the-commits-own-tests: `a8dee2da` adds a test and the new
  `tests/further_rows_common/mod.rs`, and ran every test of pathlamp-tui, ten minutes and not one. A shared
  file chooses all tests of its package, since any may use it. One that the commit **adds** can be used only by
  files that the commit adds or changes, and those choose for themselves.
* **Settled:** an added file under `tests/` that is no target and is in no test's directory chooses nothing, when
  the commit also changes a test that does choose; alone it chooses all, as now. A changed, moved or deleted one
  chooses all, as now. The same for an added fixture or snapshot.

* **Settled after the tests, 2026-12-27:** a file under `src/` counts as one that chooses, and it is judged for
  each package by itself. An added snapshot under `src/` is as a helper; one elsewhere, and an added
  regressions file, choose as now. A test that reads every file of a directory does use an added fixture and
  is not run when it has not changed: the check may then refuse a commit that is red, and never accept one that
  is not. Whoever meets that changes the test with it.

## Acceptance criteria

- [x] A commit that adds a test and a helper runs that test; one that changes a helper runs all; one that adds only a
      helper runs all.

## Execution notes

* **Crates:** xtask. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet (writer), sonnet (implementer).

**Verified 2026-12-27** by the orchestrating session: The red commits were proven by the 0.3 session. Full `ci` of the joined branch at 74b758ec: 12,144 tests passed, none failed.
