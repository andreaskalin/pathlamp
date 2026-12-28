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
* **Settled 2026-12-28, after the tests:**
  * A document in which a job found links is there twice in the session itself: as it was opened, and as the job wove it. That stays; the view adds none. "Once" is so meant.
  * A copy of a document shares its text already (`TextStore`), so what counts is its blocks. The view's `selection::Source` is a twentieth of that at most and may stay.
  * What reads an open document includes `sym.outline`, `nav.goto`, `nav.back` and `mark.jump`: none of them copies it.
  * Which kinds have an outline is not told by the kind alone: a document of kind `text` may be data by what it holds, and then has one. The core answers that, in one place that `doc.outline` uses too.
  * The highlighting job is not started for a document that has nothing to highlight, if that is a small change; else it takes the `Arc` as well.
  * Seen, a story of its own: links-after-a-reload-while-looked-for.
* **Review 2026-12-28** (opus; 1,850 twin walks, 90,000 steps, against the state before): one regression, mended. A file without an extension that is markdown, has a link found in it, and is text or source after a reload: `nav.follow`
  took the link of the old text. Otherwise equal; a table of 60,000 rows opens in 100 ms and not 327, and the memory is half. Memory does not grow over 720 reloads.

## Acceptance criteria

- [x] Opening, a reload and a switch back to a document hold it once (as settled below the refinement), by a count of the bytes in use.
- [x] The first drawing of a table of 100,000 rows takes at most a quarter of the time of `doc.open`, release build.
- [x] Links woven in, highlighting and drawings behave as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After large-tables-open.
* **Points:** 3. **Model:** opus.

**Verified 2026-12-28:** 9 red tests proven, and 5 more of the implementer's. The session holds `Arc<Document>`s and everything that reads one shares it. What the view adds went from 1.06 to 1.14 copies to 0.06 to 0.14, with
jobs from 2 to 3 copies to 0.13 at most. The first drawing of 100,000 rows takes 0.07 to 0.13 of the time of `doc.open` (release build). The stored links are woven only into the document that is open (`links::current`), after the regression that the
review found. Full `ci` joined with the mends of github-run-is-green (361b22c5): passed, 13,796 tests.
