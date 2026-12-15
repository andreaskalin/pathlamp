# The first sideways scroll of a very long line stays within the budget

As a reader with a one-line file of several megabytes open, wrapped
I want the first scroll sideways to take no longer than a frame
so that the screen does not freeze on that key.

## Refinement

* **Found 2026-12-15** adjusting chopped-turn-cost (measured in a copy
  of the workspace, quiet, 100 by 30): the first `view.hscroll` of a
  wrapped view of a 16 MiB line that is not ASCII takes 8.4-8.6 s in a
  debug build and 0.9-1.0 s in release; with chopped-turn-cost's steps
  about 5.4 s / 0.6 s. The bound of `long_line_budget.rs` is 2 s debug,
  400 ms release.
* **Why:** `max_hscroll` (`crates/pathlamp-tui/src/view.rs`) measures
  every piece of the document (1 025 pieces) to find the widest line,
  the limit of a sideways scroll. long-line-layout-cost recorded this
  as a known limit (`G` and `view.hscroll` measure every piece). An
  ASCII piece is measured from its bytes, so the ASCII line is cheap.
* **Smaller, within the budget:** painting chopped rows while scrolled
  sideways draws each whole 16 KiB row, about 100 ms debug / 10 ms
  release a frame.

## Open question (for Andreas)

1. **How far a sideways scroll may go, while the widest line is not
   known yet.** Background: the scroll stops at the widest line's end,
   and knowing that width on a 16 MiB line that is not ASCII means
   measuring every grapheme of it. The ways out: (a) count that width
   much more cheaply but exactly; (b) accept an upper bound (the byte
   length of the longest piece), so the view can scroll into blank
   space past the end of the widest line; (c) measure it as a
   background job, letting the scroll go as far as is measured so far,
   then further when the job ends. *Recommended default:* (a) if the
   adjustment finds a count that fits the budget, otherwise (c), which
   follows the hard rule that long work is a job and shows nothing
   wrong.

   **Decided 2026-12-15 (P99):** (a), Andreas. If no exact count fits
   the budget, report up before taking (b) or (c).

## Adjusted (2026-12-15, against the code)

One story, 5 points (as estimated). An exact count fits the budget, so
P99's (a) holds: no upper bound, no job. It needs one build setting
(the text crate optimised in debug builds); that is reported up below,
with a default. Nothing else blocks dispatch.

### Where the time goes (counted, not guessed)

Timed in a copy of the workspace outside the repository, with a print
around `widest_chopped` and counters in `heights::chopped_measure`
(`long_line_budget.rs`'s line that is not ASCII, 100 by 30, 1 025
pieces, 14.3 million graphemes). Debug / release, load average 8:

| step | time |
|---|---|
| `chopped_measure`'s loop of `shown` over every grapheme | 3 050 / 287 ms |
| `width_of(&row)`: the same row segmented and measured again | 2 030 / 214 ms |
| **the reach** (`max_hscroll`, all 1 025 pieces) | **5 080 / 503 ms** |
| the rest of the turn (window laid out chopped, present) | about 400 / 45 ms |
| **the first `view.hscroll`** | **5 580 / 558 ms** |
| a second `view.hscroll` | 98 / 9 ms |

At load 22 the same turn took 9 245 / 558 ms. So chopped-turn-cost
brought the story's 8.5 s / 1 s down to about 5.6 s / 0.56 s, still
far over the bound (2 s / 400 ms).

* **Every grapheme is walked twice.** `chopped_measure` walks the
  piece with `shown` and builds the row, then `width_of` segments the
  row again. The second walk is redundant: the loop's column equals
  `width_of(&row)` on all 1 025 pieces (counted).
* **Segmenting is the floor, not our loops.** On the 16 MiB line:
  segmenting every grapheme costs 1 180-1 430 / 147 ms; segmenting
  only the stretches that are not ASCII (1.55 million graphemes)
  424-506 / 30 ms; a byte scan with a closure 100 / 5 ms;
  `chars().count()` under 1 ms (std is built optimised).
