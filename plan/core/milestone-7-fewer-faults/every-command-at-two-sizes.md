# Every command is tried on a small and on a large document

As a maintainer
I want a test that runs every command on documents of two sizes and compares their work
so that a new command whose work grows with the file fails before it is merged.

## Refinement

* **Why:** the 58 budget test files each hold one case that somebody thought of. Most faults of this kind were in cases that
  nobody had.
* **The commands are taken from the registry**, not from a list in the test, so a new one is tried without anybody
  remembering it. One that needs parameters or a state has an example in the test; one without an example fails.
* Documents of about 1 and 10 MB, of the kinds that differ: ordinary markdown, source, one long line, a table, a
  results list, JSON. At the top and at 90 %. What is compared is the ratio of the two sizes, by turns-are-measured.
* **Known faults are a list in the test**, each with the reason. It gets shorter only: an entry that passes fails the
  test until it is taken out. The slowness with large files that waits for 0.7 begins there.
* It must not make `ci` much longer: how much is run for each story, and how much weekly, is settled when it is adjusted.

## Acceptance criteria

- [ ] Every registered command is run or is named with the reason why not.
- [ ] A command made slow on purpose (work in proportion to the document) fails the test, and is named.
- [ ] An entry of the list of known faults that no longer holds fails the test.
- [ ] What the test adds to `ci --affected` is measured and noted here.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui (tests)
* **Depends on:** turns-are-measured
* **Points:** 5. **Model:** opus
