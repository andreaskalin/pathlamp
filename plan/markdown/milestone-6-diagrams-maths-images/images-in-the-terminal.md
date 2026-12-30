# Images are shown where the terminal can

As a reader
I want the images of a document shown in place
so that I see what the text talks about.

## Refinement

* Split from images-in-the-terminal on 2026-12-28, when it was checked against the code: 5 points had become 24. This one is the last step, which the reader sees; before it are image-without-a-picture, which-image-may-open, image-bitmap and images-in-the-core.
* An image alone on its line has a room, as a formula on a line of its own has (formula-in-a-paragraph): the cursor moves over it row by row, and the
  selection and the cursor are shown at its two edge columns.
* **A room has a link.** Today it has none, and `Tab`, the link hints and a click find links by the runs of a row: an image within a link has to be followed as its text is, and one without leads to its own file as today.
* What copies, selects and searches takes the image's source; a search in its alt text opens it to its text, as it does a formula.
* In a sentence, a heading and a table cell, two on a line, and as html: the text of image-without-a-picture.
* **Decided 2026-12-29:** the blank run of each row of a room has the link, and a room is one link however many rows it has; nothing is underlined in it. A picture is padded to whole cells at the right and below, never stretched.
* **Sending:** a turn sends 64 kB or 8 ms. By reckoning a photograph on 190 × 50 cells of 20 × 40 pixels is 5 MB and some 100 turns, and one that moves while it is sent begins again.
  So on a slow line it may never arrive while the reader scrolls: to be measured, and the picture made smaller if so. The PNG is copied in the loop today, which has to go.
* Limits, formats and which files may be opened are in the stories before it. Not here: html `<img>`, SVG files, and a light ground under a drawing with alpha on a dark theme.

## Acceptance criteria

- [x] An image file a document refers to is shown where the terminal can show pictures, and as `[image: alt]` with its link elsewhere; in a list, a quote and a footnote too.
- [x] An image on the network, a missing file, one outside the project, a directory and a named pipe show the text; nothing is fetched and nothing hangs.
- [x] `Tab`, a hint and a click on the picture follow its link, or that round it.
- [x] Scrolling, resizing, panes and Ctrl-Z leave no remains (PTY test on the placements).
- [x] While a 12-megapixel photograph is decoded and sent, a key is answered in the next frame.
- [x] A walk with images, formulas and diagrams shows in the end what a fresh viewer does.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui, pathlamp-core.
* **Depends on:** images-in-the-core, image-without-a-picture.
* **Commands:** none new.
* **Points:** 5.
* **Split roles** (P129): the main loop sends the pictures. Stress before the merge; looked at in kitty and in zellij.
* **Model:** opus: cross-cutting (layout, viewer, core, terminal).

## As built

* The room of an image has its link on every row (pathlamp-layout `picture.rs`), and its bitmap is padded to whole cells (pathlamp-draw `fit.rs`). The loop shares the PNG with the terminal's picture and copies none.
* The focus of a picture's link: the two columns beside it are reversed on every row, also while the room is empty. The cursor's line is not marked on a picture, as for formulas; the status line says where it is.
* A picture that is more than a screen away, and every one at a resize, is sent again: in photograph-comes-while-scrolling.

**Verified** 2026-12-30 by the orchestrator: the diffs read; `red` proven for all red commits (a1ca7c4bb by hand); an opus review (600 walks, slow lines, sizes, 16 mutations) with its one fault mended test-first; `ci --affected` with `main` in it, 14,734 passed; the crates without `pictures`, 8,486 passed; five stress rounds on one CPU, 515 tests each; looked at in kitty and zellij on a hidden screen.
