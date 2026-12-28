# A screen full of formulas is as quick as another

As a reader of a page of formulas on a large screen
I want each key answered at once
so that a table of symbols is as easy to walk through as a page of text.

## Refinement

* Split from many-formulas-stop-nothing on 2026-12-28.
* A `j` takes 1.3 ms with 38 formulas on the screen, 10 with 656 and 57 to 103 with 1,752: five searches through a list, each done once for each picture.
  At 2,200 pictures: 58 % in pathlamp-term, which looks for the next picture to send (`next_picture` with `has`), 17 % in the viewer's `formulas::refresh`,
  15 % in `render_screen` (`picture_of`, `Rooms::mark`), 7 % in `present` (`contains`).
* **Tried:** look-ups by key in their place: 600 pictures 17 to 3.3 ms, 1,400 31 to 5.2, 2,200 23 to 5.6.
* The set of pictures that the terminal has whole must follow every change of what is held.

## Acceptance criteria

- [ ] The work of a frame grows with the number of pictures on the screen and not faster: a test that counts look-ups or
      comparisons, or takes the time of four times as many in turns.
- [ ] The bytes written to the terminal are the same as before, over random frames that add, move, change and remove pictures: a property.
- [ ] The walks pass.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui.
* **Depends on:** many-formulas-stop-nothing.
* **Commands:** none new.
* **Points:** 3.
* **Split roles** (P100).
* **Model:** opus.
