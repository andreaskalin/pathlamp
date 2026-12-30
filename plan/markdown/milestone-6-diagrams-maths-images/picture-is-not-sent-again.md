# A picture that the terminal has is not sent again

As a reader on a slow line
I want a picture I have seen to be there at once when I come back to it
so that paging down and up, or a window of another size, costs no waiting.

## Refinement

* Found by the review of images-in-the-terminal, 2026-12-30: a picture is sent again although the core still has its bitmap. The viewer forgets one that is more than a screen away, so three pages down and up send a photograph of 2.4 MB again, 4 s at 1 MB/s; and a resize by one row erases and sends all pictures again, though no room changes. Formulas do the same.
* The terminal layer already keeps pictures within a limit of bytes and deletes the oldest first. The viewer gives a bitmap it meets again a new id, so the one that is kept is not found.
* To find out: whether kitty and zellij keep pictures and placements over a resize, and what they do with those of another size of a cell.

## Acceptance criteria

- [ ] Three pages down and up again send no byte of a picture that is within the limit.
- [ ] A resize that changes neither the size of a cell nor a room sends no picture again.
- [ ] What the terminal keeps stays within the limit, and nothing stays in it after quit, Ctrl-Z or another document.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui.
* **Depends on:** photograph-comes-while-scrolling.
* **Commands:** none new.
* **Points:** 3.
* **Split roles** (P129): the main loop sends the pictures.
* **Model:** sonnet for the tests; opus for the implementer: the main loop and the state of the terminal.
