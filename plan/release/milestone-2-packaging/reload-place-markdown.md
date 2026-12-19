# A reload keeps the place in hard-wrapped markdown

As a reader of a markdown file an agent is writing
I want a reload of unchanged text to move nothing
so that I am not pulled back at every save.

## Refinement

* **Found 2026-12-19** by the day's review; older than that day.
  reload-keeps-screen has no markdown case.
* In a paragraph joined from several source lines, a source line can start
  in the middle of a row. With the cursor on a later row of that line,
  the `holding < first` branch of `show_held`
  (`crates/pathlamp-tui/src/view.rs`, about line 978) moves it back to the
  row where the line starts, and the top with it.
* Measured at 40x12, 280 reloads of the unchanged file each: the place
  moved in 130 to 138 of them for the four markdown fixtures (138 for one
  of them before reload-keeps-screen), in none for text, code and
  JSON Lines.
* With the column cursor on an empty row, a reload moves it one row down:
  in markdown, and in formatted JSON Lines (106 of 280 reloads; the blank
  row between records).
* Already fixed by reload-place-regressions: a reload with the cursor on
  a later line of the last paragraph went to the top of the document.

## Acceptance criteria

- [ ] A reload of an unchanged markdown file moves neither cursor, top
      nor screen, at every place of the markdown fixtures (a sweep or a
      property test), with the column cursor on and off; the same for
  formatted JSON Lines.
- [ ] Lines inserted above keep the cursor on its text and its row.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  reload-place-regressions (the same function).
* **Points:** 3. **Model:** sonnet (writer), sonnet (implementer).
