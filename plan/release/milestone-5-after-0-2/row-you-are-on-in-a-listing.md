# The row you are on is seen on a folder too

As a reader who walks through a directory
I want to see which row I am on, on a folder as on a file
so that I know what `enter` opens.

## Refinement

* Seen by Andreas 2027-01-01 in kitty, on Linux and on Windows; so since 0.1.0. The row you are on is marked only by the overlay
  `cursor.line`, which adds bold, and `dir.directory` is bold already: from one folder to the next nothing changes but the status line.
* **Decided by Andreas 2027-01-01:** in a directory listing the row you are on is shown in reversed colours, files and folders alike. Text in
  ordinary documents keeps its bold line.
* **How** (the orchestrator of 0.4, against the code):
  * A new overlay class, `cursor.entry`: the row of a list that the cursor is on. Both built-in themes reverse it. Which of the two overlays
    a list takes is a parameter of who draws it, as `Look::overlay` of `pane_rows.rs` is already.
  * It is for a directory document and for the directory pane, which has the same fault. The outline has its `>` on the row, and a row of the
    history or of results is never bold, so these keep `cursor.line`.
  * A theme of the reader's own that sets only `cursor.line` gets the reversed row of its base theme in a listing; to have it otherwise it sets
    `cursor.entry`. `docs/configuration.md` says so.
  * **One row at most is reversed, the one `enter` acts on.** With something selected, in the cursor mode, or when `tab` has chosen an entry on
    another row, the row of the document has `cursor.line` as before.
  * With a selection of the mouse, outside the cursor mode, `enter` acts on the row still, if nothing says otherwise, and bold is not seen on a
    folder: there the text of the row is underlined as well, which is told apart from the selection's reverse (2027-01-01, asked for by the
    orchestrator of the project). If that grows past a small change it is left, and said here and in the demo.
  * What is reversed is what was bold: the text of the row in the document, the whole row in the pane.
  * A search match is drawn reversed, so on the reversed row it is not seen. There it stays reversed and is underlined; were its reverse
    turned off, a name that matches from end to end would look like a row without a mark.

## Acceptance criteria

- [ ] Two folders, arrow down: the first is drawn as it was before it had the cursor, and the second is reversed. The same between a file and a folder.
- [ ] A hidden entry and one that could not be read are reversed on the cursor's row and keep their colour.
- [ ] A match of a search on the row is seen, part of a name or all of it, and looks as before on the other rows.
- [ ] With something selected, in the cursor mode, and with `tab` on another row, no more than one row is reversed by the cursor or the focus, and the selection looks as before.
- [ ] With a selection of the mouse in a listing the row that `enter` acts on is seen, on a folder too, selected itself or not.
- [ ] The mark is there without colours (`NO_COLOR`), and on a name that is cut or wrapped.
- [ ] An empty listing is drawn as before.
- [ ] In the directory pane the row is reversed in the same way.
- [ ] A theme that sets `cursor.entry` changes the row; one that sets only `cursor.line` has the base theme's. Ordinary documents, results, the outline and the history are drawn as before.

## Execution notes

* **Crates:** pathlamp-theme, pathlamp-tui.
* **Depends on:** nothing.
* **Commands:** none new.
* **Points:** 2.
* **One implementer**, test-first (P129); a fresh agent reviews the diff.
* **Model:** sonnet.
