# Lists

As a reader
I want nested, numbered, task and loose or tight lists laid out with
aligned markers and hanging indents
so that a long or deeply nested list stays readable and lines up
correctly.

## Refinement

* Each nesting level indents by a fixed number of columns, reusing
  the `wrapping` story's `prefix_first`/`prefix_next` mechanism for
  the hanging indent.
* Ordered lists number from the list block's `start` value; marker
  width is aligned across sibling items, so `9.` and `10.` both
  reserve two digits and every item's continuation text lines up in
  the same column.
* Task items render their `[ ]`/`[x]` marker from the item block's
  `task` field, set by the `gfm-extras` story.
* A tight list (the `tight` flag on the list block) renders with no
  blank line between items; a loose list renders with one.
* A list nested inside a list item lays out independently at its own
  level: its own marker style, its own marker width.

## Acceptance criteria

- [ ] An ordered list with items 1 through 10 aligns every
      continuation line to the same column, accounting for the
      two-digit marker at item 10.
- [ ] A tight list renders with no blank line between items; the same
      list marked loose renders with one blank line between items.
- [ ] A task item renders `[ ]` or `[x]` matching the block's `task`
      state.
- [ ] A list nested inside a list item indents by one additional
      level, verified by comparing each line's leading column to its
      nesting depth.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** layout-core, wrapping.
* **Model:** sonnet.
