# A hit far to the right is brought into view

As a reader of wide tables and long lines
I want `n` to show me the hit it went to
so that I need not look for it by scrolling sideways.

## Refinement

* **Found 2026-12-27** by the tests of plain-cell-costs-little; older. In a table that scrolls sideways, and in lines that are
  not wrapped, a search puts the cursor on the row of the hit and marks it, but the view stays where it was sideways, so
  the hit may be off the screen. Known since frozen-column-in-container, which noted it and settled nothing.
* **Settled:** as `less -S` (its `--match-shift`, on by default) and vim (`nowrap`) do. A hit that is on the screen moves
  nothing. One that is not scrolls the view so that all of it is seen, with some columns to its left where there is room;
  beside a frozen first column it is not under that column. A hit in the frozen column needs no scroll.
* A search from a view that is scrolled sideways, without the column cursor, ends the scroll and lays the place it leaves
  out again (up to 1.4 MB of a wide table): look at both together.
* **Settled 2026-12-27, as less and vim (`incsearch`) do:** the search while it is typed scrolls sideways as well. Escape gives back the view
  as it was before the prompt, sideways too; Enter keeps what is shown. What the cursor motions of the column cursor do is not
  part of this.
* **Settled while the tests were written, 2026-12-27:**
  * Each typed letter starts from the view before the prompt, as `incsearch` does. A hit wider than the screen whose start is seen moves nothing.
  * A target of a project search has the start of the hit and not its end: the start is brought into view with room to its right as well.
  * The list of `search.filter_lines` has lines and no columns: a jump from it goes to the line, as now. Not part of this.
  * A plain `nav.goto` with a column does not scroll sideways, as now; only a jump from a results list does.
  * What moves the view may not ask for a search and wait for it: the range of the hit comes from the live search in the core, by an accessor of
    `Session` that is not part of the command API. The place gone to is laid out once.

## Acceptance criteria

- [ ] `n`, `N`, a search and a jump from a results list to a hit off the screen sideways bring it into view: a table of 250
      columns, a chopped long line, a code block.
- [ ] So does the search while it is typed; Escape gives back the view as it was, sideways too.
- [ ] A hit on the screen does not move the view.
- [ ] The place that is left is not laid out again.

## Execution notes

* **Crates:** pathlamp-tui, an accessor in pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** opus.
