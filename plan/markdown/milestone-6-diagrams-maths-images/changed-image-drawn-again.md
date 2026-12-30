# An image that changes is drawn again

As a writer of a document
I want to see a changed image without a reload
so that I can work on a picture beside the text.

## Refinement

* Split from images-in-the-terminal on 2026-12-28, when it was checked against the code: 5 points had become 24.
* The directory is watched and filtered by name, so 500 images in one directory cost one watch. `Watch::sync` knows open documents only, and a change becomes `doc.reload`: images need a list of their own and an event of their own.
* Until then `doc.reload` reads the images again whose stamp is another. The first to leave 0.4, if it is to be shorter.

## Adjusted

2026-12-30, by the orchestrator against `image-view` (da27f8e34). 3 points became 5: the watch may not be made where a document's is.

* **What there is.** `pathlamp_fs::Watcher` watches a file's directory once for all files in it, keeps those asked for by name and debounces. `Images::take_over` (pathlamp-core `draw/images.rs`) looks again at every file after a reload and keeps the old picture until the new one is there: the same is wanted here for one file.
* **Not on the loop.** `Watcher::watch` asks the file for its stamp and the system for a watch of the directory. For a document that is done on the loop's thread (`Session::sync_watch`); for an image on a mount that hangs it would stop every key. So the worker that has looked at a file adds its watch, with the stamp it saw (`watch_as_read`), and a file that hangs is never watched.
* **A watcher of its own** beside that of the documents, made when the first image is looked at in a session with a change poster. A change comes to the loop as an event of its own, not as `doc.reload`: the document is not read again, and the cursor, the selection and a search stay.
* **Which files:** those the core looks for (1,000 at most) and may open (which-image-may-open). A missing one is watched if its directory is in the project and there. One outside the project or on the network is not watched, and nothing is said of it. A link is watched where it stands; a change of what it leads to elsewhere is seen at a reload, as today.
* A file written in steps gives several events: at most one look is under way for a file, and one waits. The rule that a file which is another at each look is text after three (`MOST_CHANGES`) is about one reload and may not turn an image that is saved often into text for good.
* Closing the document ends its watches; `view.images` or `view.draw` off ends them all, for then no file is looked at.
* **Contract** to write before it is given out: `docs/architecture.md`, the watch of images and its event. No command and no event of the API is new.

## Acceptance criteria

- [ ] An image saved in place, or put in its place by a rename, is drawn again, and the text stays where it is.
- [ ] One that goes shows its text, and one that comes is drawn.
- [ ] 500 images in one directory cost one watch and hold no turn.
- [ ] A directory whose answer never comes holds no key and no other image (a test with a gate).
- [ ] The cursor, a selection and a search in progress are as they were after a change of an image.
- [ ] Nothing outside the project is watched, and nothing at all with `view.images` off.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-fs, pathlamp-tui.
* **Depends on:** images-in-the-terminal.
* **Commands:** none new.
* **Points:** 5.
* **One implementer**, test-first (P129): the loop gets one event more and does no new work itself. A fresh agent reviews it. Stress before the merge.
* **Model:** opus: cross-cutting (core, fs, viewer, threads).
