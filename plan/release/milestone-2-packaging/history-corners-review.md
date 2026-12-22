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

- [ ] Escape after the steps above goes to where the prompt was opened.
- [ ] A moved entry has no anchor of the old file and a view within the new
      one.
- [ ] `mark.jump` to a closed file that has become shorter goes to a place
      within it, and records that place in the history.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
