# Over-wide tables

As a reader
I want a table that cannot fit even after shrinking to switch to
horizontal scroll with the header and first column frozen
so that I can still read the whole table by scrolling instead of
losing columns.

## Refinement

* Cascade stage 3, triggered when shrinking to the column floor is
  not enough, or when wrapped rows become "very tall". Define the
  tall-row threshold concretely rather than leaving it open: a row
  whose wrapped height exceeds a fixed, documented number of lines
  (choose and record the exact value, e.g. 6 lines, when
  implementing) triggers scroll even if columns could otherwise meet
  their floor.
* Output: wide `Line`s at the table's natural, or lightly shrunk,
  width, plus metadata in the `Layout` result identifying the frozen
  header row and frozen first column, so a client can implement
  horizontal scroll by re-rendering only the non-frozen region.
* Layout itself does not scroll: it produces the wide lines and the
  frozen-region metadata only. The scrolling interaction is a later
  track's job, against a client's view state.
* The `Layout` result records which cascade stage applied
  (`natural`, `shrink_wrap` or `scroll`) per table block, so a
  client can show the stage and offer the alternatives.

## Acceptance criteria

- [x] A table whose columns cannot meet their floor even at maximum
      shrink switches to the scroll stage and produces lines wider
      than the layout width.
- [x] The `Layout` result marks the scrolled table's header row and
      first column as frozen.
- [x] A table whose wrapped rows exceed the documented tall-row
      threshold switches to the scroll stage even when columns would
      otherwise meet their floor.
- [x] `codeless render fixtures/wide-table.md --width 60` shows every
      cell's text: every source cell's text appears somewhere in the
      rendered output, across the frozen and scrollable regions
      combined.
- [x] The `Layout` result records the cascade stage
      (`natural`/`shrink_wrap`/`scroll`) used for each table block.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** table-natural, table-shrink-wrap.
* **Model:** sonnet.
