# The column cursor, selection, mouse, hints, TOC and record view on the window

As a reader
I want to select text, click, type a hint and open the table of
contents in a 100 000-line file as cheaply as I scroll it
so that the window that makes a large file open at once is not
undone by the first selection I make in it.

Split from viewport-layout on 2026-10-15, when its red tests showed
that `view.info`'s `top` needs a whole-document height pass and the
story could not stay under 8 points (P59; viewport-layout's "Decided"
and "Split"). Half 1 is the window, the height pass and the pager
motions and jumps; this is half 2.

## Refinement

* *What half 1 leaves.* After viewport-layout the view lays out a
  window of top-level blocks, `top` and `cursor` are local indices
  into it, `base` is the whole-document line of its first line, and
  the window is **wide** (every block, today's layout) while the
  column cursor is on, a selection exists, the record view is on,
  hints are shown or a link is focused: the *wide-window rule*, there
  because these features read `layout.lines` beyond the screen. This
  story makes each of them work on the narrow window and removes the
  rule, so that the window is narrow always (the directory pane's
  view excepted: it stays wide, a listing is not where the cost is).
* *The column cursor* (`column.rs`, `column_motion.rs`). A place is a
  source offset; the cursor's layout line is in the window. What scans
  forward or back for the next line with a place (`column.rs:129`,
  `column_motion.rs:216`, `287`: `cursor + 1..layout.lines.len()`)
  stops at the window's edge and slides when it gets there: a motion
  that leaves the window slides it by a screen and goes on, so a word
  motion across the window's edge lands where today's does. `view.cursor
  col=` on a line far away jumps first (half 1), then places the
  column. `place_column(line, col)` and `column_place()` need no
  change: the line they look at is in the window.
* *The selection* (`selection.rs`). A selection is a pair of source
  offsets; its anchor may leave the window while the reader scrolls on.
  What finds the layout line an offset stands on by scanning the whole
  layout (`selection.rs:312`, `420`) asks the window first and, outside
  it, answers from the document (the offset's source line, the block
  that holds it) without laying out; the yank takes the text from the
  document's text by offsets, which it does already, so a selection
  from line 10 to line 99 990 copies the right text with two windows
  laid out in total. The visible part of the selection is painted from
  the window's lines (`selection.rs:854` takes `rows` from `top`, in
  the window already).
* *The mouse* (`mouse.rs`). Every hit is on a screen row, which the
  window holds; the clamps to the last layout line (`mouse.rs:255`,
  `260`, `287`) clamp to the window's last line and, when the drag goes
  past the screen's edge, the view scrolls (sliding) and the drag goes
  on in the new window. The wheel is `view.scroll`.
* *Hints and the link focus* (`hints.rs`, `link.rs`). Candidates are
  the links with a run on a visible layout line: visible lines are in
  the window. `view.goto target=link` by direction steps through the
  document's links (they come from `doc.links`, not the layout); a
  link outside the window is reached by sliding to its block (its
  source range names it), then focused by its run. `lay_out` ends the
  hints and the focus today; a slide is a layout too, so the focus and
  the hints survive a slide that keeps their lines in the window and
  end when it does not (a hint typed for a link that left the screen
  was already gone).
* *The TOC* (`toc.rs`) is built from `doc.outline`, not the layout;
  entering an entry is `view.goto` by its source line (half 1). Nothing
  but the test: a heading far away.
* *The record view* (`record.rs`) lays out the table row under the
  cursor with `layout_record`; the cursor's table is a top-level block
  in the window. Nothing but the test.
* *Then* the rule goes: no feature of the view lays out the whole
  document any more, and `window()` is bounded in every state. The
  oracle property of half 1 is extended with these steps.
* *After verification* the orchestrator removes the oracle
  (`src/window_tests/oracle/`) and the property tests that drive it, in
  a commit of its own, saying so; `first_frame.rs`, `jumps.rs` and
  `scrolling.rs` stay, and so do this story's bounded tests.

## Acceptance criteria