* **Optimising `unicode-segmentation` and `unicode-width` in debug
  does not help** (segmenting all: 1 430 to 1 180 ms): their iterator
  is inlined, so it is compiled in the calling crate at that crate's
  level. Optimising `pathlamp-text` does, when the count runs inside
  it: `width_of` over the whole line 190 ms debug.
* **The ASCII line's reach** is `plain_cells`' byte scan in
  `pathlamp-layout`: 95-142 / 3 ms. Its sideways turn (414-437 ms
  quiet debug) includes it.

### What exists

* `DocView::max_hscroll` and `widest_chopped`
  (`crates/pathlamp-tui/src/window.rs`, not `view.rs`): the widest
  line chopped is cached in `DocView::reach` per text width and
  options, so only the first sideways scroll pays. Wrapped and
  windowed, it calls the measurer on all pieces with chopped options;
  chopped, it measures the prefix to the end (`measure_to`).
* `heights_pieces` (`crates/pathlamp-layout/src/pieces.rs`): a
  printable ASCII piece by `plain_cells`; any other chopped piece by
  `chopped_measure` (`heights.rs`), which uses the builder's
  `shown` (`builder.rs`).
* `pathlamp_text::width_of`, `grapheme_width`, `graphemes`, `joins`,
  `sanitise`, `is_unsafe`.
