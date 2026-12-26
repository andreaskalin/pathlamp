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

- [x] comrak 1.4 or later, with its new dependencies in `THIRD-PARTY.md` and `cargo deny check`
      passing, also without default features and with no C.
- [x] Every test of places passes unchanged, but for those the story lists with a reason.
- [x] Corrections that no test needs any more are gone; the notes in `lib.rs` are true.
- [x] The old and the new parser are compared over random documents, and each kind of difference is
      explained here.
- [x] The cost of parsing is not higher, over the budget tests and the shapes they have.

## Execution notes

* **Crates:** pathlamp-markdown. One agent: the tests exist (no new behaviour).
* **Points:** 8. **Model:** opus.

## As built (2026-12-26)

* comrak 1.4.0; `crates/pathlamp-markdown/src` went from 3,204 to 1,247 lines. Gone: our own split
  of rows and map of escaped pipes, `joined.rs`, `definitions.rs`, `prefix.rs`, `places.rs`, and the
  mending of where blocks, breaks and code spans end. What is kept is listed in `lib.rs`.
* **`\\|` in a cell:** comrak 1 ends the cell there and GitHub does not (its renderer was asked), so
  the rest of the row was hidden. comrak gets one unused character of the same length instead, put
  back in what it reads. A document with all 47 such characters falls back to comrak's reading.
* **Tests changed:** an indented definition on a lazy line is one (`definition_lazy_lines.rs`); the
  indent before a lazy table header is no empty cell (`blocks.rs`); the pieces of an alt text have
  their exact places (`alt_text_entity.rs`, before `alt_text_fallback.rs`).
* **Old against new** on more than 5 million random documents: no panic. Lists 51 to 300 deep are
  shown now, before their text was lost. Bare URLs, unmatched `~~`, `1.` at the end of a file and
  `>[!NOTE]` follow GitHub more closely. A footnote goes on past a line of spaces, unlike GitHub.
* **Cost:** most shapes 10 to 40 % faster. Slower: definitions alone, 1.3 to 2 times (34 ms for 1 MB),
  and a cell of only `\|`, 5 to 8 times (109 ms for 1 MB). Accepted by the orchestrator: all grow in
  proportion.
* **Rust 1.90**, not 1.89: tree-sitter 0.27 needs it, so what 0.2.0 says, 1.88, is not true of its
  default build. Built with 1.90 once by hand; rust-version-is-true is to keep it so.
* The example of empty-task-then-definition is right now.

**Verified** 2026-12-26 by the orchestrator: `ci --affected` (everything) passed; after it only the
Rust version changed. A review by another agent is in the next round.
