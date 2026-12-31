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

- [x] After a reload, of the same text and of one with lines added above, the
      cursor is on the letter, and the session is at the same offset.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  typed-place-after-resize.
* **Points:** 1. **Model:** sonnet (writer), opus (implementer).

## Verification

* 2026-12-31: the fault is not seen any more, on `main` at `8620f5e9c`. No mend and no red commit; a guard, `crates/pathlamp-tui/tests/reload_first_letter.rs`, holds the criterion for headings, list items, bold text, links and table cells, also after the wheel has scrolled away.
* It was not seen in the code of 2026-12-24 either, so which commit ended it, or how it was met, is not known.
* A neighbour was found, small: under "Bugs to triage" in `plan/backlog.md` (a reload that puts markup where the cursor's character was).
