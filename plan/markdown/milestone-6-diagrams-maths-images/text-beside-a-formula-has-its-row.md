# The text beside a drawn formula has its row

As a reader of a document with formulas
I want what is written right before a formula to be shown with it
so that no mark is lost and no box stands alone.

## Refinement

* Split from many-formulas-stop-nothing on 2026-12-28; found by the review of formula-in-a-paragraph, and shown since.
* **A link definition right above** a formula that begins its paragraph (`[a]: b`, then `$$x$$` on a line of its own): once the formula is drawn, the bytes of the definition are on no
  row, so a git mark there would not show.
* **A task's box** with the formula on the next line (`- [ ]`, then `$$x$$`): the box stands alone on a row, with `view.join_lines` on or off. As source with it on they share one.
* **Tried,** some 10 lines in `paragraph.rs`: no empty row above, and the room's first row begins where the paragraph does.
* The line ending beside a drawn formula is on no row either: nothing is seen of that, and it is left.
* **Decided by the orchestrator, 2026-12-28:** the first row of the room has the source from where the paragraph begins, the other rows and later rooms the formula's alone. The box is beside the picture always: alone on a
  row it says nothing. What is selected, copied (`Y` too) or clicked on that row is the formula, not the definition.

## Acceptance criteria

- [x] In both texts every byte but the line ending beside the formula is on a row, and the box is on the picture's first row, with `view.join_lines`
      on and off and with a hard break after the box; also in a quote and in a list, at several widths.
- [x] The change mark of a changed definition is seen.
- [x] Selecting, copying and clicking on the first row of the room take the formula, and not the definition.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui.
* **Depends on:** nothing.
* **Commands:** none new.
* **Points:** 2.
* **Split roles** (P100).
* **Model:** opus.

## As built

* `Rest::around` in pathlamp-layout's `paragraph.rs`: before the first formula a line of blanks has no row; further down one that the author wrote (`\`, `&#32;`) has.
* A row of a room is known by its picture (`drawing_rows` in `window.rs`) and not by equal source; `DocView::drawn_source` gives what a click and `Y` take.
* The line number of the first row, and `sel.yank target=location` there, are the definition's, as without pictures.
* Two breaks before the formula (`- [ ]`, `\`, `$$x$$`) leave the box on a row of its own: a break counts as text there.

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for all 7 red commits; full `ci` with `main` in it: 13,773 passed, 0 failed. No stress run: no thread, timeout or job order changes.
An opus review (300 random documents of 16 steps byte for byte as on `main`, 282 pairs with definitions and without, 7 wrong changes to the code, all caught) said "mend first": a line that shows nothing between two pictures had
lost its row and its mark. Mended with red tests. In kitty a ticked box is one cell with DejaVu Sans Mono; where no font has it but an emoji font, the emoji runs into the picture.
In this branch as well: a unit test of inline-formulas failed in a build without the feature `pictures`, and has its `cfg`.
