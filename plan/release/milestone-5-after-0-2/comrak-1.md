# The markdown parser is comrak 1

As a reader of files that others wrote
I want the parser that has the known faults mended
so that no file holds pathlamp up, and what I point at is what I get.

## Refinement

* **Found 2026-12-26** while preparing table-of-missing-cells: we have comrak 0.55 (2026-09), and
  1.4.0 (2026-12-09) has the limit on filled-in cells working, for each document; two security
  advisories mended (GHSA-7f8r-4rh5-vr5h and GHSA-3cq8-vvcj-gq29) and many other inputs whose cost
  grew with the square of their length; at most 100 levels of nesting; footnotes specified anew;
  and many source places put right (unclosed fences, tables, rows, tabs, CRLF, links and tags over
  lines).
* **Tried by the orchestrator:** 9 small changes make it compile (types that are structs now). Of
  pathlamp-markdown's tests 314 pass and 82 fail, nearly all in what we put right after comrak and
  it now does itself: rows of tables, escaped pipes, shifted lines, definitions, tags over lines.
  The 8 kB table of table-of-missing-cells takes 380 MB, 914 before.
* So most of the work is **taking our corrections away** where comrak is right, in
  `crates/pathlamp-markdown/src` (3,200 lines). The tests of places are exact and stay as they
  are; where comrak 1 reads a document differently on purpose (footnotes, nesting, a backslash
  before a pipe in a cell), the test changes and the story lists it with the reason.
* comrak promises that a mended place is not a breaking change, so a correction that we keep must
  do no harm when comrak mends it too: it extends or checks, and does not add blindly.
* **It needs Rust 1.89**, ours is 1.88: `rust-version`, the READMEs, the user guide and
  `docs/architecture.md` say so. Settled by the orchestrator: 1.89 is from 2025-08.

## Acceptance criteria

- [ ] comrak 1.4 or later, with its new dependencies in `THIRD-PARTY.md` and `cargo deny check`
      passing, also without default features and with no C.
- [ ] Every test of places passes unchanged, but for those the story lists with a reason.
- [ ] Corrections that no test needs any more are gone; the notes in `lib.rs` are true.
- [ ] The old and the new parser are compared over random documents, and each kind of difference is
      explained here.
- [ ] The cost of parsing is not higher, over the budget tests and the shapes they have.

## Execution notes

* **Crates:** pathlamp-markdown. One agent: the tests exist (no new behaviour).
* **Points:** 8. **Model:** opus.
