# Front matter is found after a byte order mark

As a reader of a file written on Windows
I want its front matter left out as in any other file
so that it is not shown as a rule and a heading.

## Refinement

* **Found 2026-12-23** by the test writer of escaped-pipe-above-table; older.
* A file that starts with U+FEFF and then `---` / `a: 1` / `---`: the front
  matter is shown as a rule and a heading, `a: 1`. Without the mark it is
  recognised. `front_matter_end` in
  `crates/pathlamp-markdown/src/blocks.rs`.
* Look at the same time whether the mark hides anything else at the start of
  a file: the kind found for a file, `#!` in a script, a heading or a table
  on the first line, YAML and JSON data.

## Acceptance criteria

- [ ] Front matter after a byte order mark is what it is without, with LF and
      CRLF; every place in the document counts the mark's bytes.
- [ ] What else the mark hides at the start is right too, or a story of its
      own.

## Execution notes

* **Crates:** pathlamp-markdown, perhaps pathlamp-source. **Split roles**
  (P100).
* **Points:** 1. **Model:** sonnet.
