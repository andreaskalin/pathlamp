# A mark in a file opened again shorter stays within it after a reload

As a reader
I want a mark to take me to a place the file has
so that I see something where I land, and the tests do not fail by chance.

## Refinement

* **Found 2026-12-23** by the property `history_places_props` at 3000 cases
  (one run of three), in back-to-filtered-directory; older. The usual 256
  cases can hit it too, so it can fail a CI run by chance: **do it soon**.
* Shrunk case, in the property's commands: `Write(0, 2), Help(false),
  Goto(0, 7), Goto(0, 1), Close(0), Open(0), Cursor(1), Reload(None),
  JumpMark("'")`: `mark.jump '` ends at line 3 of a file of two lines.
  The seed line for `history_places_props.proptest-regressions`:
  `cc a7b466fac2334b5c462be3871e941c88369dfd089c7da89e1fe2a487384d6dd2`
* Likely cause (from reading, not proven): marks are not brought within a
  file that is opened again shorter, as history entries are, and the next
  `doc.reload` anchors the stale mark again at the position after the last
  line break.

## Acceptance criteria

- [x] The case above, with the seed committed.
- [x] A mark set by name, and `'`, in a file closed, made shorter, opened
      again and reloaded: `mark.jump` and `mark.list` give a place within it.
      A mark in an unchanged file stays exact.
- [x] `mark.get` and `mark.list` give a place within the file, with line,
      column and offset agreeing, as soon as it is open again, also when it
      grew while it was closed; a reload after that finds the line the mark
      was on when the file was opened again.
- [x] The property passes 20000 cases.

## Execution notes

* **Crates:** pathlamp-core, perhaps pathlamp-nav. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

Tests in `crates/pathlamp-core/tests`; the seed is added to
`history_places_props.proptest-regressions` and replays the case above.

* **`mark_reopened_shorter.rs`**, seven red tests: `'`, a local and a global
  mark at line 55 of 60 (the shrunk case: `'` at line 7). `mark.get` and
  `mark.list` are asked for a place within the file as soon as it is opened
  again, also with no reload; today they give line 55 of 2.
* **Guards** that pass today: unchanged file over close, open and reload; a
  file grown above its marks after it was opened again, found by the reload;
  a directory's marks, listed again with the folder collapsed, keep their
  line. `mark.jump` in a filtered directory is guarded already
  (`history_filtered_directory.rs`).
* **Not covered by a criterion:** a file that grew, or changed otherwise,
  *while closed* and was opened again: `mark.get` still gives the old offset
  with the old line and column, which are not one position any more (probe:
  three lines added above, line 55 column 3 keeps offset 371). A later
  `doc.reload` takes the offset, so the mark moves to another line.
* The property without the new seed passed one run of 5000 cases.

**Orchestrator, 2026-12-23:** a file that grew while it was closed is taken
into the story (the implementer writes its test). As for history entries, a
file opened again while it is briefly empty leaves its marks at line 1:
accepted.

## As built (2026-12-23)

* **One helper:** `Open::bring_within` (was `keep_entries_within`) in
  `crates/pathlamp-core/src/commands/open.rs` brings the marks, `'` included,
  within a document with the history's entries: when it enters the open set,
  whichever command opens it, and when a derived one is replaced in place.
  The line and column are kept where the text has them, the offset is that of
  the new text, and the view's top line is kept within it. A long line is
  walked once for all of them.
* **Directories** keep their marks, as their entries; the jump brings the
  place within the listing, as before.
* `Marks::in_path` in `crates/pathlamp-nav/src/marks.rs` is new: the marks in
  one document.
* **A file that grew while it was closed:** the marks keep line and column,
  not the text they were at (there is no old text to find it by), and a
  reload follows the line they are on then (`mark_reopened_grown.rs`).
* **Nothing on disk:** marks live in the session only. Bookmarks are a name
  and a path, with no position, and do not pass through this code.
* The texts of `mark.get` and `mark.list` say this.

**Verified (orchestrator, 2026-12-23):** every red commit red, full `xtask
ci` passed. The diff was read by the orchestrator; no separate review (it
extends the helper reviewed the same day to the marks).
