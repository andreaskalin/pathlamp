# Escape gives back the place also in the record view and after a resize

As a reader whose viewer is moved by a script or a resize while a prompt is open
I want Escape to give back exactly where I was
so that a prompt opened by mistake costs nothing.

## Refinement

* **Found 2026-12-26** by the review of prompt-keeps-the-selection; both need a script or a resize while
  the prompt is open.
  1. In the record view with the column cursor on: `:`, a script's `view.goto target=char … count=5`,
     Escape. The cursor stays where the script put it, and the selection with it; outside the record view
     it is given back. By reading: the origin's place has no line of the record, and the part that has it
     is dropped when there was no jump (`crates/pathlamp-tui/src/prompt.rs`, `leave_record`;
     `prompt/origin.rs`). After a script's `view.record_step` the selection is lost.
  2. The column cursor on a blank at the end of a wrapped row, `:`, the terminal from 40 to 60 columns,
     Escape: the cursor is one character further on, as without a prompt, but the session has the old
     place. Seen for one place.
* Older, near it: a script's motion **and** a reload that changes the line one was on, under a prompt:
  Escape leaves the reader where the script went.

## Acceptance criteria

- [ ] The steps of 1 give back the record, the cursor and the selection.
- [ ] After the steps of 2 the session and the view are at one place, as a property over widths.
- [ ] The older case gives back the place that `doc.reload` alone would.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After prompt-keeps-the-selection. Low priority.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
