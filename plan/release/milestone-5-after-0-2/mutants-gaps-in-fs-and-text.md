# The mutation test of pathlamp-fs and pathlamp-text leaves no real gap

As a maintainer
I want a test for each behaviour of pathlamp-fs and pathlamp-text that `cargo mutants` shows untested
so that ignore rules, editorconfig, image headers and the text store are held by tests.

## Refinement

* **Decided** (Andreas, 2026-12-31): pathlamp-term, pathlamp-platform, pathlamp-fs and pathlamp-text are run before 0.3. The other crates wait until after it (mutants-of-the-other-crates in release 6) and do not hold it.
* **What is run:** the code changed since v0.1.0 (`cargo mutants --in-diff` with `git diff v0.1.0..main -- 'crates/*/src/*'`), counted 2026-12-31. fs: 790 mutants of 1,029, `editorconfig/pattern.rs` 207, `image.rs` 172, `rules.rs` 110, `rules/wildcards.rs` 104, `image_file.rs` 53, the rest 144. text: 131 of 423, `store.rs` 73, `names.rs` 54, `json.rs` 4. Perhaps 1 to 2 hours.
* After the stories that change pathlamp-fs: ignore-line-not-utf8, list-rules-beside-the-loop, ignore-rules-as-git-reads-them, document-in-a-directory-made-again.
* **For each survivor:** first apply it by hand to `main` as it is and run the tests of pathlamp-core, pathlamp-tui and pathlamp that use the code; if one fails it is caught, and is noted without a new test. A real gap gets a test that fails with the mutant. An equivalent one is noted with one line of why. A survivor that shows a fault becomes a story of its own.
* **Order:** first what sanitises, what starts and ends programs, and what decides which file may be opened.
* The runs are started by the orchestrator: in the afternoon, one heavy run at a time over all sessions, never beside a stress run.

## Acceptance criteria

- [ ] The run is done, with its numbers here.
- [ ] Each survivor and timeout is listed here: caught elsewhere, tested now, or equivalent and why.
- [ ] A new run over the functions with new tests leaves only the equivalent ones.

## Execution notes

* **Crates:** pathlamp-fs, pathlamp-text, tests only.
* **Points:** 5 (a guess until the run is done). Over 8: split by crate. **Model:** sonnet.
