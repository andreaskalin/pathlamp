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

## Acceptance criteria

- [ ] After the steps above the location is within the listing, and after
      the filter is cleared going to the entry gives line 25.
- [ ] The same for an entry in a directory whose folders were collapsed.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.
