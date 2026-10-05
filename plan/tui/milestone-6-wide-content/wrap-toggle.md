# Wrap or scroll

As a reader
I want to override whether a wide table or a long code line wraps or
scrolls
so that I can keep a table's cells wrapped for a quick read, or switch
to scrolling when I need to see a code line exactly as written.

## Refinement

* One new command, `view.wrap enabled=true|false`, applies to the
  table or code block under the cursor and overrides
  `codeless-layout`'s own cascade choice for that block: a table that
  would shrink and wrap can be forced to the horizontal-scroll stage
  instead, and a long code line, which `markdown/milestone-2`'s
  `code-frames` story marks as "wrap or horizontal scroll, never
  clipped", can be switched either way.
* The override is remembered per block (keyed by block id, which is
  stable within a revision per `docs/architecture.md`'s document
  model), not globally, so wrapping one table does not force every
  other table in the document into the same state.
* With no override set, the block uses whatever stage
  `codeless-layout` chose automatically — this story adds a manual
  exception, it does not change the cascade's own default logic
  (`markdown/milestone-3`).
* Toggling to scroll on a block that was showing wrapped cells resets
  its horizontal offset to zero, so the reader starts from the left
  edge rather than wherever the wrap happened to leave the cursor
  column.
* Code, never a table cell's inline markup, is preserved exactly when
  scrolled rather than wrapped — this is the practical reason to
  prefer scroll for code: wrapping a long line of code changes where
  each character falls relative to its neighbours.
* Out of scope: changing the cascade's own floor and threshold values
  (`markdown/milestone-3`'s concern) and record view (its own story).

## Acceptance criteria

- [x] `dispatch("view.wrap", {enabled:false})` with the cursor on a
      table fixture that would otherwise shrink-and-wrap makes
      `view.render` show it in the horizontal-scroll stage instead,
      with `view.hscroll` then able to move it sideways.
- [x] `dispatch("view.wrap", {enabled:true})` on a long code line
      previously shown scrolled makes `view.render` show it wrapped,
      with no line exceeding the viewport width.
- [x] The override is per block: toggling one table's wrap state on a
      fixture with two wide tables leaves `view.render`'s rendering of
      the other table unchanged.
- [x] Toggling a wrapped table to scrolled resets its horizontal offset
      to zero, verified via `view.info` immediately after the toggle.
- [x] `view.wrap` on a cursor position that is not inside a table or
      code block returns error 1002.

## Execution notes

* **Crates:** codeless-core (`view.wrap` handler and per-block override
  state), codeless-tui (rendering the overridden stage).
* **Commands:** view.wrap (new).
* **Depends on:** horizontal-scroll; markdown/milestone-2 (code-frames),
  markdown/milestone-3 (the cascade).
* **Model:** sonnet.
