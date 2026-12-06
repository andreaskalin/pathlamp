# Wrapping the directory pane

As a reader
I want to wrap the directory pane's long names when I need to
so that I can read a whole name without leaving the pane.

## Refinement

* **From Andreas, 2026-12-05:** reuse the line-break toggle of tables.
  `view.wrap` (`W`) with the cursor in the directory pane (the
  directory is then the current document, and outside a table or code
  block `view.wrap` already means the whole document) wraps the pane's
  long names instead of cutting them; again cuts them. Wrapped rows
  hang under the name, not at column 0.
* A directory document starts cut, whatever the option `view.wrap`
  says for source files.
* **Contract (the orchestrator, before dispatch):** the `view.wrap`
  row in `docs/command-signatures.md` says a directory document starts
  unwrapped and wraps in the pane.
* **Split roles:** yes (layout's source mapping: the cursor's row in a
  wrapped pane). **Points:** 5. **Model:** opus for the tests, sonnet
  for the implementation.

## Acceptance criteria

- [ ] With the pane focused, `view.wrap` returns `kind: document,
      enabled: true`, and a long name shows on two rows, the second
      indented under the name; `view.wrap` again cuts it in the middle.
- [ ] The cursor moves by entry, not by row, in a wrapped pane;
      `enter` opens the entry under it.
- [ ] A fresh directory document is cut even with `view.wrap = true`
      in the configuration. (Moved to dir-tree-look on 2026-12-06,
      which needs it for one row per entry: there, the layout's
      directory lines honour `wrap_lines` and a directory document
      starts unwrapped. This story ticks it when its toggle is
      tested.)

## Execution notes

* **Files:** `crates/codeless-tui/src/dir_pane.rs`, `pane_rows.rs`,
  perhaps `crates/codeless-core/src/commands/view*.rs`, tests.
* **Depends on:** dir-tree-look.

## As built

* `view.wrap` needed no new code: with the pane focused the directory
  is the active view, so `set_document_wrap` flips its `wrap_lines`
  and the layout (`directory.rs`) wraps or chops its lines.
* `dir_pane::draw` while the view wraps: no `cut_middle`; the
  entry's first layout row is drawn as before (marker `>` only there,
  fold glyph, message), every further row of the same block with a
  blank marker, no fold glyph, and the depth's indent, so the name
  continues at its first column. The `cursor.line` overlay covers all
  rows of the cursor's entry.
* The layout wraps every line at one width and gives a continuation
  row no indent, so `ViewState::dir_name_width` lays the directory out
  at the pane's listing less `dir_pane::NAME_COLUMN` (marker and fold
  column) and less the indent of the deepest entry. A name therefore
  never overflows its rows, but with a deep tree open the top level
  wraps earlier than it has to. A per-depth width (or a hanging
  indent) would be a change in `codeless-layout`, not made here.
* Moving by entry lives in `view.scroll` (`motion.rs`), for
  `unit=line` only and only where `DocView::lists_wrapped_entries`
  (wrapping on, entries known: a directory document): the count of
  lines is taken as a count of source lines (one entry each) and
  turned into the rows to the first row of that entry (`entry_delta`),
  then the scroll and margin logic runs as before; the cursor ends on
  an entry's first row. Every other document and unit are unchanged.
  Half pages and pages still move by row.
* `enter` and a click needed nothing: both use the entry's source
  line, which every row of a wrapped entry shares.
* Tests: `tests/dir_wrap.rs`.
