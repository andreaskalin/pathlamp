# One line step in the record view shows the next row

As a reader looking at a table row by row in the record view
I want one press of the line-down key to show the next row
so that I do not press two or three times to leave a row.

## Refinement

* **Found 2026-12-09** by Andreas, on a markdown table of ten
  columns: with the record view on (`x`, `view.record`), stepping
  down from the header needed two presses (the status line's line
  number went 19, 19, 21). Reproduced headless with the release
  binary of 2026-12-08 and with the code of 2026-12-09; not a
  regression.
* **Cause:** `j` and `down` are `view.scroll unit=line`, which moves
  one layout line. The record view takes its row from the layout
  line the cursor is on (`record_row()` in
  `crates/codeless-tui/src/view.rs`, reading `Line::row`). A markdown
  table's header and its divider are two layout lines that both carry
  table row 0 (the divider showing the header's record is deliberate,
  see the comment on the record layout in `view.rs`), so the first
  press changes nothing on screen. In a table that the layout shrank
  and wrapped, a row three lines tall takes three presses.
* **A bug, not a wish:**
  [record-view-ui](../../tui/milestone-6-wide-content/record-view-ui.md)
  (tui 6) promises that moving the cursor to a different row shows
  that row; a reader cannot see that a press moved inside the same
  row.
* **The fix:** while the record view is on, a line step moves the
  cursor to the first layout line of the next (or previous) table
  row, skipping the lines of the row shown. A count steps that many
  rows. At the table's last row a step down leaves the table for the
  line after it, and at the header a step up for the line before it;
  the document is then shown as before (the record view shows a
  record only inside a table).
* **The route is the story's plan to choose.** Recommended: a key
  context `record`, in effect while the record view is on, that binds
  the line-step keys of each shipped profile (`j`, `k`, `down`, `up`,
  and the `less` and emacs profiles' others) to a row-step command
  and falls through to `document` for the rest. This keeps
  `view.scroll` meaning layout lines for scripts. The other route,
  `view.scroll unit=line` itself stepping rows while the record view
  is on, needs no context but changes what a script gets.
* **Side finding, to confirm first:** in the same session
  `view.scroll` returned `line` 18 (with `top` 41) while `view.info`
  gave the cursor's line as 19. `docs/commands.md` (`view.scroll`)
  says the result is the new top layout line and *its* source line,
  so this may be right (the top line and the cursor's line differ,
  or one counts from 0). The first task checks both results against
  that entry, in and out of the record view. If `view.scroll`'s
  `line` is wrong, the last criterion below applies; if it is right,
  the criterion is struck with a note saying what was found.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] With the record view on and the cursor on the header of a
      markdown table, one line step down (the command the story
      chose, and `keys.feed` of `j` and of `down` in the vi profile)
      makes `view.render` show the first body row's record; one more
      shows the second row's.
- [x] The same in a table the layout shrank and wrapped, where a row
      is three layout lines tall: one step per row, down and up.
- [x] A count steps that many rows (`3 j` from the header shows row
      3).
- [x] At the last row a step down moves the cursor to the first line
      after the table and the document is shown; at the header a step
      up moves to the line before the table. No step is swallowed.
- [x] In a delimited file (no divider line, records that may span
      lines) one step shows the next record.
- [x] Each shipped profile's line-step keys step rows in the record
      view, and with the record view off they scroll one layout line
      as before.
- [x] Property test: for any table and any start row, n steps down
      then n steps up inside the table return to the start row, and
      every step changes the row shown.
- ~~If the side finding is a bug: `view.scroll`'s result `line` is
      the source line `docs/commands.md` says it is, checked against
      `view.info` (red before the fix).~~ Not a bug: `view.scroll`'s
      `line` was right, so there is nothing to fix.

## Execution notes

* **Crates:** codeless-tui (`view.rs`, the record view's row), and
  for the recommended route codeless-keymap (the context and the
  profiles) and codeless-core (the command).
* **Contract,** for the recommended route; the orchestrator writes
  the rows before dispatch, after the story's plan has chosen:
  * `docs/command-signatures.md`: a row for the row-step command
    (name and parameters to be set then, for example a `row` unit or
    a command of its own with `count`), and the row `view.record`
    saying that the record view puts the `record` key context in
    effect;
  * the key contexts' list in `docs/architecture.md` (Keys) and
    wherever the contracts name the contexts (`keys.effective`,
    `keys.bind`, `help.open` take a `context`): `record` added;
  * for the other route instead: the row `view.scroll` saying what a
    line is while the record view is on.
  `docs/keys.md` and `docs/commands.md` are generated.
* **Depends on:** nothing. Independent of
  [wrap-too-wide-says-why](wrap-too-wide-says-why.md); before
  [record-selection](record-selection.md), which works in the same
  code.
