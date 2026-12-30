# A record whose cells are all empty is on its own line

As a reader of a CSV file
I want a record like `,,` to be a row at its own line
so that its change mark, the cursor and a jump to its line are right.

## Refinement

* **Found 2026-12-29** by the implementer of record-leftovers: a changed record whose cells are all empty gets no
  change mark. `cells_source` in `crates/pathlamp-layout/src/table.rs` gives a row without spans the empty range at the
  end of the row before, so the row counts as one of the line before.
* **To look at first:** what else goes by that range: the cursor's line, `view.goto target=line`, a selection by rows, a
  search, a place kept over a reload. Not tried yet.
* **Also here (review of record-leftovers, 2026-12-29):**
  * An empty line between two records of a CSV file has no row, so a line added or removed there is marked nowhere.
    Settled: its mark is on the row after it (the last row at the end), as that of a removed line is.
  * `sel.set` and `sel.extend` with the lower end inside `""` or `&amp;` begin in the middle of it; the higher end is
    widened already (`chars_between` in `crates/pathlamp-tui/src/selection.rs`). No key or mouse gives such a start.
* A likely mend: such a row begins at the start of its own line. Markdown tables with empty rows go the same way.

## Acceptance criteria

- [x] In a CSV and a markdown table with an all-empty row (first, middle, last; two in a row), the cursor on it is at its
      line, `view.goto target=line` goes to it, `V` with `y` copies it, and a change of it is marked.
- [x] A line added between two records, empty, is marked on the row after it; `sel.set` that begins inside `""` or `&amp;`
      takes it whole.
- [x] Property: over random tables with empty rows the line of each row is the line of its record, and offsets rise.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui. **Split roles** (P129: layout's source mapping). After record-leftovers.
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

**Verified 2026-12-30:** the four red commits proven; full `ci` green at 9c2ae498 (14,769 passed); merged as 4f29ee906. Of the first criterion only the mark was wrong: cursor, `view.goto` and `V` with `y` were right before, and have guards now. Mended with it, older: a changed first row under a header
had its mark on the rule. A fresh review ran 15,885 random files against a parser of its own, 6,200 walks against `main` and 3,442 random edits against a model: no fault in places, marks or selection. It found that each key took 16 ms in a CSV file of 100,000 empty rows, since formulas were looked for
in all of them; none are looked for in a delimited file now. **Known, as before:** a markdown table with 100,000 empty rows costs 15 to 18 ms a key (`rows_in` in `pathlamp-layout/src/formula.rs`); a change on a first line that holds only a byte order mark shows `+`, not `~`.
