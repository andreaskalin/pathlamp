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
* **Split roles: yes.** It touches layout's source mapping: one agent
  writes the failing tests, the orchestrator checks them red, a
  second agent implements without editing them.
  **Points:** 5. **Model:** opus.

## Acceptance criteria

- [ ] With the record view on, `view.column enabled=true` puts the
      column cursor on the first character drawn of the record (its
      `line`, `col`, `offset` those of that character's source), and
      the virtual client's cell styles show the `cursor` overlay on
      that cell of the record. (`view.render` is plain text; the
      existing selection-painting tests show how the cells are read.)
- [ ] `sel.start mode=char`, then motions inside one value: the cells
      of the selected characters carry the selection's style in the
      record view, `sel.get` gives their source range, and `sel.yank
      target=selection` copies exactly the text shown selected.
- [ ] The same through the keys: `keys.feed` of `x`, `v`, `v`, some
      motions and `y` in the vi profile copies what the record shows
      selected, never text of the table row as laid out under it.
- [ ] A selection across two or more fields yields what the story's
      plan decided, and that is written in `docs/commands.md`'s
      source (the command's description) and tested.
- [ ] `sel.start mode=line` in the record selects whole lines of the
      record as drawn.
- [ ] The mouse: `drag_range` in the record view, from a cell of one
      value to a cell of another, returns the source range of the
      characters between them as shown (a test at that level, beside
      the existing `drag_range` tests), and a drag paints the
      selection on the record's cells.
- [ ] A drag or a motion that would leave the record (onto the status
      line, past the last field) stops at the record's end.
- [ ] Turning the record view off, or stepping to another row, clears
      the selection; the table is drawn with no selection left.
- [ ] Property test: for any table, row, width and any selection made
      in its record (keys or drag), every source range of the
      selection lies inside the cells of that row or of the header
      row, and the copied text is the concatenation, in the order
      shown, of what the selected cells of the record show.
- [ ] With the record view off, the column cursor, selection and
      mouse drag behave as before (the existing tests pass unchanged).
- [ ] `docs/` no longer says or implies that the record view has no
      cursor or selection (see Execution notes).

## Execution notes

* **Crates:** codeless-tui (`selection.rs`, `mouse.rs`, `view.rs`,
  the cursor's and the selection's painting and their motions over
  the record layout); codeless-layout only if the record layout's
  source mapping proves to lack something (the labels' mapping, the
  wrapped lines of a field), which is then a finding to report before
  changing it.
* **Contract:** `docs/command-signatures.md`, rows `view.column`,
  `sel.start` and `view.record`: in the record view the column cursor
  and a selection stand on the record's lines, and what a selection
  across fields yields. The orchestrator edits them before dispatch,
  after the plan has settled the open points above. Whether the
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
  same record-view code, and its choice of key context).
