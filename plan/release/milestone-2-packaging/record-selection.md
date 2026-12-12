# Selecting works in the record view

As a reader looking at a table row in the record view
I want to select and copy the text I see there, with the keys and
with the mouse
so that I can copy a value out of a wide row, and never copy text I
cannot see.

## Refinement

* **Found 2026-12-09** by Andreas, on a markdown table of ten
  columns with the record view on (`x`, `view.record`). Reproduced
  headless with the release binary of 2026-12-08 and with the code of
  2026-12-09; not a regression.
* **What happens today:**
  * The record view puts no key context in effect, so `v` (vi
    profile: `view.column enabled=true` in `document`, `sel.start
    mode=char` in `cursor`), `l` and `y` act on the table's layout
    under the record view, which the reader does not see: `y` copies
    text of the raw row.
  * Nothing of it is drawn: the cursor's, the selection's and the
    search marks' painting all return early in the record view
    (`crates/codeless-tui/src/selection.rs`, `search_marks.rs`,
    `view.rs`).
  * A mouse drag selects nothing: `drag_range` returns `None` in the
    record view (`crates/codeless-tui/src/mouse.rs`). That came with
    tui milestone 5's mouse work and no story decided it.
    [column-cursor](../../tui/milestone-11-cursor-mode/column-cursor.md)
    (tui 11) documents only that the cursor is not drawn in the
    record view.
* **Decided by Andreas, 2026-12-09:** selecting works in the record.
  The column cursor, a selection started with `v` and a mouse drag
  act on the record view's own lines and are drawn there, and `y`
  copies what is shown selected.
* **What makes it possible:** the record layout keeps the source
  mapping of its values (`crates/codeless-layout/src/table.rs`, module
  doc, "Record view": a line's source is its cell's). The labels are
  the header's cells, mapped to the header row; the separator is the
  layout's own and has no source.
* **What a selection in the record copies:** the source of the
  characters shown selected, as elsewhere (`sel.start` in
  `docs/command-signatures.md`). The fields of a row are not
  contiguous in the way the record shows them (label, value, label,
  value), so the story's plan settles, before the tests are written,
  what a selection across several fields yields: recommended, the
  values' source in the order shown, one per line, the labels only
  when the selection starts or ends inside one. The property below
  holds whatever is chosen.
* **Motions** (`view.goto target=char` and the others of the `cursor`
  context) move over the record's lines while it is on; the cursor
  stays inside the row's record. Line steps follow
  [record-row-step](record-row-step.md) when the column cursor is
  off; with it on, the plan says whether a line motion moves within
  the record's lines (recommended, so a tall record can be selected
  across) and how the reader then steps rows.
* **Turning the record view off or stepping to another row** clears a
  selection made in the record, as `view.column enabled=false` does,
  so that no selection stays on text no longer shown.
* **Search marks** in the record view stay not drawn; that is not
  part of this story.
* **Plan, 2026-12-12** (details, findings and the test list in the
  milestone notes, "record-selection plan"). Settled by the
  orchestrator as defaults; Andreas may still change them:
  * **Values only.** A selection is one source range today (`sel.get`,
    `sel.set`, `drag_range`), and a label shows the header row's
    source, so a selection with an end in a label and one in a value
    would cover every row between. So labels, the separator and
    padding are never selected; a drag end on one stands for the
    nearest value character on the drag's side. A reader who wants a
    column name selects it as a value in the header's record. A
    selection with labels would need several ranges: a later story if
    wanted.
  * **The text:** per field, in the order shown, the selected part of
    its value, one per line, no line end after the last; an empty value
    between two selected ones an empty line; a wrapped value one piece,
    with the space it was wrapped at.
  * **`select` above `record`:** while a selection stands without the
    column cursor (after a drag), `j` steps a row (and clears it), as
    record-row-step wants, instead of falling through to `document`.
  * **Split:** the column cursor in the record is
    [record-cursor](record-cursor.md), done first.
* **Split roles: yes.** It touches layout's source mapping: one agent
  writes the failing tests, the orchestrator checks them red, a
  second agent implements without editing them.
  **Points:** 5 (after the split; 8 before). **Model:** opus.

## Acceptance criteria

- [x] `sel.start mode=char`, then motions inside one value: the cells
      of the selected characters carry the selection's style in the
      record view, `sel.get` gives their source range, and `sel.yank
      target=selection` copies exactly the text shown selected.
- [x] The same through the keys: `keys.feed` of `x`, `v`, `v`, some
      motions and `y` in the vi profile copies what the record shows
      selected, never text of the table row as laid out under it.
- [x] A selection across two or more fields yields the values' parts
      as the plan says (one per line, no labels), as the `sel.start`
      and `sel.get` contract rows say; their descriptions say it and
      `docs/commands.md` is regenerated.
- [x] `sel.start mode=line` in the record selects whole lines of the
      record as drawn.
- [x] The mouse: `drag_range` in the record view, from a cell of one
      value to a cell of another, returns the source range of the
      characters between them as shown (a test at that level, beside
      the existing `drag_range` tests), and a drag paints the
      selection on the record's cells.
