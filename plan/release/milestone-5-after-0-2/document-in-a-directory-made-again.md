# A document whose directory is made again is still followed

As a reader of generated documents
I want to see the new text also when the whole directory is made again
so that a build does not leave me with an old page.

## Refinement

* Found by reading on 2026-12-30, in the review of changed-image-drawn-again (markdown 6), where the same was seen for images: **not tried for documents yet**. A red test comes first; if it passes, the story is closed.
* `Watcher` (pathlamp-fs `watch.rs`) watches the directory of a file and counts the files it serves. When that directory is removed and made again, or another is moved to its place, the system's watch goes with the old one, but the count stays: nothing is watched, and no reload before the document is closed and opened mends it.
* changed-image-drawn-again makes the watcher tell that a directory itself has gone; here the documents use that: the file is watched anew when it is there again, and read again if it has changed. While it is away the text stays, as today for a file that is gone.
* The watch of a document is asked for on the loop's thread, as today; that is not changed here.

## Acceptance criteria

- [ ] `rm -rf dir`, `mkdir dir` and a new file of the same name: the new text is shown, and so are later changes.
- [ ] The same when another directory is moved to its place, and with two open documents in it.
- [ ] A directory that stays away costs no more than a look now and then, with a limit.

## Execution notes

* **Crates:** pathlamp-fs, pathlamp-core.
* **Depends on:** changed-image-drawn-again.
* **Commands:** none new.
* **Points:** 2.
* **One implementer**, test-first (P129).
* **Model:** sonnet.
