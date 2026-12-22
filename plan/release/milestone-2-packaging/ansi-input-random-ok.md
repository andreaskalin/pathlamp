# The ANSI input test does not look for ok in the directory's name

As a developer
I want the tests of ANSI input to look at the document's rows
so that a random directory name is not a red job.

## Refinement

* **Found 2026-12-22** by the baseline run of the full suite in the new
  container (failed once, then passed five times):
  `crates/pathlamp-tui/tests/ansi_input.rs`
  `cut_sequences_do_not_stop_the_rest_from_showing` found `ok` in the top
  row, drawn in reverse, and not in the document. `find` searches the
  whole screen, and the top row shows the test's temporary directory,
  whose random suffix held `ok`. With the prefix forced to end in `ok` the
  test fails every time, the same way.
* The same fault as record-cursor-random-42. `find` and `styles_of` serve
  every test in the file, and other test files in pathlamp-tui may have
  copies of them.
* **Fix:** `find` looks at the rows between the first and the last only,
  or the needles cannot occur in a path. Look through pathlamp-tui's tests
  for other searches of the whole screen for a short word.

## Acceptance criteria

- [ ] With the temporary directory's prefix forced to end in `ok` (and in
      the other short needles of the file), every test in `ansi_input.rs`
      passes, and still fails when the document's style is wrong.
- [ ] Other tests in pathlamp-tui that search the whole screen for a word
      a random name may hold are fixed the same way, and listed here.

## Execution notes

* **Crates:** pathlamp-tui (tests only; `xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.
