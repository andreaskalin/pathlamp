# A large image comes also while the reader scrolls

As a reader on a slow line
I want a photograph to come while I scroll
so that I need not stop and wait for it.

## Refinement

* Measured 2026-12-29 by the implementer of images-in-the-terminal, with a photograph of 12 megapixels on 190 x 50 cells of 20 x 40 pixels: a PNG of 5.4 MB, 7.3 MB as it is sent. At rest it is there in 7.5 s at 1 MB/s and 0.9 s at 10 MB/s, and so while it is scrolled alone; no key waits longer than 29 ms.
* With another picture on the screen each scroll moves that one's placement, which cuts the sending off, and it begins again: with a key every 200 ms it was cut off 62 times and did not come while the keys did at 1 MB/s; at 10 MB/s it took 3.6 s.
* Found out 2026-12-30 in the text of the kitty graphics protocol: a placement may not be changed between the chunks of a picture. "The client **must** finish sending all chunks for a single image before sending any other graphics related escape codes", and any delete command aborts a partial upload. What kitty and zellij do with a placement there has not been tried, and is not to be relied on.
* So, decided by the orchestrator: a large picture is sent in pieces of whole cells, each a picture of its own with its own placement, so that a cut loses one piece only. A piece is to be sent in less time than there is between two keys on the slow line above (200 ms at 1 MB/s), so at most about 100 KB as it is sent. Not chosen: a smaller picture first and the full one at rest, which is unsharp while one scrolls and needs a second bitmap.
* Tried 2026-12-30 with a made-up photograph, sent as pathlamp sends its pictures:
  * No seam: on a hidden screen, kitty 0.45.0 and zellij 0.45.1 in it show the same pixels for one picture, for bands one row high and for tiles of 2 rows by 10 columns (cells of 9 x 17 pixels, nothing scrolled).
  * The pieces cost next to nothing. A picture of 99 x 37 cells of 20 x 40 pixels is 6.3 MB as it is sent; 74 pieces of 1 row by 50 columns are 0.5 % more and at most 87 KB each, 370 pieces of 1 row by 10 columns 2.1 % more.
  * Bands over the whole width are not enough: one row of that picture is 172 KB. The pieces are divided by columns too, by their size in bytes. A chart is small and stays one picture.
* A picture that is no longer near the screen is not sent on.
* Found by the review of images-in-the-terminal, 2026-12-30: a picture is sent again although the core still has its bitmap. The viewer forgets one that is more than a screen away, so three pages down and up send a photograph of 2.4 MB again, 4 s at 1 MB/s; and a resize by one row erases and sends all pictures again, though no room changes. Formulas do the same.
  To weigh here: keep the last few pictures in the terminal within a limit of bytes, and after a resize place again what the terminal still has. If it does not fit in the points, a story of its own.

## Acceptance criteria

- [ ] With another picture on the screen and a key every 200 ms, a photograph of 12 megapixels comes at 1 MB/s in no more than twice the time it takes at rest (a test that counts bytes and turns, not time).
- [ ] What is on the screen in the end is what a fresh viewer shows, and nothing stays in the terminal after a scroll, a resize, Ctrl-Z or quit.
- [ ] No key waits longer than before.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui; pathlamp-draw if it is made in bands.
* **Depends on:** images-in-the-terminal.
* **Commands:** none new.
* **Points:** 3.
* **Split roles** (P129): the main loop sends the pictures.
* **Model:** sonnet for the tests; opus for the implementer: the main loop and the state of the terminal.
