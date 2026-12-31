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
  * A piece that moves has to be deleted at its old place. Placed again under the same number without that, it is right in kitty, but zellij 0.45.1 leaves a strip of the old place on the screen. So each piece costs a scroll some 105 bytes, and there should be few.
* A picture that is no longer near the screen is not sent on.
* Adjusted 2026-12-30, from 3 to 5 points. How it is built:
  * pathlamp-draw makes the pieces, since it has the pixels: `image_bitmap` gives `pieces`, each a PNG of whole cells with its place in the picture. One piece if the PNG is at most 75,000 bytes (100 KB as it is sent), and otherwise as few as keep each within that; a piece of one cell may be larger.
  * A `Picture` of pathlamp-term consists of such pieces, each with an id of its own in the terminal. A `Placement` stays that of a whole picture with its part; the engine places the pieces that the part touches. So the viewer, the popups over a picture and the rooms change little or not at all.
  * What a frame cuts off is one piece. Pieces that are there are placed anew and not sent again. Those on the screen are sent first, from the top, and seen as they come.
  * Formulas are small and stay one piece.
* That a picture is sent again after a resize or three pages away is a story of its own: picture-is-not-sent-again.

## Acceptance criteria

- [ ] With another picture on the screen and a key every 200 ms, a photograph of 12 megapixels comes at 1 MB/s in no more than twice the time it takes at rest (a test that counts bytes and turns, not time).
- [ ] A piece that the terminal has is not sent again when a frame cuts off another one (a property over random frames and turns).
- [ ] The pieces of a picture, put together, are the picture pixel by pixel, none over the limit but one of a single cell (a property over sizes, cells and contents).
- [ ] A part of a picture shows the right part of each piece, also under a popup and scrolled by rows and columns (a property against the picture in one piece).
- [ ] What is on the screen in the end is what a fresh viewer shows, and nothing stays in the terminal after a scroll, a resize, Ctrl-Z or quit.
- [ ] No key waits longer than before on a line of 1 MB/s or faster (limited 2026-12-31: on a slower one a key that moves a large photograph waits for the placing of its pieces, and the guide says so).

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-term, pathlamp-core, pathlamp-tui.
* **Depends on:** images-in-the-terminal.
* **Commands:** none new.
* **Points:** 5.
* **Split roles** (P129): the main loop sends the pictures.
* **Model:** sonnet for the tests; opus for the implementer: the main loop and the state of the terminal.
