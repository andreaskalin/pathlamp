# The mutation test of pathlamp-platform leaves no real gap

As a maintainer
I want a test for each behaviour of pathlamp-platform that `cargo mutants` shows untested
so that what starts programs, opens files and handles signals is held by tests.

## Refinement

* **Decided** (Andreas, 2026-12-31): pathlamp-term, pathlamp-platform, pathlamp-fs and pathlamp-text are run before 0.3. The other crates wait until after it (mutants-of-the-other-crates in release 6) and do not hold it.
* **What is run:** the code changed since v0.1.0, 770 mutants of 1,425 (counted 2026-12-31): `regular.rs` 125, `tty.rs` 118, `signals.rs` 112, `spawn.rs` 83, `paths.rs` 80, `listed.rs` 52, `progress.rs` and `fs.rs` 50 each, `console.rs` 45, the rest 55. `cargo mutants --in-diff` with `git diff v0.1.0..main -- 'crates/*/src/*'`. Perhaps 1 to 2 hours.
* After git-in-a-name-not-utf8, damaged-state-is-kept and no-contact-through-links (term 6) are merged, which may change the crate.
* Code for Windows only (`console.rs`, parts of `tty.rs`) is not built here: its mutants say nothing and are left out, with their number.
* **For each survivor:** first apply it by hand to `main` as it is and run the tests of pathlamp-core, pathlamp-tui and pathlamp that use the code; if one fails it is caught, and is noted without a new test. A real gap gets a test that fails with the mutant. An equivalent one is noted with one line of why. A survivor that shows a fault becomes a story of its own.
* **Order:** first what sanitises, what starts and ends programs, and what decides which file may be opened.
* The runs are started by the orchestrator: in the afternoon, one heavy run at a time over all sessions, never beside a stress run.

## Acceptance criteria

- [ ] The run is done, with its numbers here.
- [ ] Each survivor and timeout is listed here: caught elsewhere, tested now, or equivalent and why.
- [ ] A new run over the functions with new tests leaves only the equivalent ones.

## Execution notes

* **Crates:** pathlamp-platform, tests only.
* **Points:** 5 (a guess until the run is done). Over 8: split by file. **Model:** sonnet.
