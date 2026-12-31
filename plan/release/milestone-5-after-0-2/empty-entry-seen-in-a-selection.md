# An empty entry at the end of a selection is marked

As a reader who drags over a list of results
I want the empty entry I began or ended on to be marked
so that I see what `y` will copy.

## Refinement

* **Found 2026-12-30** by Andreas in the demos (section 2): in a list made by `search.filter_lines` with empty entries, a drag from the first entry (empty) to the fourth marks 2, 3 and 4; one from 3 (empty) to 4 marks only 4.
* **Only the drawing is wrong.** Tried in a release build: `sel.get` has the empty line in every such case, from above and from below, so `y` copies it. In a file, not a list, the empty line at an end is in the selection as well; whether it is marked there is to be tried first.
* In a list the one cell of an empty entry is drawn for the link's focus (`DocView::empty_entry`, `crates/pathlamp-tui/src/view.rs`), and the selection marks an empty row's cell after it (`paint` in `selection.rs`, `empty_row` and `empty_cell`). A press on an entry gives its link the focus: it looks as if the two marks take each other away. To be made sure of first.
* **Settled:** a selected empty entry looks selected, whether or not its link has the focus (P53); without a selection the focus is seen as today.

## Acceptance criteria

- [x] A drag, and `V` with `j` and `k`, that begins, ends or passes over empty entries: each has its marked cell, in both directions, with the focus on it or elsewhere, in every built-in theme and with `NO_COLOR`.
- [x] The same in a file with empty lines (a guard, if it is right today).
- [x] The focus on an empty entry without a selection looks as before.

## Execution notes

* **Crates:** pathlamp-tui. After cursor-line-seen-on-an-empty-line, by the same implementer: it draws in the same cell. Test-first, and a fresh reviewer for both.
* **Points:** 1. **Model:** sonnet.

## Verification

* 2026-12-31. Red `deaa6cb06`.
* Reviewed by every start and end in six files: an empty line has its cell exactly when its line end is in the selection.
* The same in rendered markdown, between blocks, is older and left: "Bugs to triage" in `plan/backlog.md`.