* Guards: `heights_pieces_gives_each_piece_its_lines_widest_and_first_text`
  (`crates/pathlamp-layout/tests/pieces_props.rs`, compares `widest`
  with the layout's `line_width`), `the_widest_line_is_measured_alike_in_a_window_and_whole`
  (`window.rs` tests), the allocation counts in
  `pieces_cost_budget.rs`.

### What is stale in the story

* The numbers (8.4-8.6 s / 0.9-1.0 s): now about 5.6 s / 0.56 s.
* "`max_hscroll` (`crates/pathlamp-tui/src/view.rs`)": it is in
  `window.rs`; `view.rs` holds `reach`.
* "(b) an upper bound" and "(c) a background job": not needed.
* The painting cost while scrolled sideways (the story's "smaller"
  note): measured again, 90-100 / 9 ms a turn. Within the budget; not
  in this story.

### Design

**1. Count a chopped piece's width from its bytes, and segment only
what is not ASCII** (`pathlamp-text`, new non-generic function).

* Between two printable ASCII bytes there is always a grapheme
  boundary (no ASCII character is Extend, ZWJ, SpacingMark, Prepend or
  a regional indicator), and a segmentation that starts at a boundary
  gives the same boundaries as the whole text's.
* So the piece is walked as runs of printable ASCII bytes and
  stretches between them. A run counts one cell per byte, without
  segmenting. Its last byte goes with the stretch after it (a
  combining mark may join it). A stretch runs on to the first of two
  printable ASCII bytes in a row, so its end is a boundary (a
  prepended mark may join the byte after it).
* A stretch with no tab and no character `sanitise` replaces is
  measured as `width_of` measures it (the sum of `grapheme_width`).
  Since the row is then the text itself, this is what
  `width_of(&row)` gives today.
* Any other stretch is measured by the builder's rule, as today:
  `shown` from the column counted so far, `last` being the printable
  ASCII byte before the stretch (or empty at the piece's start). So a
  piece with one tab pays for one stretch, not the piece.
* The scan, the segmenting and the widths run inside `pathlamp-text`,
  in functions that are not generic and not `#[inline]`: a generic or
  inlined function is compiled in the calling crate, at its level.
  The function reports where a stretch needs the builder's rule, and
  `chopped_measure` (`pathlamp-layout`) does that part with `shown`.
* `chopped_measure` returns the same `BlockHeight`: height 1,
  `first_text` when anything shows, `widest` the counted width. No
  second walk, no row `String`.

**2. Optimise `pathlamp-text` in debug builds** (workspace
`Cargo.toml`): `[profile.dev.package.pathlamp-text] opt-level = 3`.
The test profile inherits it. Debug assertions and overflow checks
stay on (separate settings). Release builds do not change.

**3. The ASCII check in `pathlamp-text` too.** `plain_cells` (the
printable ASCII test of a piece, `heights.rs`, used by `pieces.rs`)
calls a non-generic function there, so the ASCII line's reach drops
from about 100 ms debug to a few. Small; the ASCII sideways turn gains
the same.

**Tried in the copy** (exact on the test's line: the same widest on
every piece; all of `pathlamp-layout`'s tests passed with it). Debug /
release:

| variant | load | reach | first `view.hscroll` |
|---|---|---|---|
| today | 8 | 5 080 / 503 ms | 5 580 / 558 ms |
| `shown` only on the stretches | 5 | 1 360 / 153 ms | 1 750 / 198 ms |
| `width_of` on the stretches, in `pathlamp-layout` | 2.5 | 750 / 71 ms | 1 100 / 112 ms |
| the same, `pathlamp-text` optimised | 1.7 | 130 / 71 ms | 420 / 112 ms |
| steps 1 and 2 (the walk inside `pathlamp-text`) | 8 | 75 / 70 ms | 365 / 112 ms |

With step 2 the wrap-off turn of the line that is not ASCII also fell
from about 400 to 204 ms debug, and the ASCII sideways turn was
about 400 ms debug, 95 ms of it the reach that step 3 removes.

Release stays at about 112 ms, a little over the 100 ms that leaves
room for a runner 4 times slower (the bound is 400 ms). The next
lever: inside a stretch, a printable ASCII grapheme is one cell
without `grapheme_width`, and a stretch's tab and sanitise check share
its walk.

**4. Measure, then add the turn.** The test of the line that is not
ASCII (`a_line_of_16_mib_with_text_that_is_not_ascii_wraps_again_and_scrolls_within_the_budget`
or a new one) gets its first `view.hscroll` (offset 10, from the
wrapped view) as a timed turn within the bound. Time it, and the
ASCII line's, quietly in both builds, and write them in "As built".

**Stop rule.** If the quiet debug turn of the first `view.hscroll` on
the line that is not ASCII is above 500 ms after steps 1 to 3, stop
and report. If the quiet release turn is above 100 ms after the lever
above, record it and report (it is within the bound); do not take an
upper bound or a job without Andreas (P99).

### Tests that drive it (red first)

* **Red, step 1, a count of work** (`heights.rs` or `builder.rs`
  tests, a counter on `shown` in test builds): `chopped_measure` of a
  piece of the test's pattern (16 KiB, a wide character and a
  combining mark every 54 bytes) calls `shown` on no grapheme; a
  piece of that pattern with one tab, only on the graphemes of the
  stretch holding the tab. Today it calls `shown` on every grapheme.
* **Red, step 1, the count itself** (`pathlamp-text` unit tests and a
  property): for any text from ASCII, wide, combining, tabs, controls,
  bidi, prepended marks, regional indicators, ZWJ emoji, Hangul jamo
  and an Indic conjunct, the new count's width (where it does not ask
  for the builder's rule) equals `width_of` of the text, and it asks
  for the rule exactly for the stretches with a tab or a character
  `sanitise` replaces. Red with a stub.
* **Guard, may pass at once** (`pathlamp-layout`, a property): the new
  `chopped_measure` gives what today's gives (the `shown` loop and
  `width_of(&row)`, kept in the test as the oracle) on the `nasty`
  kinds and in both width options (ambiguous narrow and wide).
  `heights_pieces_gives_each_piece_its_lines_widest_and_first_text`
  and the window's widest-line test must still pass.
* **Viewer** (`long_line_budget.rs`): the first sideways scroll of the
  line that is not ASCII as a turn within the bound. It fails today
  (5.6 s debug), so it is red too, but by time; it is the evidence
  for the criterion, not the only red test.

### Open questions

1. **May `pathlamp-text` be built optimised in debug builds** (step
   2)? Background: tests run in debug builds, and on CI a debug
   runner may be 4 times slower than this machine. The count of
   design step 1 is exact and fast in release without it (70 ms). In
   debug, segmenting 1.5 million graphemes at no optimisation costs at
   least 424 ms on this machine, so the turn would be about 1.1 s:
   within the bound (2 s) but with room for a runner only about 2
   times slower. One line in the workspace `Cargo.toml` makes the
   text crate (small, pure) compile optimised in debug; the cost is a
   slightly longer debug build of that crate and a weaker debugger
   view of its locals. *Recommended default:* yes, take the line; it
   is a build setting, not a contract or behaviour, and it also
   halves the wrap-off turn in debug. If Andreas says no, keep design
   step 1 alone and accept the debug turn of about 1.1 s (still exact,
   still within the bound), not (b) or (c).

## Acceptance criteria

- [x] A chopped piece's width is counted from its bytes: printable
      ASCII runs without segmenting, other stretches with
      `pathlamp-text`'s widths, and only a stretch with a tab or a
      character `sanitise` replaces by the builder's rule (`shown`).
      On a piece of the test's pattern `shown` is called on no
      grapheme, and with one tab only on that tab's stretch (a count
      of work). The new count equals today's `chopped_measure` (kept
      as the oracle) on the `nasty` kinds in both width options (a
      property), and the piece properties still hold.