- [ ] On the 100 000-line fixture, `view.column enabled=true`, then
      `view.cursor line=99999 col=3`, then column motions by key across
      the window's edge (`j` and `w` repeated past three screens, `b`
      back), each land on the offset today's view lands on, and the
      window holds at most the bound after every step (the probe counts
      blocks laid out, as in half 1's tests).
- [ ] A selection started at line 10 and extended by `view.goto
      target=line value=99990` yanks the text between the two offsets,
      with at most two windows' worth of blocks laid out in total; the
      visible part is painted as before.
- [ ] A click and a drag on the screen of the fixture scrolled to line
      50 000 place the column cursor and select the text today's view
      selects; a drag past the screen's bottom edge scrolls and goes on
      selecting.
- [ ] On a generated markdown document of 5 000 headings with a link in
      every tenth paragraph, `hints.show` offers hints only for the
      visible links, `view.goto target=link direction=next` from the
      first screen to a link ten screens away slides to it and focuses
      it, and the TOC pane's entry for the last heading shows that
      heading; the window is bounded after each.
- [ ] The record view of a table on the last screen of a long markdown
      document shows the row under the cursor as before.
- [ ] Property test: the oracle property of viewport-layout, extended
      with `view.column`, `view.cursor col=`, column motions by key,
      `sel.start`, `sel.extend` by motions, `yank` (the text compared)
      and `sel.clear`: after each step the windowed view and the oracle
      agree, and the window is within the bound in every state; the
      wide-window rule is gone from `view.rs`.
- [ ] Every existing TUI test and snapshot passes unchanged.

## Execution notes

* **Crates:** codeless-tui (`view.rs`: the wide-window rule removed;
  `column.rs`, `column_motion.rs`, `selection.rs`, `mouse.rs`,
  `hints.rs`, `link.rs` where they read past the screen; `toc.rs` and
  `record.rs` only if a test shows a need). Tests: new files under
  `crates/codeless-tui/src/window_tests/` (`column.rs`, `selection.rs`,
  `mouse.rs`, `links.rs`, with the probe and `window()` of half 1), and
  `property.rs` extended.
* **Commands:** none; `view.column`, `view.cursor`, `sel.*`, `yank`,
  `hints.*`, `view.goto target=link`, `toc.*` serve it.
* **Depends on:** viewport-layout (half 1). Disjoint from ansi-input
  in files except `view.rs`; the second to merge rebases.
* **Model:** opus.
* **Points:** 5.
* **Split roles:** yes: layout's source mapping under the column
  cursor and the selection; one agent writes the red commits (the
  oracle property extended, the bounded tests), the orchestrator checks
  them red, a second implements and does not edit them nor the oracle.

## Ruled (orchestrator, 2026-10-16; for Andreas to review)

The test author found two criteria whose wording contradicts the
contract or the existing tests that the last criterion keeps. The
contract and the existing tests win; the red tests state the
compatible reading, and the implementer does not change the behaviour
named here.

* *Criterion 4, `view.goto target=link direction=next` to a link ten
  screens away.* `docs/command-signatures.md` gives `link` as the next
  or previous link in view, and `tests/links.rs` pins that a link
  outside the viewport is not selected until scrolled to. Tested
  instead: scroll about ten screens, focus a visible link there; the
  focus survives a scroll of a line and the window stays bounded.
* *Criterion 3, "a drag past the screen's bottom edge scrolls".*
  `docs/configuration.md` says the view does not scroll while you drag,
  and `tests/mouse_select_pins.rs` pins it. Tested instead: the
  selection runs from the press to the last row's cell past the edge
  and equals the source between its ends; scrolling is not asserted.
* Smaller readings: `j` past three screens runs down from the top
  (line 99999 has one line below it); "started at line 10" is
  `view.cursor line=10` then `sel.start mode=char`; the TOC test
  reaches the last entry with `pane.open name=toc`, `G`, `enter`, and
  checks the selected entry and the document show the section.
* The TOC test passes before the work: the TOC never widened the
  window.
