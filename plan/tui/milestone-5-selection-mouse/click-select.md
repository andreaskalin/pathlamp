# A double click selects a word, a triple click a line

As a reader with a hand on the mouse
I want to double-click a word and triple-click a line to select them
so that the mouse selects as it does in every terminal and editor.

## Refinement

* Asked for by Andreas (2026-10-11); no story covered it. Written by
  the orchestrator from the conversation: **skim before dispatch**.
* A second click on the same cell within the multi-click interval
  selects the word under it; a third selects the source line (the
  whole line of the source, not the screen row of a wrapped line).
  The interval is a constant of the client (400 ms proposed), not an
  option, until someone asks.
* A word is a run of characters that are alphanumeric or `_`, by the
  Unicode word-boundary rule the `codeless-text` crate already
  offers if it has one; on anything else (punctuation, a space) the
  double click selects that one character. A cell that shows nothing
  of the source selects nothing.
* The selection is made with `sel.set`, as a drag's; it stands,
  copies or not by `tui.copy_on_select` (`copy-on-select`), and ends
  as a drag's does. A double click on a link selects the word and
  follows nothing; the first click of it has already done what a
  click does (moved the cursor, or followed the link: then the second
  click is a click in the new document, not a double click).
* A drag that starts with a double click (word-wise extension) is
  out of scope.
* The terminal layer reports clicks without times today; the client
  takes the time from the loop's clock, so tests can set it. If that
  needs a change to `MouseEvent` or to the reader, it is the
  implementer's to make inside `codeless-term` and `codeless-tui`,
  and no contract changes.

## Acceptance criteria

- [ ] Two clicks on one cell within the interval select the word
      under it (`sel.get`), in the middle, at the start and at the
      end of the word, and for a word of wide characters.
- [ ] Three clicks select the source line, for a line that wraps over
      several rows and for a line of a code block (no frame, no line
      number in the text).
- [ ] Two clicks further apart than the interval, or on different
      cells, are two clicks: no selection.
- [ ] A double click on punctuation or a space selects that
      character; on a gutter, a frame or below the last line it
      selects nothing and changes nothing.
- [ ] With `tui.copy_on_select` true a double and a triple click
      copy what they select; with it false they copy nothing.
- [ ] A double click on a link's text follows the link once, by its
      first click, and selects nothing in the new document.
- [ ] Property test: for any cell and any document, what a double
      click selects is a substring of the source that contains the
      character under the cell and no line end, and what a triple
      click selects is exactly one source line.

## Execution notes

* **Crates:** codeless-tui (`mouse.rs`, the loop's clock);
  codeless-term only if the click needs a time; codeless-text for
  word boundaries.
* **Commands:** none new (sel.set, sel.yank).
* **Depends on:** copy-on-select.
* **Model:** sonnet.
