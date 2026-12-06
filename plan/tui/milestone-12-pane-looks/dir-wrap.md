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