- [x] A drag or a motion that would leave the record (onto the status
      line, past the last field) stops at the record's end.
- [x] Turning the record view off, or stepping to another row, clears
      the selection; the table is drawn with no selection left.
- [x] Property test: for any table, row, width and any selection made
      in its record (keys or drag), the selection's range lies inside
      the source of the row shown (the header row's for its record),
      only value cells are painted, and the copied text is what the
      selected value cells show, per field in order, one per line.
- [x] With the record view off, selection and mouse drag behave as
      before (the existing tests pass unchanged). Two tests assert
      what Andreas decided against and change in a `red:` commit:
      `mouse_drag_range.rs` `there_is_no_range_in_the_record_view_or_in_an_empty_document`
      (its empty-document half stays as its own test) and
      `mouse_select_pins.rs` `a_drag_in_the_record_view_does_nothing`.
- [x] `docs/` no longer says or implies that the record view has no
      cursor or selection (see Execution notes).

## Execution notes

* **Crates:** codeless-tui (`selection.rs`, `mouse.rs`, `view.rs`,
  the cursor's and the selection's painting and their motions over
  the record layout); codeless-layout only if the record layout's
  source mapping proves to lack something (the labels' mapping, the
  wrapped lines of a field), which is then a finding to report before
  changing it.
* **Contract:** `docs/command-signatures.md`, rows `view.column`,
  `sel.start`, `sel.get` and `view.record`, and `docs/architecture.md`
  (Keys, `record` under `select`): written 2026-12-12. Whether the
  record view needs a key context of its own is decided in
  record-row-step; this story uses what that one left.
* **Docs:** the limit "the cursor is not drawn in the record view"
  lives only in the plan (column-cursor, tui 11), which is history and
  stays as written. In `docs/`: `docs/user-guide.md` gains a sentence
  where it describes the record view or selecting (selecting and
  copying work in the record view); `docs/commands.md` changes
  through the command descriptions it is generated from
  (`view.record`, `view.column`, `sel.start`).
* **Depends on:** [record-row-step](record-row-step.md) merged (the
  same record-view code, and its choice of key context), and
  [record-cursor](record-cursor.md).

## As built (2026-12-12)

* **Values only.** A selection is still one source range. In the record
  view it is painted on the value places
  (`record::value_places`, F2) whose offset is in the range, so a
  label, the separator and padding are never painted. `RecordRow` has
  `values`, each field's value source from the document model (the
  `show_document!` closure in `view.rs`), `None` for an empty value.
  Its text, for `sel.get` and `sel.yank`, is `selection::selection_text`,
  which goes through `record::pieces`: from the first value with a
  selected character to the last, the part of each in the range, one
  per line, an empty value between two selected ones an empty line.
  Each piece is sanitised as `doc.text` returns it.
* **Line mode** in the record (`DocView::record_rows`) runs from the
  first value character of the anchor's record line to the end of the
  last value character of the cursor's line (F3: from units, not
  `Line::source`).
* **`sel.set`** in the record view narrows its range to the values it
  covers (`values_in`), so `sel.get`'s range starts and ends on a
  value character.
* **The mouse.** `drag_range` in the record view is `record_range`:
  an end on a label, the separator or padding stands for the nearest
  value character on the drag's side (the end that comes first looks
  forward, or to its line's last value character when it is right of
  it; the other looks back), and a row below the record's lines drawn
  is the end of its last value. `anchor_drag` orders the ends by the
  record's lines (`screen_order`). A click on the record still does
  nothing.
* **Clearing.** `Selection` is no longer `Copy`; it has `made_in`, the
  (block, row) of the record it was made in (`DocView::record_shown`),
  `None` outside the record view. `record::leave_changed`, in
  `front_end.rs`'s after-dispatch sync after `column::leave_unfocused`,
  clears the selection when the record shown is not that one.
* **`record` under `select`.** The keymap looked keys up only along a
  context's static fallback, so `select` fell through to `document`.
  New `ContextStack::chain` (codeless-keymap): `select` directly above
  `record` on the stack falls through to `record`, then `document`;
  every other chain is as before. `Layers::bindings_in` and
  `effective_in` take such a chain; codeless-core's `keys.rs` resolves
  with `bindings_in(&contexts.chain())`. The tui's `wanted` puts
  `record` and `select` on the stack while a selection stands without
  the column cursor in the record view.
* **New unit tests** beside the story's: `record::tests::pieces_run_from_the_first_value_touched_to_the_last`
  and keymap `select_right_above_record_falls_through_to_record_then_document`.
* **Tests corrected.** Two red tests were wrong and were corrected by
  the orchestrator (commit 8269585c): the empty-value test's end
  offset, and the motions-past-the-end test's first key group (`j`
  past the last line stays, as record-cursor has it).
* **Docs.** `sel.start`, `sel.get` and `view.record` descriptions
  follow their contract rows; `docs/commands.md` regenerated;
  `docs/user-guide.md` (Copying) says selecting works in the record
  view; module docs of `mouse.rs`, `record.rs`, `selection.rs` and
  `yank.rs` updated. No contract or `codeless-layout` change.
