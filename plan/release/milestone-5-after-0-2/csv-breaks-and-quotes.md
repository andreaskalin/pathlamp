# Places are right in a CSV field with line breaks and quotes

As a reader of CSV files
I want a search and a click in a quoted field to find the right word
so that what I copy or follow is what I see.

## Refinement

* **Found 2026-12-26** by the second review of table-padding-cost; older, 0.2.0's code has it. A field
  that holds both a line break and doubled quotes (`""`): words after them map to the place where the
  two came together. A search for a later word shows the wrong line of the row, and a click there
  gives a wrong offset. A line break alone, or `""` alone, is right.
* **The cause, found by running:** the source side is right. `inline::align` in
  `crates/pathlamp-layout/src/inline.rs` aligns a cell of a CSV file with its source by the rules of
  markdown. A blank drawn for a line break is searched for further on, and all that follows is lost.
  So **a line break alone is wrong too** (unless it ends the value), and so are a doubled quote at the
  start of a value, doubled quotes beside each other, and a double backslash (`"a\\b"`).
* **Settled after the tests, 2026-12-26:** a cell of a delimited file is aligned by the rules of delimited
  files: a character is itself, a drawn quote is the first of its pair, the blank drawn for a break is the
  break's first character, and nothing else is special (no backslash, no entity, no markup). The place of
  the second quote of a pair and of the LF of a CR LF is that of the character before it or after it, not
  farther. TSV goes the same way; `;` files are not read as tables.

## Acceptance criteria

- [x] Every character drawn of such a field maps to its own source and back, as a property over
      random fields with line breaks (LF and CRLF), doubled quotes, tabs and wide characters.
- [x] A search for a word after them shows its line, and a click on it gives its offset.
- [x] A backslash, an entity and markup characters in a field are themselves.
- [x] The cost stays in proportion to the field.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-source, pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

**As built:** The layout aligns a cell of a delimited file by the rules of its fields (`crates/pathlamp-layout/src/field.rs`). Three places in pathlamp-tui took the end of a record for the line shown and were mended too.

**Verified 2026-12-26:** Opus review against `main`: 31,000 random steps in 1,744 documents without a difference for markdown, source and plain CSV, 3.2 million fields against a slow reader; one regression with two byte order marks mended. Older faults are in further-rows-of-a-record. Full `ci` with nine other stories: passed at 5278ce08 at the first try, 461 s.
