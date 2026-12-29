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

- [ ] In a CSV and a markdown table with an all-empty row (first, middle, last; two in a row), the cursor on it is at its
      line, `view.goto target=line` goes to it, `V` with `y` copies it, and a change of it is marked.
- [ ] A line added between two records, empty, is marked on the row after it; `sel.set` that begins inside `""` or `&amp;`
      takes it whole.
- [ ] Property: over random tables with empty rows the line of each row is the line of its record, and offsets rise.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui. **Split roles** (P129: layout's source mapping). After record-leftovers.
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
