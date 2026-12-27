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

## Acceptance criteria

- [ ] A commit that adds a test and a helper runs that test; one that changes a helper runs all; one that adds only a
      helper runs all.

## Execution notes

* **Crates:** xtask. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet (writer), sonnet (implementer).
