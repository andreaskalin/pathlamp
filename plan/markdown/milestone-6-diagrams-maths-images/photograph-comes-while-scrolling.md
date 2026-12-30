# A large image comes also while the reader scrolls

As a reader on a slow line
I want a photograph to come while I scroll
so that I need not stop and wait for it.

## Refinement

* Measured 2026-12-29 by the implementer of images-in-the-terminal, with a photograph of 12 megapixels on 190 x 50 cells of 20 x 40 pixels: a PNG of 5.4 MB, 7.3 MB as it is sent. At rest it is there in 7.5 s at 1 MB/s and 0.9 s at 10 MB/s, and so while it is scrolled alone; no key waits longer than 29 ms.
* With another picture on the screen each scroll moves that one's placement, which cuts the sending off, and it begins again: with a key every 200 ms it was cut off 62 times and did not come while the keys did at 1 MB/s; at 10 MB/s it took 3.6 s.
* To find out first, in the protocol's text and in kitty and zellij: whether a placement may be changed between the chunks of a picture. From memory it may not.
* If it may not, two ways to compare: a large picture is sent in bands, each a picture of its own with its own placement, so that a cut loses one band only; or a smaller one is sent first, a quarter of the bytes, and the full one at rest. Bands lose no sharpness and need no second bitmap, but more placements.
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
