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

- [x] After the steps above the location is within the listing, and after
      the filter is cleared going to the entry gives line 25.
- [x] The same for an entry in a directory whose folders were collapsed.
- [x] A search begun in a directory, a filter set and cleared, then
      `search.abort`: the place and view the search began at. While the
      filter is on, an abort goes to a place within the listing.
- [x] After a folder is expanded, line, column and offset of a place reached
      by Back agree.
- [x] `search.matches` of a directory listed again lie within it.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100).
* **Points:** 3 (1 before the review's three). **Model:** sonnet.

## Test writer's notes (2026-12-23)

Tests in `crates/pathlamp-core/tests`.

* **Filtered and collapsed:** `history_filtered_directory.rs`. Only the
  location reached is compared with the listing, not `nav.history`. "Keep
  the entry" is read as: also after the entry has been gone to and left
  again, the cursor not moved (`nav.back`, `nav.forward`, clear,
  `nav.back` gives line 25). A fix that only clamps fails there, since
  leaving writes the current location into the entry.
* **Not specified:** the filter cleared while standing at the entry. The
  cursor then goes where `dir.filter` puts it, and what the entry gets
  when it is left is not tested.
* **Search:** `search_filtered_directory.rs`. The start must be kept for a
  directory filtered, but brought within for good in a file opened again
  and a derived document (unit tests in `commands/open.rs`, and
  `accept_after_the_file_was_opened_again_records_no_place_past_its_end`).
  A search begun before a folder is collapsed and expanded again has no
  criterion and no test of its own.
* **Matches:** `search_matches_relisted.rs`; no matches at all passes.
* **Property:** `directory_places_props.rs`, apart from
  `history_places_props.rs` so that the saved seeds there stay as they are.
  It compares the current location and the matches, not the history.
* **Guards** that pass today: `mark.jump` (it already brings the mark within
  the listing and keeps it) and abort while still filtered.

**Orchestrator, 2026-12-23, on the writer's questions:**

* "Keep the entry" covers leaving it again: Back, Forward, clear the filter,
  Back gives the original line, unless the reader moved the cursor there
  meanwhile; then the entry is the place moved to, as everywhere.
* A filter cleared while standing at the entry: the cursor stays where
  `dir.filter` puts it today. Nothing new.
* A search begun before a folder is collapsed and expanded again is the same
  as with a filter, and is in this story.

## As built (2026-12-23)

All in `crates/pathlamp-core/src/commands/open.rs`.

* **The rule:** the history's entries and the start of a search in a
  directory are kept as they were (`keeps_places`), and the place shown is
  computed from the kept one, line, column, offset and view, when it is gone
  to (`shown_in`). In every other document they are brought within for good,
  as before, and going to one computes nothing.
* **Leaving:** when the place shown has another line or column than the kept
  one, `Open::show_kept` remembers the kept one (`brought_from`), and that is
  the place left (`Open::leaving`) until the reader moves the cursor. Moving
  away and back is a move, a scroll alone is not. A filter changed or
  cleared, or a folder expanded, meanwhile is none either: the entry stays,
  wherever that puts the cursor.
* **A filter set at an entry shown at its own place** (not brought within)
  records the place the filter puts the cursor at, as before the story.
* **Search:** `LiveSearch` has the place kept beside the start shown; begun
  at a place brought within, it keeps the entry's. `search.abort` and
  `search.accept` go back to it by `show_kept` too.
* **The screen after the help** over such a place is the one left
  (`help_over_reduced_directory.rs` in `crates/pathlamp-tui/tests`): once the
  cursor was moved, its place is recorded in the history, where `away.rs`
  finds it.
* **`doc.close`** that falls back to an entry of a filtered directory used to
  go past its end; it takes the same way as Back now.
* **Listed again** (`dir.open`, `dir.up`, or Back to a closed one): a new
  revision when it was open, so the old matches are gone, also when nothing
  changed. Its entries are kept too, since `dir.open` collapses the folders;
  if its files are gone, `nav.history` still lists the old line.

**Verified (orchestrator, 2026-12-23):** `xtask red` 14 of 14; full `xtask
ci` with `main` merged in passed (737 test binaries); after it only the
budget of one test was widened, 100 to 300 ms. An opus review before the
merge (45,000 random steps compared with `main`) found two regressions and
two smaller faults, fixed here. Accepted: under a filter several entries can
be shown at one line, so Back may seem to do nothing.
