# A cursor on the first letter of a heading stays there over a reload

As a reader in the cursor mode
I want the cursor to stay on the letter it is on
so that a selection or a lookup starts where I was.

## Refinement

* **Found 2026-12-24** by reload-character-above-top, older: in Markdown a column
  cursor on the first character of a heading goes to its hidden `##` at a reload,
  also of the same text. On markup or a space that is not drawn, the view and the
  session can be a few characters apart: look at it here.

## Acceptance criteria

- [ ] After a reload, of the same text and of one with lines added above, the
      cursor is on the letter, and the session is at the same offset.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  typed-place-after-resize.
* **Points:** 1. **Model:** sonnet (writer), opus (implementer).
