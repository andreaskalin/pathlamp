# A picture that the terminal has is not sent again

As a reader on a slow line
I want a picture I have seen to be there at once when I come back to it
so that paging down and up, or a window of another size, costs no waiting.

## Refinement

* Found by the review of images-in-the-terminal, 2026-12-30: a picture is sent again although the core still has its bitmap. The viewer forgets one that is more than a screen away, so three pages down and up send a photograph of 2.4 MB again, 4 s at 1 MB/s; and a resize by one row erases and sends all pictures again, though no room changes. Formulas do the same.
* The terminal layer already keeps pictures within a limit of bytes and deletes the oldest first. The viewer gives a bitmap it meets again a new id, so the one that is kept is not found.
* Tried 2026-12-31 on a hidden screen, kitty 0.45.0 and zellij 0.45.1 in it, with one picture placed and one only sent, placed again without sending:
  * Over a resize of the window both keep the data and the placements.
  * It is our own erasing, `ESC[2J`, that loses them: in kitty the data of every picture, placed or not, also when its placement was taken away first; in zellij the data of those that are placed.
  * With `ESC[H ESC[J` (erase from the cursor to the end) both keep all data. The placements stay on the screen too, so each is taken away by its number, before the erasing.
* Adjusted 2026-12-31. How it is built:
  * pathlamp-term: a frame has a second way to erase the screen, which writes `ESC[H ESC[J` and keeps what the terminal has: the engine takes away every placement and places anew, and a picture half sent is cut off as by any frame. `Frame::clear` stays as it is, with its doubt about all pictures.
  * pathlamp-tui: a full redraw because the size changed uses the new way. `view.redraw`, a resume, and a redraw after a frame that failed use the old one: they are the reader's means when the screen or the pictures are wrong.
  * pathlamp-tui: `formulas.rs` remembers the pictures it has made, by their content as it finds equal ones now, beyond the screen and one each way. The limit is that of the terminal layer (64 MiB of PNG, 160 MiB of pixels), those not shown for the longest go first, and those near the screen always stay. The bytes are shared with the core while it has them.
  * With another size of a cell all are dropped, with another ink those of formulas, as now. A document that is opened again finds its pictures.
* **Not in zellij** (decided 2026-12-31, after the review). There pictures were lost after some 100 large ones, and only `view.redraw` brought them back. By the source of zellij 0.45.1 the whole session, all panes and programs, has one store of 320 MiB; it counts each image and one scaled copy for every size in cells it was shown at, frees the copies only with the image, and tells nobody what it drops. So no limit of ours is safe. In zellij pathlamp does as before this story: a picture more than a screen away is made anew, and a resize clears the screen. zellij is known by `ZELLIJ` or by its answer to the query of the version, which works over ssh. What was lost then is little: zellij sends its own terminal the pixels again for each new size.
  * Ruled out for now: errors of placements asked for (`q=1`) and a lost picture sent again. It is the only way that sees a loss, but an answer that comes late and in two parts can be read as keys today.
* Cells of another size need no trial: such pictures are made anew.

## Acceptance criteria

- [ ] Three pages down and up again send no byte of a picture that is within the limit.
- [ ] A resize that changes neither the size of a cell nor a room sends no picture again, and leaves no placement where it was before.
- [ ] In zellij, known by its variable or by its answer, a picture that comes back from more than a screen away is sent again, and so are those on the screen after a resize.
- [ ] `view.redraw` and a resume send the pictures on the screen again.
- [ ] What the terminal keeps, and what the viewer remembers, stays within the limit but for what is near the screen, also while no document is shown (a property over random scrolls, resizes and documents). Nothing stays in the terminal after quit or Ctrl-Z, and no picture of a document on the screen after another is opened.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui.
* **Depends on:** photograph-comes-while-scrolling.
* **Commands:** none new.
* **Points:** 3.
* **Split roles** (P129): the main loop sends the pictures.
* **Model:** sonnet for the tests; opus for the implementer: the main loop and the state of the terminal.
