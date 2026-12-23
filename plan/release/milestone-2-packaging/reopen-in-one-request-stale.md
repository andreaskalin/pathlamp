# A document closed and opened again in one request shows its new text

As a script author
I want the screen to show the document I just opened again
so that the reader does not look at old text.

## Refinement

* **Found 2026-12-23** by the review of stdin-read-on-loop; for standard
  input new with that story, for files older.
* `-` is open at revision 1; more arrives, and within the 100 ms window one
  JSON-RPC batch array closes `-` and opens it. `doc.text` has the new
  text, `view.render` the old, until more arrives; for good when the stream
  has ended (10 of 10). A file changed, then closed and opened in one batch,
  was stale in one run on `main`.
* Cause (from reading): the document starts at revision 1 again, so
  `follow` in `crates/pathlamp-tui/src/view.rs` sees the same id and
  revision and keeps its layout. Separate requests are right, since the
  view sees the close between them.

## Acceptance criteria

- [ ] After a batch of `doc.close` and `doc.open` of the same path,
      `view.render` shows the text `doc.text` gives, for standard input
      (stream open and ended) and for a changed file.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
