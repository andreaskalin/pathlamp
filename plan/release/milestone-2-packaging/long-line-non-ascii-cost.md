# A very long line of text that is not ASCII opens within the budget

As a reader who opens a one-line file of several megabytes that is not
plain ASCII (minified JavaScript with non-ASCII strings, a log line of
another script)
I want it to open, and wrapping to turn off, within a frame
so that such a line stalls the viewer no more than an ASCII one does.

## Refinement

* **Found 2026-12-15** by long-line-layout-cost (the viewer half): the
  window now counts pieces, and a 16 MiB ASCII line is within the
  budget on every turn. On a 16 MiB line that is not ASCII two turns
  are not (100 by 30, debug / release, a machine shared with a mutants
  run):
  * the open: 638-1031 ms / 104-177 ms;
  * turning wrapping off: 859-1664 ms / 113-185 ms.

  Wrap on (101-178 / 14-22 ms) and a page scroll (2-4 / 0 ms) are
  within it. The two turns are the ignored test in
  `crates/pathlamp-tui/tests/long_line_budget.rs`
  (`a_line_of_16_mib_with_text_that_is_not_ascii_opens_and_turns_wrapping_off_within_the_budget`).
* **Why** (long-line-layout-cost's "As built"; both are the layout
  half's, `crates/pathlamp-layout`):
  * the piece table (`pathlamp_layout::pieces`, `cut_starts`) walks
    every grapheme of the whole line and counts its characters to find
    the cuts and their start columns: 448 ms in debug, 45 ms in
    release;
  * a chopped piece (wrapping off: one row of up to 16 KiB) is measured
    by laying it out and then laid out again, about 3.5 ms in release
    and 30 ms in debug; a screen of 28 chopped rows alone is 100 ms /
    800 ms.
* The ASCII wrap-off turn shares the second cause at a smaller cost
  (260-289 ms debug, 34-37 ms release); fixing it here gives the
  test's bound more room on CI runners.
* **Adjust before dispatch** (a strong model, against the code): the
  likely shape is finding a cut without walking the line from its
  start (a cut at a byte boundary moved to the next grapheme boundary,
  the start column counted lazily, or kept from a cheap count that
  does not segment graphemes), and laying a chopped piece out once,
  its width taken from that layout. Split if over 8 points.

## Adjusted (2026-12-15, against the code)

One story, 6 points (5 before). Nothing blocks dispatch; there are no
open questions for Andreas.

### What exists

* **The piece table** (`crates/pathlamp-layout/src/pieces.rs`):
  `pieces` makes it once per document (the viewer calls it from
  `DocView::cut_pieces`, `crates/pathlamp-tui/src/window.rs`, at the
  first layout and when a plan starts or stops; turning wrapping off
  does not make it again). For each cut line it calls `cut_starts`,
  then counts the column of each start with `chars().count()` between
  starts. `fallback::lay_out` calls `cut_starts` too, when a whole cut
  line is laid out (`layout`, not the viewer's window).
* **`cut_starts`** takes the mark `k * PIECE_BYTES` as the cut when the
  bytes on both sides are printable ASCII. Otherwise
  `boundary_at_or_after` walks the graphemes from the start of the
  piece before: about 16 KiB of segmentation for each such cut. In the
  test's line (a pattern of 64 bytes with a wide character and a
  combining mark) about one mark in three needs the walk.
* **The column count is not the cost.** The ASCII line of 16 MiB has
  the same `chars().count()` over every byte, and its table takes
  0.6 ms in release and 0.7 ms in debug (long-line-layout-cost, "As
  built"); the line that is not ASCII takes 45 / 448 ms. The cost is
  the grapheme walk. (long-line-pieces' "As built" names the column
  count for its 16 ms; the numbers above say otherwise.) `Pos.col` is
  in characters from the start of the source line, and `chars().count()`
  is a byte scan already: it stays.
* **Chopped pieces** (`heights_pieces`, `pieces.rs`): a piece of a cut
  line that is printable ASCII is measured from its bytes
  (`plain_cells`, `plain_measure` in `heights.rs`). Any other piece is
  measured by `build_piece` and `summarise`: it is laid out, its lines
  dropped. The window then lays the same piece out again
  (`layout_pieces`, called from `DocView::hold`), so a chopped piece
  that is not ASCII is laid out twice per turn.
* **What a chopped turn lays out.** Chopped, `hold` places the window
  around the screen's pieces (about 28 rows, one piece each) with at
  most `REACH` (64 KiB, 4 pieces) on either side, and measures up to
  that reach first (`measure_lines_within`): about 32 to 36 pieces,
  each measured and then laid out.
* **A chopped piece is one row of one run** (class `text`, no link, no
  style, no tokens in `build_piece`; no spacing above a `line` block,
  which `plain_measure` already assumes). Its measure is fixed but for
  the width: `height` 1, `first_text` `Some(0)` for the first piece of
  its line and `None` for the others (a piece is never empty), no
  heading starts. `widest` is `line_width` of that row: `width_of` the
  run's text, which is each grapheme sanitised (`sanitise`) and each
  tab expanded to the next tab stop, the column counted from the
  piece's start as `Builder::measure` counts it.
* **Tests that exist and guard this:** `cut_starts` against
  `expected_starts` (a walk of every grapheme,
  `crates/pathlamp-layout/tests/pieces_common/mod.rs`) in
  `pieces_props.rs`; `heights_pieces` against a layout of each piece
  (`heights_measure_pieces`, wrapped and not, the `nasty` units: tabs,
  wide, combining, ZWJ emoji, a flag, escapes, controls, bidi); the
  cost of one piece near the end (`pieces_cost_budget.rs`: allocated
  bytes, which do not depend on the load, and a ratio of times); the
  window-equivalence properties in the viewer.

### What is stale in the story

* "the start column counted lazily, or kept from a cheap count that
  does not segment graphemes": the start columns already come from a
  cheap count (`chars().count()`, a byte scan, fast in debug too). Only
  the cut needs to change.
* "a cut at a byte boundary moved to the next grapheme boundary": that
  is the rule today (the first grapheme boundary at or after the mark).
  It stays, so every cut is where it is today and no row moves. What
  changes is where the search starts: at the mark, not at the piece
  before.
* "laying a chopped piece out once, its width taken from that layout":
  the height pass measures a piece before the window lays it out (to
  place the window, and for `G` and `view.hscroll`, which measure
  every piece). Taking the width from the window's layout would leave
  those measures to a builder. The design below measures a chopped
  piece without laying it out instead; the window lays it out once.
* "The ASCII wrap-off turn shares the second cause": an ASCII piece is
  measured from its bytes already. Its turn is the one layout of each
  piece in the window, about 1 ms each in release; this story does
  not change it.

### Design

**1. Find a cut near its mark** (`pathlamp-text`, `pieces.rs`).

* `pathlamp-text` (which owns `unicode-segmentation`) gets a function
  for the first grapheme boundary at or after an offset, given a
  stretch before it as context (for example
  `grapheme_boundary_at_or_after(text, from, at)`, `from` a boundary
  before `at`). It moves `at` forward to a character boundary (no
  `ceil_char_boundary`: rust-version is 1.88), then asks
  `unicode_segmentation::GraphemeCursor` (`is_boundary`, then
  `next_boundary`) with the text from a short way before `at` (a
  bound such as 1 KiB, never before `from`) as the chunk.
* Most text needs only the character before `at`. A few rules need
  more context (a run of regional indicators: pairs; an emoji ZWJ
  sequence; an Indic conjunct). When the cursor asks for context from
  before the bounded chunk (`GraphemeIncomplete::PreContext`), the
  function walks the graphemes from `from`, as `boundary_at_or_after`
  does today. So the result is always exact, and the cost on such a
  line is never more than today's.
* `cut_starts` calls it with `from` the previous piece's start. The
  ASCII shortcut stays. The columns stay `chars().count()` between
  starts.

**2. Measure a chopped piece without laying it out** (`heights.rs`,
`pieces.rs`, `builder.rs`).

* In `heights_pieces`, a piece of a cut line that is not printable
  ASCII, with wrapping off (`options.wrap_lines` false: the viewer
  passes that whenever it chops, scrolled sideways too), is measured
  by a count: one row, `first_text` as above, and `widest` the width
  of the row's text.
* The count walks the piece's graphemes once and builds the row's
  text (each grapheme as the builder shows it, a tab as its spaces),
  then takes `width_of` of it, so `widest` is `line_width` of the row
  by construction. The rule for a grapheme's text and width at a
  column is `Builder::measure`'s: share it (a function both call), do
  not copy it. Keep the builder's shortcut for printable ASCII after
  printable ASCII, so most graphemes cost nothing.
* With wrapping on, a piece that is not ASCII is still measured by
  laying it out: its rows depend on every grapheme's width and
  `alone` cells, and the wrapped turns are within the budget.
* The window lays each chopped piece out once. `G` and `view.hscroll`
  on a line that is not ASCII measure every piece by the count, which
  is cheaper than today's seconds; this story does not bound them
  (long-line-layout-cost's known limit stays, with the new numbers in
  "As built").

**3. Measure, then un-ignore.** Time both turns in both builds on a
quiet machine and write the numbers in "As built", as
long-line-layout-cost did. The bound (2 s debug, 400 ms release)
leaves room for a runner 4 times slower only if a turn takes at most
500 ms in debug and 100 ms in release here. The estimate after 1 and
2: open about 60 / 200 ms (release / debug; the piece table near
1 ms), wrap off about 75 ms in release and 500 to 650 ms in debug,
nearly all of it laying out some 34 pieces of 16 KiB once each.
If the debug wrap-off turn is above 500 ms quiet, do not tune further
here: stop and report. The next cost is the builder's path for a
grapheme that is not printable ASCII (`Builder::measured`: two
measures per grapheme, one of them for `alone`, a `format!` and a
second segmentation each), which touches every layout and is its own
story.

### Tests that drive it (red first)

* **Red, criterion 1:** a ratio of times in `pieces_cost_budget.rs`:
  `pieces` on a line of 8 MiB with a unit that is not ASCII in every
  64 bytes (the cost test's pattern) takes no more than 4 times what
  it takes on an ASCII line of the same length. Today it is about 50
  times in release and several hundred in debug. A ratio, as
  `long_line_linear.rs` has one, not a wall-clock bound.
* **Red, criterion 2:** a count of work in `pieces_cost_budget.rs`:
  `heights_pieces` of one chopped piece that is not ASCII allocates
  less than a quarter of the bytes `layout_pieces` of that piece does.
  Today it allocates more (it lays the piece out).
* **Guards, may pass at once:** `nasty` in `pieces_common/mod.rs` gets
  runs of regional indicators (odd and even counts, and one run longer
  than the context bound across a mark), a skin-tone emoji, Hangul
  jamo and an Indic conjunct (a consonant, a virama, a consonant), so
  that `cut_starts` against `expected_starts` and
  `heights_measure_pieces` with wrapping off meet every rule that needs
  context. A unit test in `pathlamp-text` for the new function at a
  character boundary, inside a character, inside a grapheme, at the
  end, and with context asked for before the chunk.
* **Viewer:** the ignored test in `long_line_budget.rs` loses its
  `#[ignore]`. It is not a red test: on this machine both turns pass
  the bound today (long-line-layout-cost, "As built"). It is the
  evidence for criterion 3.

### Open questions

None. The cut rule and every row stay as they are (P98), and the
stop rule in step 3 is the usual one for a story that proves larger.

## Acceptance criteria

- [x] Making the piece table of a long line that is not ASCII costs
      about what an ASCII line costs: on a line of 8 MiB with a unit
      that is not ASCII in every 64 bytes, `pieces` takes no more than
      4 times its time on an ASCII line of that length
      (`pieces_cost_budget.rs`). The cuts and their columns are where
      they are today: `cut_starts` gives `expected_starts` on the
      property generators, with regional indicator runs, emoji
      sequences, Hangul and an Indic conjunct across the marks.
- [x] A chopped piece of a cut line that is not ASCII is measured
      without being laid out: `heights_pieces` with wrapping off
      allocates less than a quarter of what `layout_pieces` of that
      piece allocates, and its measure (height, `first_text`,
      `widest`) is the layout's (`heights_measure_pieces`, wrapped and
      not).
- [x] The ignored test in `long_line_budget.rs` runs (no `#[ignore]`)
      and passes within the bound the test has (2 s debug, 400 ms
      release). Its turns are timed on a quiet machine in both builds
      and written in "As built"; if the debug wrap-off turn is above
      500 ms there, the story stops and reports (step 3 of the design).
      **Stopped 2026-12-15:** quiet, the debug wrap-off turn is 860 ms
      ("Timed quietly" in "As built"). The open runs; the wrap-off
      turn stays ignored and moved to
      [chopped-turn-cost](chopped-turn-cost.md).
- [x] The window-equivalence properties
      (`crates/pathlamp-tui/src/window_tests/property.rs`) and the
      layout's piece properties (`pieces_props.rs`) still hold: every
      row maps to its source, start columns included.

## Execution notes

* **Depends on:** long-line-layout-cost (merged).
* **Crates:** pathlamp-text (the boundary function), pathlamp-layout
  (cuts, the chopped measure), pathlamp-tui (the budget test).
* **Files:** `crates/pathlamp-text/src/width.rs` (or beside
  `graphemes`) and its tests; `crates/pathlamp-layout/src/pieces.rs`
  (`cut_starts`, `boundary_at_or_after` kept as the walk it falls back
  to, `heights_pieces`), `heights.rs` (the count), `builder.rs`
  (`Builder::measure`'s rule shared); tests
  `crates/pathlamp-layout/tests/pieces_cost_budget.rs`,
  `pieces_common/mod.rs`, `pieces.rs`;
  `crates/pathlamp-tui/tests/long_line_budget.rs` (no `#[ignore]`,
  its module and constant docs). Docs: the module docs of `pieces.rs`
  ("Where a line is cut") and `heights.rs` ("How a block is
  measured"). No new dependency (`unicode-segmentation` is in
  pathlamp-text already); no contract changes.
* **Points:** 6 (5 before the adjustment): the cut 2, the chopped
  measure 3, the timings and the test 1. The builder's path for text
  that is not ASCII is not in it (step 3).
* **Split roles:** yes. The cut decides where every piece starts and
  the column of its rows (the layout's source mapping), and the count
  must match the builder's widths. One agent writes the red tests and
  the generator additions, the orchestrator checks them red, a second
  agent implements without editing them; as long-line-pieces did.
* **Model:** opus.

## As built

* **The cut** (design step 1): `pathlamp_text::grapheme_boundary_at_or_after`
  moves the offset to a character boundary and asks
  `unicode_segmentation::GraphemeCursor` (`is_boundary`, then
  `next_boundary`) with at most 1 KiB before it as context
  (`BOUNDARY_CONTEXT`, never before `from`). Any incomplete answer
  (`PreContext`: a long run of regional indicators, an emoji ZWJ
  sequence or an Indic conjunct with a long run of marks) falls back to
  walking the graphemes from `from`, the old walk, now private to
  `width.rs`. `cut_starts` calls it with the previous piece's start; the
  layout's own `boundary_at_or_after` had no caller left and is gone.
  The ASCII shortcut and the `chars().count()` columns are unchanged.
* **The chopped measure** (design step 2): the builder's per-grapheme
  rule is a free function, `builder::shown` (the printable-ASCII
  shortcut, else `builder::measure`, the old `Builder::measure` made
  free so that it takes the options); `push_item` calls it, and its
  `alone` width is 1 for printable ASCII (what the measured path gave
  it too) and measured otherwise. `heights::chopped_measure` builds the
  row's text with `shown` and takes `width_of` of it: one row,
  `first_text` `Some(0)` unless the row's text is empty, no heading
  starts. `heights_pieces` uses it for a piece that is not printable
  ASCII when `wrap_lines` is off; with wrapping on such a piece is still
  laid out. Module docs of `pieces.rs` ("Where a line is cut") and
  `heights.rs` ("How a block is measured") say so.
* **Measured** (`tests/long_line_budget.rs`, 100 by 30, one line of
  16 MiB, `--test-threads=1`, `nice -n 15`): **not on a quiet machine**.
  A mutants run kept the load at 32-34 (`uptime` 14:18, load average
  32.4-33.5) the whole time, so the ASCII turns are the load gauge
  (their quiet numbers are in long-line-layout-cost's "As built"). Three
  runs per build, debug / release:

  | turn | ASCII, here | ASCII, quiet (before) | not ASCII, here | not ASCII, quiet (estimate) |
  |---|---|---|---|---|
  | open | 241-311 / 70-94 ms | 117-142 / 47-52 ms | 257-507 / 90-172 ms | 100-200 / 60-125 ms |
  | wrap off | 929-1104 / 118-158 ms | 260-289 / 34-37 ms | 1737-1888 / 235-339 ms | 445-535 / 66-80 ms |
  | wrap on | 61-62 / 8-11 ms | 31-35 / 4 ms | 143-179 / 15-29 ms | |
  | page scroll | 4 / 0 ms | 2 / 0 ms | 3-4 / 0 ms | |

  The estimate is the ratio of the two lines' turns in the same run
  (wrap off: 1.7-1.9 in debug, 1.9-2.2 in release) times the ASCII
  line's quiet time. Before this story the line that is not ASCII took
  638-1031 / 104-177 ms to open and 859-1664 / 113-185 ms to turn
  wrapping off (a machine shared with a mutants run). Under this load
  every turn passed the test's bound (2 s / 400 ms), the debug wrap-off
  turn by 5-13 %.
* **Stop rule (design step 3):** the debug wrap-off turn is estimated at
  445-535 ms quiet, around the 500 ms of the rule; it was not tuned
  further. What is left is laying out some 34 pieces of 16 KiB once
  each, the builder's path for a grapheme that is not printable ASCII
  (`Builder::push_item`: two measures per grapheme, one for `alone`,
  each a `format!` and a second segmentation), which touches every
  layout and is its own story. A quiet timing in both builds is still
  owed (criterion 3 is not ticked for that).
* **Checks:** `cargo fmt --check` and `cargo clippy --all-targets -- -D
  warnings` clean; `cargo xtask ci` passed in full under the same load
  (load average 31-39), `long_line_budget.rs`, `pieces_cost_budget.rs`,
  `pieces_props.rs`, `grapheme_boundary.rs` and the window properties
  included, no test failing.
* **Timed quietly by the orchestrator, 2026-12-15 14:30** (the mutants
  run paused for the minute, after 25 orphaned `pathlamp serve`
  processes it had left spinning were stopped: they were the load in
  every number above). `long_line_budget.rs`, two runs each, debug /
  release:

  | turn | `main` f293d3b9 | this branch |
  |---|---|---|
  | ASCII open | 114-154 / 51-54 ms | 115-118 / 47 ms |
  | ASCII wrap off | 457-513 / 61-62 ms | 469-479 / 58 ms |
  | not ASCII, open | 629-706 / 98-124 ms | 182-221 / 55-80 ms |
  | not ASCII, wrap off | 1099-1587 / 146-151 ms | 858-862 / 110-119 ms |
  | not ASCII, wrap on | 99-102 / 13 ms | 91-92 / 13 ms |

  The stop rule fires (wrap off, not ASCII, 860 ms debug > 500 ms). The
  open of the line that is not ASCII runs in a test of its own; the
  wrap-off turn stays ignored, moved to chopped-turn-cost (release 2):
  laying out the 30-odd chopped pieces near the screen, the builder's
  path for graphemes that are not printable ASCII. The ASCII wrap-off
  turn is 470 ms in debug on `main` already (the morning's 260-289 ms
  were before long-line-layout-cost's last fix, 82311a7e), which leaves
  a runner 4 times slower little room under 2 s: chopped-turn-cost
  takes that too.

