# A document whose directory is made again is still followed

As a reader of generated documents
I want to see the new text also when the whole directory is made again
so that a build does not leave me with an old page.

## Refinement

* **0.4, low priority** (Andreas, 2026-12-31): an edge case, taken here because changed-image-drawn-again does the watcher's part anyway. If it grows past 2 points, stop: it then goes to "Bugs to triage" in the backlog.
* Found by reading on 2026-12-30, in the review of changed-image-drawn-again. **Tried on 2026-12-31** in the viewer, three times each way; 0.2.2 and `main` do the same, and say nothing:
  * directory removed, made again and a new file at once, or another directory moved to its place: the new text is shown, every later write is missed;
  * the same with 1 s between: the new text is never shown;
  * fine: a file written in place or replaced by a rename, a directory that is only emptied.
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
