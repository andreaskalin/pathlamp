# Turning wrapping off on a very long line stays within the budget

As a reader with a one-line file of several megabytes open
I want turning wrapping off (or scrolling it sideways) to take no
longer than a frame
so that the screen does not freeze on that key, whatever the text.

## Refinement

* **Found 2026-12-15** by long-line-non-ascii-cost, whose stop rule
  fired. Timed quietly (`crates/pathlamp-tui/tests/long_line_budget.rs`,
  100 by 30, one line of 16 MiB, debug / release):
  * text that is not ASCII: 858-862 ms / 110-119 ms (the story's stop
    rule was 500 ms debug);
  * ASCII: 469-479 ms / 58 ms.

  The test's bound is 2 s debug, 400 ms release, chosen so that a CI
  runner 2 to 4 times slower than this machine passes
  (search-budget-on-runners). The non-ASCII turn is the ignored test
  `a_line_of_16_mib_with_text_that_is_not_ascii_turns_wrapping_off_within_the_budget`;
  the ASCII turn runs, with little room on a slow runner.
* **Why** (long-line-non-ascii-cost's "As built"): with wrapping off a
  piece is one row of up to 16 KiB. The window holds the screen's
  pieces and up to `REACH` (64 KiB) on either side, about 30 to 36
  pieces, and lays each out once (`layout_pieces`, from
  `DocView::hold` in `crates/pathlamp-tui/src/window.rs`). A piece
  that is not ASCII goes through the builder's path for graphemes that
  are not printable ASCII (`crates/pathlamp-layout/src/builder.rs`,
  `measure` and `shown`): each such grapheme is measured twice (once
  for `alone`), each with a `format!` and a second segmentation.
* A screen shows at most 100 columns of each chopped row. Laying out
  16 KiB per row to show 100 cells of it is the larger cost for both
  kinds of text.
* **Adjust before dispatch** (a strong model, against the code). Two
  shapes to weigh: make the builder's non-ASCII path cheaper (one
  measure per grapheme, no `format!`), and lay out only the part of a
  chopped row that can be on screen at the current horizontal scroll
  (which touches the layout's source mapping and the `view.hscroll`
  limits). Split if over 8 points.

## Adjusted (2026-12-15, against the code)

One story, 7 points (5 before). Nothing blocks dispatch; there are no
open questions for Andreas in this story. One cost found beside it
(the first sideways scroll) is a story of its own, with a question of
its own (see "Found, not in this story").

### Where the time goes (counted, not guessed)

Timed with a copy of the workspace outside the repository, with a
print around each window layout, each height pass call, the dispatch
and the present (`long_line_budget.rs`, 100 by 30, one line of
16 MiB, 1025 pieces; load average 3 to 9 while a mutants run was
paused or light). Turning wrapping off on the line that is not ASCII,
debug / release, the steps from one run at load average 3:

| step | pieces | time |
|---|---|---|
| height pass (`measure_lines_within`, 8 calls of 4 pieces) | 0..33 | 195 / 24 ms |
| window layout (`layout_pieces`, placed by `lay_out_keeping`) | 0..33 | 320 / 48 ms |
| window placed anew around pieces 0..8, then 0..33 again | 25 laid out again | 243 / 36 ms |
| present (first frame after the turn) | | 7 / under 1 ms |
| **the turn** (four runs) | | **770-920 / 110-131 ms** |

On the ASCII line the height pass is 4 / 0.3 ms (measured from the
bytes) and the rest is the same shape: 250 + 190 ms in debug.

