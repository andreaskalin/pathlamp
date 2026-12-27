# `=` `=` gives back the screen also after a reload, and for JSON

As a reader
I want two presses of `=` to bring me back to exactly the screen I left
so that a look at the source costs me nothing.

## Refinement

* Found on 2026-12-26 by the reviews of markdown-as-written, where `=` `=`
  gives back the screen while the reader has not moved. Two cases are left:
  * a markdown file is reloaded with the same text between the two: the place
    is worked out anew, so the top of a long paragraph goes up one row, and
    from a line that is not drawn when rendered (front matter) the cursor
    comes back on another line;
  * JSON and XML: `set_document_format` has no memory of the screen it left.
* Likely cause of the first (not proven): the reload places the cursor anew,
  so `DocView::stands_switched` no longer holds. A reload that changed
  neither the text nor the place is no move.

## Acceptance criteria

- [ ] `=`, a reload of the same text, `=`: the same top, cursor and column, in
      a long paragraph and from a line that is not drawn, both ways round.
- [ ] A property test for JSON, JSON Lines and XML: some pairs of `=` from any
      place and at any width give back the screen.
- [ ] After a move, or a reload that changed the text, the place is found as
      today.

## Execution notes

* **Crates:** pathlamp-tui (`written.rs`, `held.rs`, `view.rs`).
* **Depends on:** markdown-as-written, format-choice-kept.
* **Split roles** (P100). **Points:** 2. **Model:** opus.
