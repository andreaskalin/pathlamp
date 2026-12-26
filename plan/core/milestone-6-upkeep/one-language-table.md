# One language and extension table

As a maintainer
I want one table of languages and file endings
so that a new language is added in one place.

## Refinement

From the backlog, as it stood 2026-12-26:

* **One language and extension table** (refactoring review,
  2026-12-05): pathlamp-source, pathlamp-highlight and pathlamp-fs keep
  separate lists that have drifted. One table, with a test that keeps
  fs's classification in step. Before the next language is added.

## Acceptance criteria

- [ ] The three crates read one table, and the crate dependency rules
      hold.
- [ ] A test fails when a classification differs from the table.
- [ ] Each difference found between the old lists is named in the story,
      with what was chosen.

## Execution notes

* **Crates:** pathlamp-source, pathlamp-highlight, pathlamp-fs.
* **Depends on:** nothing.
* **Split roles** (P100).
* **Model:** sonnet.
