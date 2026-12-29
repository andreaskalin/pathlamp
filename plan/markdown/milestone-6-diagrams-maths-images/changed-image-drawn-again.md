# An image that changes is drawn again

As a writer of a document
I want to see a changed image without a reload
so that I can work on a picture beside the text.

## Refinement

* Split from images-in-the-terminal on 2026-12-28, when it was checked against the code: 5 points had become 24.
* The directory is watched and filtered by name, so 500 images in one directory cost one watch. `Watch::sync` knows open documents only, and a change becomes `doc.reload`: images need a list of their own and an event of their own.
* Until then `doc.reload` reads the images again whose stamp is another. The first to leave 0.4, if it is to be shorter.

## Acceptance criteria

- [ ] An image saved in place, or put in its place by a rename, is drawn again, and the text stays where it is.
- [ ] One that goes shows its text, and one that comes is drawn.
- [ ] 500 images in one directory cost one watch and hold no turn.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-fs.
* **Depends on:** images-in-the-terminal.
* **Commands:** none new.
* **Points:** 3.
* **One implementer**, test-first (P129).
* **Model:** sonnet: well specified.
