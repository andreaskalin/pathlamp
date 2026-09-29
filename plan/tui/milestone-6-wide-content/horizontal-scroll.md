# Horizontal scrolling

As a reader
I want to scroll a wide table or a long code line sideways
so that I can read every column and every character without the
terminal's width deciding what I can see.

## Refinement

* One new command, `view.hscroll offset=<n>` (absolute) or
  `count=<n>` (relative, signed, in columns), moves the viewport's
  horizontal position. It only has an effect on lines
  `codeless-layout` marked as over-wide in the layout result — an
  ordinary paragraph line has nothing to scroll.
* For a table that `markdown/milestone-3`'s `table-scroll` story put
  into the scroll stage, the layout result carries frozen-region
  metadata (header row, first column). This story draws those regions
  at a fixed screen position every frame and scrolls only the
  remaining cells, rather than scrolling the whole line uniformly.
* A long code line has no header or first-column concept — it scrolls
  as a single unit, with the line-number gutter (this milestone's
  `line-numbers` story) staying fixed for the same reason a table's
  first column does.
* Horizontal position is part of view state, like the vertical scroll
  position (`docs/architecture.md`, "Views and clients"), and is
  recorded in a location's `view` field, so going back after scrolling
  sideways and then following a link restores the horizontal position
  too, the same way it already restores the vertical one
  (`tui/milestone-2`'s `back-and-forward` story).
* Scrolling clamps at the content's actual width rather than scrolling
  past it into blank space, matching `view.scroll`'s own clamp-at-ends
  behaviour (`tui/milestone-1`'s `motions` story).
* Out of scope: deciding whether a line should wrap or scroll in the
  first place — that is `wrap-toggle`, this milestone's sibling story.

## Acceptance criteria

- [ ] `dispatch("view.hscroll", {count:10})` on a fixture table wider
      than the viewport moves the visible column range right by 10
      columns, verified via `view.info`'s reported horizontal offset.
- [ ] `view.render` after scrolling shows the header row's text
      unchanged in position while the body rows' visible columns have
      shifted, on a fixture in the scroll stage.
- [ ] `view.render` after scrolling shows the first column's text
      unchanged in position for every row.
- [ ] `dispatch("view.hscroll", {count:100000})` on a fixture clamps
      at the content's actual maximum offset rather than scrolling
      into blank space, verified via `view.info`.
- [ ] `nav.follow` and then `nav.back` after scrolling a table
      sideways restores the exact horizontal offset, verified via
      `view.info`.

## Execution notes

* **Crates:** codeless-core (`view.hscroll` handler and view-state
  restore-on-back wiring), codeless-tui (frozen-region rendering).
* **Commands:** view.hscroll (new).
* **Depends on:** markdown/milestone-3 (table-scroll's frozen-region
  metadata); tui/milestone-1 (motions, view state).
* **Model:** sonnet.
