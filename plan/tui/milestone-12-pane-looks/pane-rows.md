# One way to draw a pane's rows

As a maintainer
I want the panes that list rows to draw them through one function
so that their look, clipping and sanitising cannot drift apart.

## Refinement

* Today `toc::draw` (`crates/codeless-tui/src/toc.rs`) and
  `history::draw` (`history.rs`) each repeat the size guard, the
  blank row, the `cursor.line` overlay and the clip at the pane's
  edge, and each replaces only control characters with a space
  (`toc.rs` ~396, `history.rs` ~195). Heading text comes from the
  file, so it must go through `codeless_text::sanitise`, which also
  handles bidi controls and tag characters (hard rule: file content
  is sanitised before it reaches the terminal).
* A new module `crates/codeless-tui/src/pane_rows.rs` draws rows of
  `{ marker: char, depth, fold: None | Open | Closed, runs: [(text,
  style)], on }` into a pane body: marker column, 2 columns of indent
  per depth, the fold glyph of the glyph tier, the runs sanitised and
  clipped to the room, the cursor row overlaid. The fold glyphs stay
  as today in this story (`▾ `/`▸ `, `- `/`+ `); toc-look changes them
  in one place.
* `toc::draw` and `history::draw` use it. No visible change, except
  that characters `sanitise` replaces now show as it shows them.
* **Split roles:** yes (sanitising). **Points:** 3. **Model:** opus
  for the tests, sonnet for the implementation.

## Acceptance criteria

- [ ] The toc and history panes render as before (their existing
      `view.render` tests and snapshots pass unchanged).
- [ ] A heading holding a bidi control (U+202E), a tag character
      (U+E0041) and an ESC shows in the toc as `sanitise` shows them,
      never the raw character; the same for a history entry's name.
- [ ] A pure test of the row drawer: a row deeper than the room, a
      row with a fold glyph in each tier, the cursor row overlaid.

## Execution notes

* **Files:** `crates/codeless-tui/src/pane_rows.rs` (new), `toc.rs`,
  `history.rs`, `lib.rs`, their tests.
* **Depends on:** nothing open.

## As built

* `pane_rows::draw` blanks the room of each row in the plain (or
  cursor-overlaid) style, then writes the marker, the indent, the fold
  glyph and each run, sanitised with `codeless_text::sanitise`, clipped
  with `Buffer::set_stringn` so a wide character is never cut by the
  divider. The cursor overlay is applied to every run's own style.
* `toc::draw` and `history::draw` build `Row`s and call it; history
  has `Look::folds` false and `*` as its marker. `codeless-text` is a
  new normal dependency of `codeless-tui` (the architecture table
  allows it).