- [x] The first `view.hscroll` of a wrapped view of a 16 MiB line,
      ASCII and not, is a timed turn in `long_line_budget.rs`, within
      its bound. Both are timed quietly in both builds and written in
      "As built"; if the debug turn of the line that is not ASCII is
      above 500 ms there, the story stops and reports (the stop rule
      above).
- [x] The scroll still stops exactly at the widest line's end: the
      window's widest-line test and the `view.hscroll` tests pass
      unchanged.

## As built (2026-12-15)

* **The count** is `pathlamp_text::row_width(text, options, rule)`
  (`crates/pathlamp-text/src/width.rs`), not generic and not inlined:
  `rule` is a `&mut dyn FnMut(stretch, column, byte before) -> usize`.
  The text is cut at every pair of printable ASCII bytes; a run counts
  a cell a byte, its last byte starts the stretch after it, a stretch
  runs on to the first byte of the next pair. A stretch with a tab or
  a character `sanitise` replaces goes to `rule`; any other is summed
  as `width_of` sums it, a one-byte printable grapheme counted 1
  without `grapheme_width`. The tab and sanitise check first looks for
  a byte such a character starts with (below a space, DEL, 0xC2, 0xE2,
  0xF3); only then does it walk `pieces`. `sanitise::replacement` is
  now `pub(crate)` for the property. `is_printable_ascii` is the
  printable ASCII check (design step 3); `plain_cells` calls it.
* **`chopped_measure`** (`heights.rs`) calls `row_width`; its rule runs
  `shown` over the stretch's graphemes from the column given, `last`
  being the byte before (one `String` reused). No row, no second walk.
  `first_text` is `Some(0)` whenever the piece is not empty: every
  grapheme shows as something (a tab as at least one space, a
  sanitised character as its replacement), as the oracle checks.
