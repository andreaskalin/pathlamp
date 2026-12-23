# Back to a filtered directory goes to a place that is there

As a reader
I want Back to take me to a line the filtered listing has
so that I see something where I land.

## Refinement

* **Found 2026-12-23** by the implementer of
  replaced-results-and-abort-place; older.
* `dir.open` a directory of 30 files; go to line 25; `doc.open` one of the
  files; `dir.open` the directory again; `dir.filter text=f12` (one match);
  `nav.back count=2`: line 25 of 1. `Open::replace_directory` does not bring
  the history's entries within the listing.
* It must not simply do so: a filter is temporary, and an entry brought to
  line 1 would stay there when the filter is cleared. Bring the place within
  the listing when going to the entry, and keep the entry.

* **Added from the review of replaced-results-and-abort-place:**
  * **The search's start** has the same trouble, new with that story: 60
    entries, cursor on line 40, `search.start f5`, `dir.filter f1` (10
    left), `dir.filter ""`, `search.abort`: line 10, where it was line 40
    with its view before. `replace_directory` brings the start within the
    filtered listing for good.
  * **Expanding a folder**: a history entry's line is still there, but its
    offset is of another column (offset 26 is 5:4, not 5:1).
  * **Highlights of a directory listed again** (older): search and accept,
    change its files, `dir.open` it: `search.matches` gives ranges past the
    end. The listing has the old revision and no search is in progress.

## Acceptance criteria

- [ ] After the steps above the location is within the listing, and after
      the filter is cleared going to the entry gives line 25.
- [ ] The same for an entry in a directory whose folders were collapsed.
- [ ] A search begun in a directory, a filter set and cleared, then
      `search.abort`: the place and view the search began at. While the
      filter is on, an abort goes to a place within the listing.
- [ ] After a folder is expanded, line, column and offset of a place reached
      by Back agree.
- [ ] `search.matches` of a directory listed again lie within it.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100).
* **Points:** 3 (1 before the review's three). **Model:** sonnet.
