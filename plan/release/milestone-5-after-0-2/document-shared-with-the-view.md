# The view does not copy the document it shows

As a reader of a large file
I want it in memory once
so that it opens sooner and leaves room for other programs.

## Refinement

* **Found 2026-12-27** by the test writer of large-tables-open; older. `view::follow` in pathlamp-tui takes a copy of
  the whole document (`current_document().into_owned()`), and the view keeps the text once more. For a CSV file
  of 5 MB that is some 400 MB again, and about a third of the time of the first drawing once tables are laid out
  by rows. A reload copies it again. The highlighting job copies it as well.
* **Measured 2026-12-27** by the implementer of large-tables-open, a CSV file of 5 MB, release build: of the first
  drawing in the real program `follow` takes 0.14 s, and `toc::refresh` **0.49 s**: it asks `doc.outline` for a
  file that has no headings, and by reading copies the open document for that. In markdown `implicit::refresh`
  takes another 0.22 s. What is asked at every opening must not go over or copy the whole document on the main
  loop.
* **To settle when it is adjusted:** the session holds the document behind an `Arc` and gives that out; what is
  woven into it (links that were found, drawings) makes a new one only where there is something to weave, and
  copies the blocks it changes and not all. What the socket and scripts get does not change.

## Acceptance criteria

- [ ] Opening, a reload and a switch back to a document hold it once, by a count of the bytes in use.
- [ ] The first drawing of a table of 100,000 rows takes at most a quarter of the time of `doc.open`, release build.
- [ ] Links woven in, highlighting and drawings behave as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After large-tables-open.
* **Points:** 3. **Model:** opus.