* **Tests.** In `pathlamp-text`: five unit tests and the property
  `a_row_is_as_wide_as_its_graphemes_and_asks_for_the_rule_where_it_must`
  (the width equals `width_of`, stretches cut at grapheme boundaries,
  the column and the byte given, the rule asked exactly for stretches
  with a tab or a replaced character, every such character in one; on
  units of every kind named and on any string, both ambiguous widths).
  The work count and the oracle property are in `builder.rs`'s tests,
  not in `crates/pathlamp-layout/tests/`: both need `shown`, which is
  crate-private. A thread-local counter on `shown` (test builds only)
  counts its calls: 0 on 16 KiB of the budget test's pattern (13 953
  before), 3 (the tab's stretch `e\tl`) with one tab.
  `a_chopped_piece_measures_as_the_builder_shows_it` keeps today's
  loop (`shown` on every grapheme, `width_of(&row)`) as the oracle, on
  the builder tests' units plus line breaks, a lone CR, a tag
  character, an isolate and ambiguous width, any tab width, both
  ambiguous widths; it passed at once and still does.
  `long_line_budget.rs` has
  `a_line_of_16_mib_with_text_that_is_not_ascii_scrolls_sideways_within_the_budget`;
  the ASCII line's sideways scroll was already a timed turn there.
* **Timings** (100 by 30, the first `view.hscroll` offset 10 from the
  wrapped view, three runs each, load average 3.2 to 3.5):

  | build | line that is not ASCII | ASCII line |
  |---|---|---|
  | debug, before (red commit, load 15) | 5 449 ms | 410 ms |
  | debug, steps 1 and 3 | 1 132 ms | 460 ms |
  | debug, steps 1 to 3 | 442-451 ms | 324-327 ms |
  | release, steps 1 to 3 | 112 ms | 38 ms |
  | release, with the byte check | 104-106 ms | 38-39 ms |

  Of the release turn of the line that is not ASCII, the reach (all
  1 025 pieces measured) is about 62 ms, the rest of the turn about
  40 ms; in debug about 136 ms and 310 ms. The turn of wrapping off on
  that line fell from about 400 to 220 ms in debug.
* **Stop rule:** did not fire in debug (about 450 ms, under 500 ms).
  Release stays a little over 100 ms (104-106 ms) after the lever
  (printable ASCII graphemes counted without `grapheme_width`, the byte
  check before the tab and sanitise walk): recorded and reported, within
  the bound of 400 ms; no upper bound and no job (P99).
* `window.rs` did not change.

## Execution notes

* **Depends on:** chopped-turn-cost (merged); question 1 decided (P99,
  `docs/decisions.md`); open question 1 above (has a default).
* **Crates:** pathlamp-text (the count), pathlamp-layout (the height
  pass), pathlamp-tui (the budget test); the workspace `Cargo.toml`
  (one profile line).
* **Files:** `crates/pathlamp-text/src/width.rs` and `lib.rs` (the
  count, its tests, the printable ASCII check);
  `crates/pathlamp-layout/src/heights.rs` (`chopped_measure`,
  `plain_cells`, the module docs on how a block is measured),
  `crates/pathlamp-layout/src/builder.rs` (only a test counter on
  `shown`, if it goes there), a property in
  `crates/pathlamp-layout/tests/` (beside `pieces_props.rs` or
  `heights.rs`); `crates/pathlamp-tui/tests/long_line_budget.rs` (the
  turn, its docs, the bound's comment); `Cargo.toml` (`[profile.dev.package.pathlamp-text]`).
  `crates/pathlamp-tui/src/window.rs` does not change. No new
  dependency; no contract change.
* **Points:** 5: the count in `pathlamp-text` and its property 2,
  `chopped_measure` on it with the per-stretch fallback and the work
  count 2, the profile line, the ASCII check, the turn and the
  timings 1.
* **Split roles:** no. The story changes how the height pass counts a
  chopped piece's width (`widest`, used only for the sideways reach),
  not the layout, the position map or what a cell shows, and it does
  not change sanitising (it only asks it). The guard is an oracle
  property against today's count, which the test writer and the
  implementer can share. The orchestrator checks that the property
  keeps today's loop as its oracle.
* **Model:** opus (grapheme seams; exactness rests on the boundary
  argument in design step 1).
* **Default taken 2026-12-15 (orchestrator, Andreas: "at your discretion"):** `pathlamp-text` is built optimised in debug builds (`[profile.dev.package.pathlamp-text] opt-level = 3`), as the adjustment recommends; to reverse if Andreas wants.
