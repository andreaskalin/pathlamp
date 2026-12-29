# The core has the images of a document

As a reader
I want images to be read and decoded beside my reading
so that a slow disk or a large photograph never holds a key.

## Refinement

* Split from images-in-the-terminal on 2026-12-28, when it was checked against the code: 5 points had become 24.
* A `DrawnId` for an image, as for a formula in a paragraph: a block and a place in it. Which ones: an image alone on its line, that begins its paragraph or stands between two breaks. The gates of `draw.rs` know diagrams and TeX only.
* **Room:** its own pixels in cells, scaled down to the width of the text and to three quarters of the height of the area. The height is a new thing that the client says; it must not be part of `PictureLook`, or each change of it would drop the bitmaps of the formulas.
* **Threads:** images have a count of their own, one at a time. A read on a hung mount cannot be ended, and four such would else stop all formulas and diagrams. After a hung one the others go on with one thread more, twice at most.
* **Store:** by file, its stamp and its room, with 32 MB of its own beside what is on the screen. Sizes stay when bitmaps go. Everything goes through `Kept::change`.
* **From the review of which-image-may-open:** `ImageRoot::of` is made once for a document, with an absolute path, and with a home directory also when `HOME` is not set; `open` does not say that a file is an image, the decoder does;
  an image whose path goes through 40 long links takes half a second in a debug build, so a document has a limit on how many images are looked for beside the screen.
* **Decided 2026-12-29:** a read that has not answered in 5 seconds counts as hung; at most 1,000 images of a document are looked for; sizes that are ready together come in together; an image that the decoder refuses goes back to its text.
* **The switch:** `view.images`, default on, for image files alone; `view.draw` off turns all off (P126).

## Acceptance criteria

- [ ] The size is known before the image is decoded, and the room is right from then on.
- [ ] With a file whose read never ends, formulas, diagrams and the other images are drawn: a test with a gate.
- [ ] A new height of the area draws no formula again. 500 images and one document hold no turn longer than a frame.
- [ ] With `view.images` or `view.draw` off no file is looked at.
- [ ] The property of the kept drawings has images in it.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-config, pathlamp-layout.
* **Depends on:** which-image-may-open, image-bitmap.
* **Commands:** none new.
* **Points:** 5.
* **One implementer**, test-first (P129).
* **Model:** opus: cross-cutting (core, configuration, layout, threads).
