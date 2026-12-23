# Back to a replaced results list, and out of a search, go to a place that is there

As a reader
I want Back and Escape never to take me past the end of a document
so that I see something where I land.

## Refinement

* **Found 2026-12-23** by the review of history-corners-review; both older.
* **A results list replaced while it is shown.** `search.filter_lines row`,
  go to line 50, `search.filter_lines "row 7"`, `nav.back`: line 50 of a
  list of one line. `jump_derived` and then `jump` in
  `crates/pathlamp-core/src/commands/open.rs` write the place left into the
  history after the new list has been put in and its entries clamped.
* **`search.abort`** (`restore` in `commands/search.rs`) does not clamp: a
  search begun at line 55, the file closed, made two lines long and opened
  again, abort: line 55 of 2.
* history-corners-review has the shared clamp (`place_in`, `within`).

## Acceptance criteria

- [x] After the steps above the place reached, and every history entry, is
      within its document.
- [x] A search begun in a file that was then closed, made shorter and
      opened again: `search.abort`, `search.start` over it, `search.update`
      with no match and `search.accept` leave the location, the view and
      every history entry within the document. In an unchanged file an
      abort restores the exact place and view.
- [x] A random sequence of the core's navigation commands over files that
      change leaves no location or history entry outside its document
      (property).

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100). After
  history-corners-review.
* **Points:** 2. **Model:** sonnet.

## Test writer's notes (2026-12-23)

Tests in `crates/pathlamp-core/tests`; "within" is in
`places_support/mod.rs`: a line the text has, offset, line and column
that are one position of it, and a view's top line not past the last
line. A document that is not open is not checked.

* **Replaced list:** `history_replaced_results.rs` (`nav.back`,
  `nav.jump`, `nav.history` alone). The list is filtered again with
  `path` naming the file; without it the current document, the list
  itself, is filtered and a new list made. "Go to line 50" is
  `nav.update`: `nav.goto` takes a results list's id for a relative
  path (error 1001).
* **Abort:** `search_abort_place.rs`, the file opened again shorter or
  empty, and `search.start` over such a search, which restores the same
  way. The test of an unchanged file passes already: a `test:` commit.
* **Property:** `history_places_props.rs`. It finds both faults, but 256
  random cases do not meet one every time; the two saved seeds do.
* **Out of a search, added:** `search_abort_place.rs` also has
  `search.update` with no match and `search.accept`, and the property
  has both commands. Its saved seeds are new, the generator having
  changed: one for the replaced list, two for a stale search.
* **The stale match:** `search.accept` also goes past the end by the
  match found in the old text (line 56 of 2), so bringing the start
  within the new text is not enough for it. That test lets the command
  refuse.

**Orchestrator, 2026-12-23:** `search.update` and `search.accept` are taken
into the story: the same cause, the search's stale start. Preferred: bring
that start within the document where the document is opened again
(`Open::insert`), as the history's entries are, rather than in each command.

## As built (2026-12-23)

* **Replaced list:** `Open::jump` writes the place left into the history
  before the new document is added, so `Open::insert` brings it within the
  new list with the other entries. The place left and the new list are two
  entries, also when both are then line 1.
* **Replaced in place** (`Open::replace_derived`: the help, the changes and
  symbol lists built afresh): its history entries, and the top line of the
  view shown, are kept within the new text too. Found while building; an
  older fault.
* **A search in a file opened again** is made again, as over `doc.reload`
  and by the same code (`Open::research`): the matches, the current match
  and the pattern of `search.next` are of the text now. The start keeps its
  line and column, or the nearest place the text has. A reload has the old
  text and finds the start's line again after lines were put in above it;
  that is the one difference (`search_reopened.rs`). The cost is that of a
  reload, on the main loop: with 20 MB and a regex 0.8 s more in a debug
  build, both ways; nothing without a search in the file.
* **A search in a document replaced in place** (a derived one, or a
  directory filtered, expanded or collapsed) is made again in the same way.
* **Left:** the history's entries of a directory that is filtered may lie
  past the end of the filtered list. Bringing them within it would lose
  their places when the filter is cleared.

**Verified (orchestrator, 2026-12-23):** every red commit red; full `xtask
ci` with `main` merged in passed. An opus review before the merge, 1200
random sequences compared with `main`: no place outside its document but in
filtered or expanded directories (back-to-filtered-directory, which also
has the one regression found: a filter set during a search moves the place
the search began).
