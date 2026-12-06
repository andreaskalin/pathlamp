# A wrapped folder pane uses the room each entry has

As a reader of a wrapped directory pane with a deep folder open
I want each name to wrap at the room its own row has
so that top-level names do not wrap early because of a deep entry.

## Refinement

* **Found 2026-12-06** by dir-wrap's implementer: layout wraps every
  line of a directory document at one width and gives continuation
  rows no indent, so the pane lays the whole document out at the room
  of its deepest entry (`ViewState::dir_name_width` in
  `crates/codeless-tui/src/view.rs`: the pane's width less the name
  column and two columns a level of the deepest depth). Nothing is
  clipped, but with a deep folder open every shallower name wraps
  earlier than its row needs.
* Layout's `directory` module (`crates/codeless-layout/src/directory.rs`)
  wraps an entry's name at the width less its own indent (and the
  pane's marker and fold columns, given as a layout option), and the
  pane lays the document out at its own width again;
  `dir_name_width` goes.
* **Split roles:** yes (layout's source mapping). **Points:** 2.
  **Model:** opus for the tests, sonnet for the implementation.

## Acceptance criteria

- [x] With a folder four levels deep open and wrapping on, a top-level
      name that fits the pane's row is one row, and the deep entry's
      long name wraps under its own first column.
- [x] The dir-wrap and dir-tree-look tests pass unchanged; the cursor
      still moves by entry.

## Execution notes

* **Files:** `crates/codeless-layout/src/directory.rs`, `lib.rs`
  (the option), `crates/codeless-tui/src/view.rs`, `dir_pane.rs`,
  tests.
* **Depends on:** dir-wrap.

## As built

* `LayoutOptions::entry_lead` (the red stub's field, only its doc
  comment kept) is the columns the client draws before an entry's
  indent. In `codeless-layout`'s `directory` module a wrapped entry is
  laid out at the width less `entry_lead`, with its indent (the text
  spans before the name) as a prefix of every row: the real indent on
  the first row, the same number of spaces on the continuation rows.
  So the name wraps at the width less `entry_lead` and its own indent,
  and hangs under its first column. The indent had to become a prefix:
  as leading whitespace of the line the wrapper drops it when the
  name's first word does not fit after it.
* A continuation row therefore carries an unmapped `text` prefix run
  (spaces) and then the name's link runs; every row maps into the
  entry's own source line. The pane reads only the link runs, so it
  draws continuation rows as before. With `wrap_lines` off nothing
  changes.
* `Builder` got `set_width` and `entry_lead` (`builder.rs`, not in the
  story's file list: the directory module needs both).
* The tui sets `entry_lead = dir_pane::NAME_COLUMN` on the directory
  view and lays it out at `dir_width()`; `ViewState::dir_name_width`
  is gone. Moving by entry (`motion.rs`) needed no change.
