# A list of results can be shown without wrapping

As a reader of a long list of results
I want `view.wrap` to cut its long rows
so that I see one row for each result.

## Refinement

* **Found 2026-12-26** in the tests of empty-entry-opens; older. On a results document
  `view.wrap enabled=false` answers `kind: document, enabled: false`, and the rows wrap as before.
* Settled by the orchestrator, as `less -S` has it: the command works, as it does in a source or
  text document, with sideways scrolling. The option `view.wrap` stays for source and text, as
  `docs/command-signatures.md` says; a list starts wrapped.
* A list in a pane, and the cursor, the focus, hints, clicks and an empty entry's one cell when
  rows are cut, are to be tried.

## Acceptance criteria

- [x] After `view.wrap enabled=false` in a results document each entry is one row, `view.hscroll`
      shows the rest, and a second `view.wrap` wraps again.
- [x] `enabled` in the answer is what is shown.
- [x] An entry is followed, stepped to, clicked and hinted as when it wraps.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-layout. **Split roles** (P100). After
  empty-entry-opens.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-26)

* With `wrap_lines` off the layout makes an entry of a list one row (`fallback::one_row`, shared with
  directories), measured without being laid out. A results document starts wrapped, whatever the
  option says; `view.hscroll` on a wrapped one cuts it while it is scrolled, as in a text file.
* **Every row scrolled sideways is drawn from its first visible column** (`render_body` in
  `crates/pathlamp-tui/src/view.rs`), not painted whole and copied. So a hint is on the first
  visible cell of its link, columns past 65,535 are drawn (blank-past-column-65535), and lines with
  Arabic lam-alef or halfwidth katakana with a mark keep their last cells.
* A wide character that the right edge cuts leaves its cell blank, now also unscrolled.
* After following an entry and going back the list wraps again, unless it was left scrolled; so in a
  text document.
* Filed: long-list-measured, two-letter-hint-cut.

**Verified** 2026-12-26 by the orchestrator: `xtask red` 9 of 9; the full `ci` passed on this story,
table-of-missing-cells and `main` together. The opus review before the merge compared 110,000 random
steps cell by cell with the drawing before, and found the wide character at the edge: mended.
