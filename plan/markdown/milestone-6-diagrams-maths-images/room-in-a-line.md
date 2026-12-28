# A picture has its room within a line

As a reader of documents with formulas
I want a small picture in a sentence to be one word of it
so that the text is wrapped, selected and searched round it as round any word.

## Refinement

* Split from inline-formulas on 2026-12-28, as room-for-pictures was from mathematics: here the tests give
  the sizes and the pictures, and no formula is drawn.
* A `math` span that has a picture one row high, in a paragraph, a heading, a table cell, a link or emphasis, is
  **one unit** of its line: as wide as the picture, never broken, blank, with no blank column of its own beside it.
  Its source is the span's, dollar signs included.
* **Contract** (the orchestrator, before the tests), `docs/architecture.md`, Layout and Rendering:
  * `Line::picture` stays what it is: the line is a row of a room. A new `Line::inline` lists the pictures
    within a line: whose, the column, and the columns it has.
  * A picture that is wider than the line it would be on alone is not laid out: the span is its source. In a table a
    column is never narrower than its widest picture; a table that this makes too wide scrolls sideways.
  * The selection and the cursor: the cells of a picture within a line are **underlined**, since it has no blank
    columns beside it and a picture's ink is not seen on reversed cells. For Andreas's look. Another way, for blocks too, is a second
    picture in the colour of the background on reversed cells: a story of its own if the underline is too weak.
  * A selection covers such a formula whole or not at all, `Y` copies the line of the file, and a search that leads into
    one shows its source alone, as formula-in-a-paragraph has it for a formula on its own lines.

Traps:

* `formulas_in_paragraph` (`formula.rs` of the layout) is the one place that says what may have a picture. It
  now has two answers: on lines of its own, or within a line. Spans in links and emphasis are children of others.
* The wrapper drops blanks at the end and the start of a row: the unit is blank and must not be dropped, nor joined with a
  mark that follows it, nor measured again as text.
* Table: the natural width, the floors, the wrapped cells, the record view and the frozen column measure units.
* `spans()` in `inline.rs` works on text; `heights` and the layout of a window must count the same rows.
* `rooms_on_screen` takes one picture of a line, and `is_marked` cells leave the selection's paint alone.

## Acceptance criteria

- [x] A paragraph with such pictures is wrapped with each as one word: with text right before and after it (`($x$),`),
      at the end and at the start of a row, two beside each other, and one as wide as the line.
- [x] So in a heading, a link, emphasis, a list, a quote and a footnote; and in a table cell in each of the table's
      stages.
- [x] One wider than its line is its source, and so is every one without a picture: such a paragraph is laid out as it
      is today.
- [x] Property: every byte of the paragraph's source is where it was, and only the formulas' cells differ.
- [x] On the screen each picture is over its cells and no others: scrolled sideways, half out, under a prompt, a finder or a hint.
- [x] Selecting, copying and clicking take a formula whole, and its cells are underlined.
- [x] A search into one shows that one's source; `search.clear` draws it again.
- [x] The random walks of formula-in-a-paragraph pass with such formulas in the text.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-core (`draw.rs`: which spans), pathlamp-tui.
* **Depends on:** formula-in-a-paragraph.
* **Commands:** none new.
* **Points:** 5.
* **Split roles** (P100). An opus review with random walks.
* **Model:** opus.

## As built

* `formulas_in` of pathlamp-layout says which formulas a text has, and whether each has lines of its own or is within one.
* One without a place in its line, because its picture is too wide or not one row high, is its source, and
  the layout alone decides that. A search that leads into it keeps it so until the clear, also when it gets a place.
* The cells of a picture within a line have a mark of their own in the viewer (`rooms.rs`): the selection, the column cursor and the
  focus of its link underline them.
* A table shown as a record shows sources: the backlog has it.
* Until inline-formulas only a hook for tests gives such pictures.

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for all 15 red commits; full `ci` with `main` in it: 13,601 passed.
No stress run: no thread, timeout or order of jobs is changed.
An opus review (30,000 generated texts without pictures laid out as on main, 12,000 odd ones with, a walk of the viewer against a fresh one) said "mend first":
`V` in a table cell, two-letter hints, the focus of a link that is a formula, `Y` on a formula over two lines, a resize over an open
formula, a measure of a table's column. All are mended with red tests. Of 17 wrong changes to the code eleven were not caught: seven got a test or were
code that was not needed, which is gone; four are rare or change nothing.
