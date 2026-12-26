# Places are right in a CSV field with line breaks and quotes

As a reader of CSV files
I want a search and a click in a quoted field to find the right word
so that what I copy or follow is what I see.

## Refinement

* **Found 2026-12-26** by the second review of table-padding-cost; older, 0.2.0's code has it. A field
  that holds both a line break and doubled quotes (`""`): words after them map to the place where the
  two came together. A search for a later word shows the wrong line of the row, and a click there
  gives a wrong offset. A line break alone, or `""` alone, is right.
* By reading, not proven: the position map gives up aligning such a field with its source.
  `crates/pathlamp-source/src/table.rs`.

## Acceptance criteria

- [ ] Every character drawn of such a field maps to its own source and back, as a property over
      random fields with line breaks (LF and CRLF), doubled quotes, tabs and wide characters.
- [ ] A search for a word after them shows its line, and a click on it gives its offset.
- [ ] The cost stays in proportion to the field.

## Execution notes

* **Crates:** pathlamp-source, perhaps pathlamp-layout. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
