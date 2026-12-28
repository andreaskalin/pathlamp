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
* **Measured again 2026-12-28** (main, release build): a CSV file of 100,000 rows, 4.5 MB: first screen after 0.66 s, 475 MB in use, 507 at the most.
* **Settled 2026-12-28 (the contract of the crates, not of the command API):** nothing changes an open document in place, so `Open` holds `Arc<Document>`s, and
  `Session::current_document` gives `Option<Arc<Document>>`: the one that is held, or the one that the detection job wove (`current_woven`, which it takes over), or, where
  neither is there yet and links were found, a new one. `current_plain` stays, borrowed. `follow` keeps the `Arc` and compares by pointer before it compares by value.
* `doc.outline`, `doc.blocks` and the others that read an open document take the `Arc` instead of `document.clone()` (`crates/pathlamp-core/src/commands/doc.rs`), and so do the jobs for
  highlighting and links. `toc::refresh` does not ask for the outline of a kind that has none. What the socket and scripts get does not change.
* The view's own copy of the text (`selection::Source`) is counted and named; it goes too if it can be a reference into the document's text without a change of what a selection is over.
  If not, say so: then the first criterion counts the document, not its text.
* After room-in-a-line and inline-formulas (markdown 6), which change `view.rs`.

## Acceptance criteria

- [ ] Opening, a reload and a switch back to a document hold it once, by a count of the bytes in use.
- [ ] The first drawing of a table of 100,000 rows takes at most a quarter of the time of `doc.open`, release build.
- [ ] Links woven in, highlighting and drawings behave as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After large-tables-open.
* **Points:** 3. **Model:** opus.
