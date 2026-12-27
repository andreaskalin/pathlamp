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
* **Settled:** build only what is chosen, after `cargo check --workspace --all-targets`, which proves what the
  whole build proved: that every red commit compiles with all its tests (P40). A check writes metadata and no
  programs.
* **Settled after the tests, 2026-12-27:** the programs are built in one `cargo test --workspace --no-run` that
  names the chosen targets, so that cargo unites the features as it does today: `pathlamp-core/tree-sitter` is
  switched on by the package `pathlamp`, and a command for each package would have to work that out for
  itself. What comes along is built and not run: a test of the same name in another package, and the unit tests of
  the other libraries when one is chosen. That is one or two GB.
* A doc test of the choice that does not compile refuses the commit. Until now it counted as red.
* The order: the check first, so that a commit that does not compile is refused as today, with the
  same words.

Traps:

* Naming a target on the command line overrides `test = false` in its manifest. Examples and benches with
  `test = true` run when all of a package is chosen.
* A test may start a program of another package (`pathlamp`, `pathlamp-term-fixture`, the fixtures of
  test-support): look which ones are not built by cargo for the test itself.
* Tests that run cargo themselves build into the same folder.
* What was built for an earlier commit stays in the folder, so the programs that run must be those of this
  build, as cargo reports them, and not what lies there.

## Acceptance criteria

- [x] A commit that changes one test file of pathlamp-tui: no integration test of another name is built, and only
      that one runs.
- [x] A commit in which any target of the workspace does not compile is refused, also when that target is not
      chosen: a test of another crate, an example, a binary, a doc test of the choice.
- [x] The verdicts are as before, but for doc tests that do not compile, for the last twenty red commits of `main` (once, by hand): red, not red, does not
      compile, nothing chosen.
- [x] `cargo xtask ci` builds and runs all, as today.
- [x] Measured and written here: disk and time of a check of one commit of pathlamp-tui in an empty folder,
      before and after.

## Execution notes

* **Crates:** xtask only; nothing of pathlamp changes.
* **Depends on:** nothing. Early: disk space is what holds up all work with several sessions.
* **Split roles** (P100). **Points:** 2. **Model:** opus for the tests, sonnet for the rest.

## As built

* `check` in `red.rs` runs four commands of cargo: `check --workspace --all-targets`, `build --workspace --bins`, one
  `test --workspace --no-run` with the names of the chosen targets, and the doc tests. Which of the programs run is
  decided by package, name and kind.
* Left out: a target whose `required-features` are off, if the commit chooses it, is refused as not compiling.
  pathlamp has none.
* **Measured** on 2026-12-27, a busy machine, in an empty folder: `c7ca7cde` (pathlamp-core) took 527 s and some 60 GB
  before, 97 s and 1.7 GB now. The last twenty red commits of `main`, one after another in that folder: every
  verdict as before, 4.2 GB in all, 110 s on average, 583 s the longest. None of them was red only because of a doc
  test that does not compile.

**Verified** 2026-12-27 by the orchestrator: the diff read; `red` 6 of 6, by the new check itself;
the trial above; the full `ci` at `85223e98`.