* **The window lays out 25 of its 33 pieces twice.**
  `set_document_wrap` lays out again (`lay_out_keeping`, which slides
  the window to the old top: pieces 0..33), then `show_place` calls
  `locate_holding`, which holds the cursor's piece and three more
  (`hold_around(piece, 3)`: pieces 0..4). `hold` finds the window
  holds them, but the chopped near check (`DocView::near`,
  long-line-layout-cost's "a chopped window kept too long") sees 29
  pieces, 475 KB, beyond those four, more than twice `REACH`, and
  places the window anew around them: pieces 0..8. Then `settle_at`
  places the screen (`place`, `slide`), which needs 28 rows, and the
  window is placed a third time: 0..33, with 25 pieces laid out again.
  The same happens on the first sideways scroll from a wrapped view
  (`scroll_sideways`).
* **A chopped piece is laid out through the wrapper.** With wrapping
  off a piece of a cut line is a logical line with no wrapping set and
  no hard wrap, so `Builder::end` passes its items to `wrap_items` with
  an endless width: every word is collected into a `Vec<Item>` of its
  own, then moved again. Laying out 34 chopped ASCII pieces allocates
  273 MB in 803 000 allocations (1.44 per grapheme); 34 pieces that are
  not ASCII, 1 044 000 (about 2.2 per grapheme). Each grapheme's text
  is a `String` of its own as well.
* **A grapheme that is not printable ASCII is measured twice**, each a
  `format!` and a second segmentation (`builder::measure`): once for
  its width after the last grapheme (`shown`), and once for its width
  alone (`push_item`'s `alone`). Printable ASCII after such a grapheme
  takes the same path, since the shortcut asks for printable ASCII on
  both sides. The height pass (`heights::chopped_measure`) shares
  `shown`: measuring one chopped piece that is not ASCII makes about
  8 200 allocations.

### What exists

* `DocView::hold` (`crates/pathlamp-tui/src/window.rs`) with its
  three checks (the lines asked for and `SLACK`, the pieces asked for,
  and chopped, `near`); `hold_blocks`, called by `locate`,
  `locate_last`, `locate_from`, `locate_holding` and `hold_offset`,
  passes the pieces; `slide` and `place` pass only lines.
* The area's `probe` (test builds) reports each run of pieces laid out
  fresh (`window::fresh`), and `window_tests::laid_out` counts them;
  `measure_probe` does the same for the height pass.
* `Builder::end` (`crates/pathlamp-layout/src/builder.rs`): soft wrap
  (`wrap_items`) when no hard wrap is set, also with an endless width;
  `hard_wrap_items` for `Breaking::Hard`, `Breaking::Never` and a hard
  wrap.
* `builder::shown` and `builder::measure` (long-line-non-ascii-cost
  made them free functions); `heights::chopped_measure` uses `shown`
  and takes `width_of` of the row it builds.
* `pathlamp-text` owns `unicode-segmentation`;
  `grapheme_boundary_at_or_after` already uses a `GraphemeCursor`.
* `pieces_cost_budget.rs` has a per-thread allocator that counts
  bytes; `long_line_budget.rs` has the ignored test this story
  un-ignores.

### What is stale in the story

* "Laying out 16 KiB per row to show 100 cells of it is the larger
  cost": not the largest. A quarter of the turn (more than a third on
  the ASCII line) is the window laid out twice; the rest is the height
  pass and one layout of 33 pieces.
* **Shape 2, lay out only the part of a chopped row that can be on
  screen: not taken.** A row of 100 cells instead of a piece would
  change what a row maps (P98: with wrapping off one row per piece),
  so the position map, a selection by rows, the search marks, the
  column cursor and `seams` would read a partial row; every sideways
  step would lay the window out again; the window-equivalence property
  compares with the whole layout. It is not needed: the three steps
  below bring the turn to about 380 / 50 ms.
* **Fewer pieces when chopped: not taken.** The window is 33 pieces
  for 28 rows: one per row on screen and 4 pieces (`REACH`) below. It
  cannot hold fewer than the screen's rows, and dropping `REACH` saves
  at most 4 pieces (12 %) while every scroll of a line lays out again.
* **"(or scrolling it sideways)"**: a sideways scroll of a view already
  chopped is cheap (the present, 100 / 10 ms). The first sideways
  scroll of a wrapped view is not, and for another reason (see "Found,
  not in this story"). This story covers the wrap-off turn, and the
  sideways turn only where it shares that turn's cost (the window laid
  out twice).
* Optimising `unicode-segmentation` and `unicode-width` in the debug
  profile was tried: about 10 % off the height pass, little else. Not
  taken.

### Design

**1. Lay each piece out once in a turn** (`window.rs`, `DocView::hold`).

* The near check applies to the lines a slide asks for (`blocks` is
  `None`: the screen), not to the pieces `hold_blocks` asks for, which
  the window must already hold. Each `hold_blocks` caller that moves
  the screen (`locate*`) is followed by `settle_at`, `place` and
  `slide`, which applies the check to the screen; so a window placed
  around a long line is still not kept for a screen of short lines far
  from it.
* Tried in the copy: the turn lays out 0..33 once, then holds it (no
  piece laid out again). `window_tests::long_lines` (the window kept
  too long, its bound and its case with `REACH` made 64 MiB) and the
  window properties passed.
* Another shape is fine if the tests below pass (for example the near
  check measured from the screen's pieces and the asked pieces
  together); a window must not be kept further than the
  `check_window` bound.

**2. A line that is never broken skips the wrapper** (`builder.rs`,
`Builder::end`).

* With no wrapping set, no hard wrap and so an endless width,
  `wrap_items` returns one row of every item, the first item's width
  set to its `alone` width (`Wrapper::place` does that for the first
  item of a row; no row is ended, so no whitespace is dropped). `end`
  makes that row directly. `Breaking::Never` and the hard paths stay
  as they are.

**3. Measure a grapheme once, without allocating** (`pathlamp-text`,
`builder.rs`).

* `pathlamp-text` gets a function that says whether a grapheme joins
  the one before it (for example `joins(last, next) -> bool`): a
  `GraphemeCursor` at the seam, with `last` given as the context it
  asks for; no allocation.
* `builder::measure`: when the grapheme's sanitised text is the
  grapheme itself (`sanitise` borrowed) and it does not join the last
  grapheme, its width is `grapheme_width` of it and it becomes the
  last; otherwise as today (`format!`, `width_of` of the join, the
  last grapheme of the join). Since `width_of` is the sum of the
  graphemes' widths, the two agree whenever the seam is a boundary.
* `builder::shown`: the printable ASCII shortcut holds after any last
  grapheme it does not join, not only after printable ASCII.
* `last` keeps its buffer (cleared and filled, not a new `String` per
  grapheme); an unchanged grapheme is returned borrowed; `alone` in
  `push_item` uses the same path. `chopped_measure` then allocates
  only its row.
* Tried in the copy (not allocation-free yet): all of
  `pathlamp-layout`'s tests passed, the piece properties and
  `heights_measure_pieces` with the `nasty` units included.

**4. Measure, then un-ignore.** Time both lines' wrap-off turn, and the
ASCII line's first sideways scroll, in both builds on a quiet machine,
and write them in "As built". With 1 to 3 in the copy (load average
3, two runs):

| turn | today | with 1 to 3 |
|---|---|---|
| wrap off, ASCII | 442-563 / 62-101 ms | 219-230 / 27-31 ms |
| wrap off, not ASCII | 866-920 / 110-131 ms (once 252-293) | 381-479 / 45-53 ms |
| first sideways scroll, ASCII | 641-645 / 72-151 ms | 413-418 / 39-40 ms |
| page scroll chopped, not ASCII | 604-629 / 71-72 ms | 417-431 / 47-62 ms |

Room for a runner 4 times slower means at most 500 ms debug and
100 ms release here. If the quiet debug wrap-off turn of the line
that is not ASCII is above 500 ms after 1 to 3, stop and report. The
next levers, each touching more: measure a chopped piece's height
without its width (its height is 1 and its `first_text` is known;
only `view.hscroll`'s reach needs `widest`), and an `Item`'s text as
a range into one buffer per line instead of a `String` per grapheme.

### Tests that drive it (red first)

* **Red, step 1** (`window_tests/long_lines.rs`, a count of work): on
  a one-line file of 64 pieces at `SIZE`, `view.wrap` off lays out no
  piece twice: the pieces laid out in the turn (`laid_out`) are no more
  than the window holds after it. The same for `view.hscroll` to
  offset 10 from the wrapped view. Today the window is laid out, cut to
  8 pieces, and laid out again.
* **Red, steps 2 and 3** (`pieces_cost_budget.rs`, counts of work; the
  allocator also counts allocations, not only bytes):
  * `heights_pieces` of one chopped piece that is not ASCII (the
    test's pattern) makes fewer than 100 allocations. Today about
    8 200, one per grapheme that is not printable ASCII.
  * `layout_pieces` of one chopped piece makes fewer than 1.1
    allocations per grapheme, ASCII or not. Today 1.44 (ASCII) and
    about 2.2 (not ASCII).
* **Guards, may pass at once:**
  * a property in `builder.rs`'s tests: for any last grapheme and next
    grapheme from the `nasty` kinds (tabs, wide, combining, ZWJ emoji,
    a flag, regional indicators, Hangul jamo, an Indic conjunct, a
    prepended mark, controls, escapes, bidi), the new `measure` gives
    what the join gives (`width_of(last + text) - width_of(last)`, the
    sanitised text, the last grapheme of the join). The layout and the
    height pass share the rule, so `heights_measure_pieces` cannot
    catch a wrong width; this property can.
  * unit tests in `pathlamp-text` for the join function: a letter and
    a combining mark, a pair and a third regional indicator, an emoji
    ZWJ sequence, Hangul L and V, CR and LF, a prepended mark, empty
    strings.
  * for step 2, a unit test that a chopped line with leading and
    trailing whitespace and a tab gives the rows `wrap_items` gives.
* **Viewer** (`long_line_budget.rs`): the ignored test loses its
  `#[ignore]`; the ASCII test gets the first sideways scroll
  (`view.hscroll` to offset 10) as a turn within the bound. They are
  the evidence for criterion 1, not red tests.

### Found, not in this story

* **The first sideways scroll of a wrapped view of a long line that is
  not ASCII takes 8.4-8.6 s in debug and 0.9-1.0 s in release** (the
  same line, load average 3); with 1 to 3 about 5.4 s / 0.6 s. That
  is `max_hscroll`, which measures every piece of the document chopped
  (`widest_chopped`, 1025 pieces) to know how far `view.hscroll` may
  go: long-line-layout-cost's known limit. Bringing it within the
  bound needs either an exact width of a whole 16 MiB line counted far
  more cheaply, or a reach that is not exact (an upper bound, so the
  view could scroll into blank space), or the count as a job. That is
  a user-visible choice for Andreas. Recommended: file it as a release
  2 bug story (for example sideways-reach-cost), adjusted on its own.
* Painting a chopped row while scrolled sideways draws the whole row
  of up to 16 KiB into a scratch row (`render_body`, `copy_cells`):
  about 100 ms debug / 10 ms release per frame on these lines. Within
  the budget; it fits that story too.

### Open questions

None for this story: no row, column or reach changes (P98 stands),
and the stop rule in step 4 is the usual one.

## Acceptance criteria

- [x] Turning wrapping off lays each piece out once: on a one-line
      file of 64 pieces, `view.wrap` off, and `view.hscroll` to an
      offset from the wrapped view, lay out no more pieces than the
      window holds after the turn (`window_tests/long_lines.rs`).
- [x] A chopped piece costs a bounded number of allocations, not
      several per grapheme: `heights_pieces` of a chopped piece that
      is not ASCII makes fewer than 100, and `layout_pieces` of a
      chopped piece fewer than 1.1 per grapheme, ASCII or not
      (`pieces_cost_budget.rs`). The new measure of a grapheme gives
      what the join gives, on the `nasty` kinds (a property in
      `builder.rs`).
- [x] The ignored test in `long_line_budget.rs` runs (no `#[ignore]`)
      and passes within its bound, and the ASCII test has the first
      sideways scroll as a turn within it. The wrap-off turn of both
      lines and that sideways turn are timed quietly in both builds
      and written in "As built", with room for a runner 4 times
      slower; if the debug wrap-off turn of the line that is not
      ASCII is above 500 ms there, the story stops and reports (step 4
      of the design).
- [x] The window-equivalence properties
      (`crates/pathlamp-tui/src/window_tests/property.rs`), the
      chopped-window bound (`window_tests/long_lines.rs`) and the
      layout's piece properties (`pieces_props.rs`,
      `heights_measure_pieces`) still hold.

## Execution notes

* **Depends on:** long-line-non-ascii-cost (merged).
* **Crates:** pathlamp-text (the join function), pathlamp-layout (the
  builder), pathlamp-tui (the window, the budget test).
* **Files:** `crates/pathlamp-tui/src/window.rs` (`hold`, `near`, the
  module docs on the near check), `window_tests/long_lines.rs`;
  `crates/pathlamp-layout/src/builder.rs` (`end`, `shown`, `measure`,
  `push_item`, tests), `heights.rs` (`chopped_measure`, only if its
  buffers change); `crates/pathlamp-text/src/width.rs` and `lib.rs`
  (the join function and its tests);
  `crates/pathlamp-layout/tests/pieces_cost_budget.rs` (allocation
  counts); `crates/pathlamp-tui/tests/long_line_budget.rs` (no
  `#[ignore]`, the sideways turn, its docs and the bound's comment).
  No new dependency; no contract change.
* **Points:** 7 (5 before the adjustment): the window 2, the unbroken
  line 1, the grapheme measure 3, the timings and the test 1. The
  first sideways scroll's reach is not in it.
* **Split roles:** yes. Step 3 sets the width of every unit, so the
  column every cell maps to (the layout's source mapping), and step 2
  changes how items become a row; step 1 decides which pieces the
  window holds. One agent writes the red tests and the guards, the
  orchestrator checks them red, a second agent implements without
  editing them, as long-line-non-ascii-cost did.
* **Model:** opus.

## As built

Two commits on top of the test writer's four; no test, contract or
dependency changed.

* **Step 1** (`crates/pathlamp-tui/src/window.rs`, `DocView::hold`):
  the chopped near check is made only when no pieces are asked for
  (`blocks` is `None`: a slide to the screen). `hold_blocks` holds the
  pieces asked for without cutting the window to them; the slide that
  follows a `locate*` applies the check to the screen. The module docs
  say so. Both red tests in `window_tests/long_lines.rs` pass, with the
  window kept too long, its bound and the window properties.
* **Step 2** (`builder.rs`, `Builder::end`): a logical line with no
  wrapping set and no hard wrap (an endless width, soft) is one row of
  its items, the first item's width set to its `alone` width, as
  `wrap_items` gives it; the wrapper is not called.
* **Step 3**:
  * `pathlamp_text::joins` asks a `GraphemeCursor` at the seam. The
    end of `last` (up to 60 bytes) and the first character of `next`
    are copied into a buffer on the stack and given as one chunk; more
    of `last` is given as context only if the cursor asks. Given the
    character before the seam only as context, the cursor (1.13.3)
    takes a prepended mark to join a control after it (U+0600 then
    `\n`, which the stub's property found), so that character is always
    in the chunk.
  * `builder::shown`: a tab is borrowed spaces (owned only past 64);
    a grapheme whose sanitised text is itself and that does not join
    the last (`apart`) is borrowed, as wide as its graphemes (`alone`;
    one character is one grapheme, without segmenting), and its last
    grapheme becomes the last, in the same buffer. Printable ASCII
    after printable ASCII keeps its shortcut, and after anything it
    does not join takes the same path at width 1. Otherwise as before
    (`measure`, the join). `push_item`'s width alone and `cells` use
    the same path (`width_after`, `shown`). `chopped_measure` is
    unchanged: it now allocates only its row and the last grapheme's
    buffer.
* **Timings** (`long_line_budget.rs`, `--nocapture`, best of 3 to 5
  runs). A mutants run kept the machine loaded the whole time (load
  average 12 to 35); no quiet run was possible. Debug / release:

  | turn | load 13-19 |
  |---|---|
  | wrap off, ASCII | 226-241 / 27-33 ms |
  | wrap off, not ASCII | 400-468 / 46-53 ms |
  | first sideways scroll, ASCII | 420-443 / 39-47 ms |

  Single runs under the heavier load went to 870 ms / 105 ms (load
  20 to 31). The stop rule (quiet debug wrap-off turn of the line that
  is not ASCII above 500 ms) did not fire on the best runs, which are
  within 100 ms debug of the design's estimate (381-479 ms); a quiet
  run should confirm it before criterion 3 is ticked.
* `long_line_linear.rs` failed once at load 34 (the ratio of times)
  and passed in the three reruns.
* **Timed quietly by the orchestrator, 2026-12-15 15:35** (mutants
  paused, load average 8 and falling; three runs each, debug /
  release): wrap off, not ASCII, 397-443 / 45-46 ms; wrap off, ASCII,
  226-285 / 28-60 ms; the first sideways scroll of the ASCII line,
  414-437 / 39-41 ms. Under the stop rule's 500 ms; criterion 3 ticked.
