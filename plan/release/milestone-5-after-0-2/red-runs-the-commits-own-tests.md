# `xtask red` runs the tests that the commit changed

As the maintainer
I want the red check of a commit to run that commit's own tests
so that it takes a minute, and a test elsewhere that fails by chance cannot prove it.

## Refinement

* **Found 2026-12-26.** `cargo xtask red` builds the workspace and runs every test of each package the commit
  touches: for pathlamp-tui thousands, 4 to 17 minutes a commit, and 18 commits for send-key. Any
  failing test of the package makes the commit red, also one that fails under load.
* **Settled:**
  * The workspace is compiled whole, as now: a red commit has to compile.
  * Run are the test programs that the commit's files belong to, by the targets in `cargo metadata`:
    * the root file of an integration test, or a file in the directory of its name (`tests/x.rs`,
      `tests/x/…`, `tests/x/main.rs`): that test;
    * a file under `src/`: the unit tests of the package's library and binaries, and its doc tests;
    * any other file of the package (a shared `tests/common/mod.rs`, a fixture, a snapshot, `Cargo.toml`):
      all tests of the package, as now. When in doubt more is run, not less.
    * `proptest-regressions/` and markdown files outside of `tests/` and `src/` choose nothing by
      themselves.
  * When those pass, the commit is refused, as now, and the message names what was run.
  * What a red commit breaks elsewhere is not looked at; it was not before either, it only counted as red.

## Acceptance criteria

- [ ] A red commit that changes one integration test runs that one only; the failing tests are named.
- [ ] A commit whose own tests pass is refused though another test of the same package fails.
- [ ] A changed file under `src/`, a shared test module, a fixture and a manifest each run what is settled
      above; a commit that does not compile is refused.
- [ ] `docs/execution-guide.md` says what a red check runs.

## Execution notes

* **Crates:** xtask. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
