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

- [x] On the 100 000-line fixture, `view.column enabled=true`, then
      `view.cursor line=99999 col=3`, then column motions by key across
      the window's edge (`j` and `w` repeated past three screens, `b`
      back), each land on the offset today's view lands on, and the
      window holds at most the bound after every step (the probe counts
      blocks laid out, as in half 1's tests).
- [x] A selection started at line 10 and extended by `view.goto
      target=line value=99990` yanks the text between the two offsets,
      with at most two windows' worth of blocks laid out in total; the
      visible part is painted as before.
- [x] A click and a drag on the screen of the fixture scrolled to line
      50 000 place the column cursor and select the text today's view
      selects; a drag past the screen's bottom edge scrolls and goes on
      selecting.
- [x] On a generated markdown document of 5 000 headings with a link in
      every tenth paragraph, `hints.show` offers hints only for the
      visible links, `view.goto target=link direction=next` from the
      first screen to a link ten screens away slides to it and focuses
      it, and the TOC pane's entry for the last heading shows that
      heading; the window is bounded after each.
- [x] The record view of a table on the last screen of a long markdown
      document shows the row under the cursor as before.
- [x] Property test: the oracle property of viewport-layout, extended
      with `view.column`, `view.cursor col=`, column motions by key,
      `sel.start`, `sel.extend` by motions, `yank` (the text compared)
      and `sel.clear`: after each step the windowed view and the oracle
      agree, and the window is within the bound in every state; the
      wide-window rule is gone from `view.rs`.
- [x] Every existing TUI test and snapshot passes unchanged.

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

## As built (2026-10-16)

* **The rule is gone.** `DocView::wants_wide` is `rows.is_none()`: only
  a view without rows (the directory pane's, the area's before a client
  attaches) lays out the whole document, and `lay_out` decides that.
  `reconcile` and `widen` (called after every command and before every
  frame) could no longer act, since `attach` gives the area its rows
  before it is laid out; they are removed with their callers in
  `front_end.rs`. Half 1's `window.rs` unit test
  `a_window_of_markdown_moves_as_the_whole_document` keeps its
  whole-document view by clearing the rows and laying the view out
  again; `a_reweave_keeps_a_focused_link_screens_away` lost its
  `reconcile` calls, which were no-ops.
* **Beyond the window** (`window.rs`). Three ways, chosen by what is
  asked:
  * *A motion that walks* slides the window as it goes:
    `DocView::reach(line)` takes a global layout line, slides if the
    window does not hold it with a screen of slack around it, and gives
    the local index. The column motions (`Walk`, `move_rows` through
    `row_from`) count global lines, so `Spot.index` is global. They read
    the top and the cursor first and put them back at the end
    (`reveal_at`, or `place` when nothing moved), because a slide keeps
    a top only where the new window holds it.
  * *A position put far away* slides the window to it first:
    `place_column` goes through `locate(line)`; `sel.extend` through
    `hold_offset(free)`, which holds the offset's block and the one
    after it, so that `to_cell` of an offset between two blocks finds
    the next block's cell as the whole layout does.
  * *An offset only asked about* (the sticky column of a column cursor
    scrolled away from, the row of a line-mode selection's anchor) is
    answered from its top-level block laid out alone,
    `DocView::aside(offset, f)`, through the window layout closure with
    no previous. Up to four blocks are kept (`ASIDE`), and the cache is
    emptied by `lay_out` and `show_document!`. The probe sees these
    blocks: they are laid out.
  `DocView` gained `block_offsets` (each top-level block's start
  offset) for `block_of_offset`, `holds_offset` and `window_offsets`.
* **The selection** (`selection.rs`). `row_source` and `row_around`
  take a layout (`row_source_in`, `places_in` in `column.rs`), the
  view's or an aside one. `row_of` of an end outside the window is the
  window's first line or its last, which are off the screen like the
  real row. `selected_rows` scans only the part of the range that is in
  the window. A part outside that draws a character makes the window's
  first or last line the row there. "Draws a character" is read from
  the text as "has a character other than a line end", which is exact
  for text and source documents. For markdown it approximates, and it
  only decides which blank rows on the screen get the selection's mark.
* **Not in the execution notes, needed:** `cursor.rs` (`view.cursor
  col=` reads the top before `place_column` slides);
  `search_mode.rs`, where `Kept` and `search.row` keep the top and the
  row as global lines (they were local, which was right only while the
  column cursor kept the layout whole); and `view.rs`'s `reweave`,
  which keeps the focused link if the document still has a link of
  that id, not by looking for its run in the layout.
* **Hints, the link focus, the TOC, the record view, the mouse:** no
  change was needed beyond the rule. They read the screen's lines,
  which the window holds, or the document. The focus and the hints are
  ids, and a slide keeps them, as the whole layout kept them while
  scrolled away. `lay_out` still ends them.
* **Measured** (release, `serve --headless --size 100x30`, the
  100 000-line fixture, after the first frame): `view.cursor line=10`,
  `sel.start`, `view.column enabled=true`, `view.cursor line=99999
  col=3` 1 ms each; `view.goto target=line value=99990` with a
  selection 7 ms; `sel.get` of the 4 MB from line 10 to 99 990 57 ms
  (the `doc.text` round trip and sanitising); peak RSS 195 MB. Before
  this story each of the first four laid out the whole document once
  (0.30 s for the layout alone, half 1's figure). The first frame took
  10.5 s on a loaded machine; that is half 1's known `doc.outline`
  cost, not the window.
* **Verification.** The window tests and all three properties pass, the
  properties also at `PROPTEST_CASES=400`. `cargo test --workspace
  --no-fail-fast -- --skip first_frame` gave 4 426 passed and 0 failed
  in debug. `first_frame` is skipped because of half 1's known debug
  wall clock.
* **Limits.** `drawn_below` (whether a blank line is a spacer) still
  looks only within the window. At the window's edge it says "no
  spacer", which is right for text documents and for any block whose
  spacer is its own first line. `sel.start` on a mouse selection whose
  free end was scrolled far away puts the cursor there without moving
  the top, as before; the window then holds the cursor, not the old
  screen.
  * A column motion with a large count (`9999j`, `500w` with the column
    cursor on, or a `w` or `b` that runs to the end of the document and
    finds nothing) slides the window line by line within one command,
    so on the 100 000-line fixture it can take longer than a frame. It
    is no regression: before this story the column cursor laid out the
    whole document. A follow-up candidate: jump the window by the
    height pass for long walks.
  * `reweave` keeps the focus on a link id the new document still
    has, even when no run of that link is drawn anywhere; before, the
    focus was cleared in that case.

## Verified by the orchestrator (2026-10-16)

Red check 5 of 5 (split roles; the tests under `window_tests/` are
unchanged since the red commits). Suite: everything passes with
`first_frame` skipped, apart from watcher tests that time out while the
machine's inotify watches are exhausted. An independent review found
nothing serious (dead `reconcile`/`widen`, since removed; the two
limits above). Mutants: half 1's run (250: 198 caught, 11 timeouts,
39 missed) and a partial run of half 2's diff (stopped by Claude Code
for low memory at about 100 of 133; 17 missed). Of the 56 missed, 33
are killed by `window_tests/mutants.rs`, 3 are gone, 20 are argued
equivalent in the two commits' reports (each kill proven by applying
the mutation by hand). Half 2's remaining ~30 mutants are not run.
Merge waits on `doc.outline` of a text document (question 3).

## Merged (2026-10-17)

The rulings above were accepted by Andreas on 2026-10-17. Rebased on
`main` after viewport-layout: red check, `cargo fmt --check`, clippy
and `cargo xtask ci` pass (a first run failed once in `clip_both.rs`,
`auto_in_zellij_with_a_display_sends_one_osc_52_and_starts_the_program`,
a timeout under load from a parallel build; it passed 3 of 3 alone and
the whole suite passed on the rerun). Merged. Its last ~30 mutants are
still to run at the milestone's end.
