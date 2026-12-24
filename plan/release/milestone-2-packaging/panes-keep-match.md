# The match stays when the focus comes back from a pane

As a reader who looks at the directory or the outline after a search
I want to be on the match when I come back
so that `n` goes on from it.

## Refinement

* **Found 2026-12-24** by the implementer of resize-keeps-match, older:
  * Cursor mode off: moving the focus from the directory pane back to the
    document puts the session at the start of the line (`dir_pane::leave` uses
    `nav.goto` with a line).
  * Cursor mode on: opening the outline does the same; from the code, because the
    focus leaves the document and the mode ends.

## Acceptance criteria

- [ ] In both cases the session's offset is the match's, before and after, and `n`
      and `N` go on from it.
- [ ] Every other way to give a pane the focus and take it back does the same.

## Execution notes

* **Crates:** pathlamp-tui.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
