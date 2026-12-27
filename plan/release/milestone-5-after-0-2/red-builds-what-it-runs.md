# A red check builds the test programs it runs, and no others

As somebody who checks red commits on a disk that others use too
I want the check of a commit to take a few gigabytes
so that it need not wait for space, nor stop in the middle.

## Refinement

* Found on 2026-12-27, when three sessions ran out of disk. `check` in `xtask/src/red.rs` runs
  `cargo test --workspace --no-run` and then only the test programs that `chosen_tests` picks. One
  program of pathlamp-tui is about 100 MB, there are some 600 to 1,200 of them, and a check
  takes 45 to 60 GB and two to nine minutes for the few seconds the chosen ones run. Four checks stopped that
  day because the disk ran low.
* **Settled:** build only what is chosen (`-p` and `--test`, `--lib`, `--bin` of the choice), after
  `cargo check --workspace --all-targets`, which proves what the whole build proved: that every red commit
  compiles with all its tests (P40). A check writes metadata and no programs.
* The order: the check first, so that a commit that does not compile is refused as today, with the
  same words.

Traps:

* Cargo unites the features of the packages that are named: pathlamp-core and pathlamp-tui are built with both
  `-p` in one command, or a dev-dependency's features are missing. The choice may name one of them only.
* A test may start a program of another package (`pathlamp`, `pathlamp-term-fixture`, the fixtures of
  test-support): look which ones are not built by cargo for the test itself.
* Tests that run cargo themselves build into the same folder.
* What was built for an earlier commit stays in the folder, so the programs that run must be those of this
  build, as cargo reports them, and not what lies there.

## Acceptance criteria

- [ ] A commit that changes one test file of pathlamp-tui: one test program is built, and it runs.
- [ ] A commit in which any target of the workspace does not compile is refused, also when that target is not
      chosen: a test of another crate, an example, a binary, a doc test of the choice.
- [ ] The verdicts are as before for the last twenty red commits of `main` (once, by hand): red, not red, does not
      compile, nothing chosen.
- [ ] `cargo xtask ci` builds and runs all, as today.
- [ ] Measured and written here: disk and time of a check of one commit of pathlamp-tui in an empty folder,
      before and after.

## Execution notes

* **Crates:** xtask only; nothing of pathlamp changes.
* **Depends on:** nothing. Early: disk space is what holds up all work with several sessions.
* **Split roles** (P100). **Points:** 2. **Model:** opus for the tests, sonnet for the rest.
