# A place found again after a close, a move or a mark is the right one

As a reader
I want Escape, a moved history entry and a mark to take me to a place that
is there and is the one I left
so that I do not land on an old line or one that does not exist.

## Refinement

* **Found 2026-12-22** by the review of history-closed-corners (all low;
  no panic). Each was shown with a probe test.
* **Renumbering picks an older entry of the same file.** Entries f1..f5;
  `help.open`; `nav.goto f1 line=30`; `nav.goto g line=5`; `doc.close g`
  (f1 shown, the history at g's entry). Open `:`; a script runs
  `doc.close help:keys`; Escape goes to f1:30, an older entry; without the
  help's close it stays at f1:1. `Origin::renumber` in
  `crates/pathlamp-tui/src/prompt.rs` falls back to "the last entry up to
  its number in the same file" by the location's path, which after a close
  is another file than the entry's. Look the entry up by its own path.
* **A moved entry keeps the old file's view and anchor.** `Open::arrive`
  (`crates/pathlamp-core/src/commands/open.rs`) moves entries with
  `..entry.clone()`: `view.top_line` (19 in a 2-line target) and the anchor
  snippet of the old file stay. The snippet is used when the target is
  reloaded and could pull the entry to an unrelated line. Drop the anchor
  and clamp the view.
* **`mark.jump` to a closed file does not clamp the mark's place** (older):
  mark A at f2 line 55; close f2; make f2 2 lines long; `mark.jump A`: the
  location is line 55 in a 2-line document, and that place is recorded in
  the history (`nav.forward` gives line 55 again). The directory branch in
  `commands/mark.rs` clamps; the file branch does not.
* **A stale comment:** `read_as_declared` says "a second read finds it
  empty"; a second `doc.open -` is now error 1001.

## Acceptance criteria

- [x] Escape after the steps above goes to where the prompt was opened.
- [x] A moved entry has no anchor of the old file and a view within the new
      one.
- [x] `mark.jump` to a closed file that has become shorter goes to a place
      within it, and records that place in the history.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-23)

Tests are added to `history_closed_corners.rs` in
`crates/pathlamp-tui/tests` and `crates/pathlamp-core/tests`.

* **Escape** (tui), four tests
  `escape_after_a_close_of_*`: the help and a results list closed by the
  script, their entry before or ahead of the origin, and a script jump
  after the close. All fail at `f1:30` instead of `f1:1`; without the
  script's close all four places come out at `f1:1` (run).
* **Moved entry** (core), `entries_moved_by_{back,a_jump}_*`: fail on
  the anchor `file 1 row 30` on the entry of `f3`; the view's top line
  is 20 in two lines. **The effect on reload did not reproduce:** a
  reload builds an entry's anchor anew from the old text
  (`ReAnchor::location`) and nothing reads the stored one, so a leftover
  snippet pulls nothing. It is only reported, by `nav.history`, which is
  where the tests look.
* **Marks** (core), `mark_jump_to_*_became_shorter_*`, a mark `A` and
  `'`: fail at line 55 in a two-line file.
* **The stale comment** is not gone, it moved: the words are now on
  `Stream::read_to_end` (`crates/pathlamp-core/src/stream.rs`), not on
  `read_as_declared`. Of that function they hold (a second call reads an
  empty stream); it is the `doc.open -` command that answers 1001.

**Orchestrator, 2026-12-23:** the anchor's effect in the Refinement above
is wrong: a reload makes a new anchor and never reads the stored one, so a
leftover snippet shows only in `nav.history`. It is still dropped. The
"stale comment" now sits on `Stream::read_to_end`, where it is true:
nothing to do.

## As built (2026-12-23)

* **Escape:** the history keeps the number of one entry a client holds
  (`HistoryStack::hold` and `held` in `crates/pathlamp-nav/src/lib.rs`), and
  moves it when entries are added, joined, evicted or removed. The prompt
  (`crates/pathlamp-tui/src/prompt.rs`) holds the entry it was opened at and
  asks where it is, through `hold_history_entry` and `held_history_entry` of
  pathlamp-core: Rust functions for the client, no command. The search by
  content (`Origin::renumber`) is gone: it could take an older entry that
  looked the same. Escape now also goes back when a jump evicted the oldest
  entry of a full history. In an empty history the entry held is the first
  it gets, the place the next jump leaves.
* **One clamp:** `pathlamp_nav::line_start` takes a line past the end as the
  last line (it was the start of the document); its callers no longer do it
  themselves. `place_in` in `crates/pathlamp-core/src/commands/open.rs` keeps
  the line and column while the text has them, else uses `line_start`.
  `places_in` does it for many places and walks each line once: a full
  history in two lines of 5 MB takes 3 ms, against 1.5 s one by one
  (release build).
* **A moved entry:** `Open::arrive` drops the anchor and keeps the view's top
  line within the new file. The horizontal scroll stays, as after a reload.
* **`mark.jump`** goes to `place_in` of the mark. The byte offset is always
  that of the text now, also when the file changed but is not shorter.
* **Entries of a file opened again:** the test for `'` also asks that the
  older entry of the shorter file lies within it. `Open::insert` therefore
  brings the entries of a document that enters the open set into its text,
  whichever command opens it, so `nav.back` to a closed file that became
  shorter no longer goes to a line it does not have. A directory listed
  again uses the same code. If a file is opened again while it is briefly
  empty, and closed before it grows back, its entries stay at line 1.
* The texts of `mark.jump` and `nav.history` say this.

**Verified (orchestrator, 2026-12-23):** every red commit red; the full
suite passed with the day's other stories merged in. Two opus reviews
before the merge, with random sequences compared with `main`. The first
found two regressions (Escape to an older entry of the same file; opening
again cost entries times column), the second one (Escape after a prompt
opened with an empty history); all fixed here. Older faults filed:
replaced-results-and-abort-place. Noted, not filed: `away.rs` finds its
entry by content too, which could only misplace the view on the way back
from the help.
