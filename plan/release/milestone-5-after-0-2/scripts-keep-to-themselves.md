# Our own checks leave nothing in the reader's state

As the maintainer who runs `cargo xtask ci` on my own machine
I want it to write in a directory of its own
so that my list of visited files has only what I have opened.

## Refinement

* **Found 2026-12-27:** every `ci` leaves `fixtures/markdown/links.md` and `blocks.md` of its worktree in
  `~/.local/state/pathlamp/visited`, by the step `scripts`: the examples run the real binary with the real home.
  The tests have a home of their own (`xtask/src/hostile_home.rs`); the scripts do not.
* Settled: the step gives the scripts a HOME and XDG directories of its own, as the tests have. What a script needs of
  the reader's (PATH, the toolchain) goes on to hold.

## Acceptance criteria

- [x] `cargo xtask scripts` writes nothing under the HOME, XDG_STATE_HOME, XDG_CACHE_HOME and XDG_CONFIG_HOME it was started
      with (test on a script that writes there).

## Execution notes

* **Crates:** xtask. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-31)

* Each script gets a HOME and XDG directories of its own, removed afterwards; one that cannot be removed is named on standard error.
* `red` proven for ab18baa22 and 7364b8b04.
* **Verified:** a fresh review: all six scripts pass and write nothing under a stand-in home, where `main` writes `visited` and `search-history`.
* `cargo xtask docs` and `smoke` still use the developer's home: see "Bugs to triage".
