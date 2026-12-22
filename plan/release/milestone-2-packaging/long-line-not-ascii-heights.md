# The end of a long line that is not ASCII is reached quickly

As a reader of a file with one very long line
I want the end of it as fast in any language as in English
so that `end`, `G` and a reload there do not stop the viewer.

## Refinement

* **Found 2026-12-19** by goto-bottom-long-last-line. `heights_pieces`
  (`crates/pathlamp-layout/src/pieces.rs`) counts the rows of printable
  ASCII, but lays out every other wrapped piece to measure it.
* A line of 16 MiB that is not ASCII, release build, rough figures: `end`
  2.7 s (3.1 before that story), `G` 1.5 to 2.9 s, a reload with the cursor
  at the end 2.9 s (0.08 s before that story, when the cursor was at the
  line's start; 1.6 s after `G`). ASCII: 12 ms.

## Acceptance criteria

- [x] `end`, `G` and a reload at the end of such a line stay within the
      bounds of `long_line_budget.rs`, debug and release, in budget tests.
- [x] The measured heights equal the laid out ones (property test over
      wide characters, combining marks and tabs).

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-22)

* Budget tests in `crates/pathlamp-tui/tests/long_line_budget.rs`, on a 16 MiB
  line with wide characters, combining marks and tabs (same `BUDGET`: 4000 ms
  debug, 400 ms release):
  `a_line_of_16_mib_with_text_that_is_not_ascii_goes_to_its_end_within_the_budget`
  (`view.goto line`), `..._goes_to_the_bottom_within_the_budget`
  (`view.goto bottom`), `..._reloads_at_its_end_within_the_budget` (goes to
  the end unmeasured, then `doc.reload` is timed).
* Measured now, all red: `end` 7884 ms debug / 1493 ms release; `G` 7962 /
  1489 ms; reload at the end 8084 / 1549 ms. (Story figures were 2.7 s, 1.5 to
  2.9 s, 2.9 s in release; this machine gives about 1.5 s.)
* Property in `crates/pathlamp-layout/tests/heights.rs`:
  `a_long_line_that_is_not_ascii_measures_as_laid_out` (wrapped text line of
  wide, combining, tab and ASCII atoms, any width, random piece range,
  `measure_laid_out` vs `heights_pieces`). It passes on current code: it is
  the guard for the speed-up. Its lines are at most a few tens of KiB, so
  they may be a single piece; the implementer may add a smaller-piece case.

## As built (2026-12-22)

* **The cause.** Every turn that goes to the end measures all 1024 pieces
  of the 16 MiB line. `heights_pieces` laid out each piece that was not
  printable ASCII with the block builder and threw the lines away: an
  `Item` with its own string for every grapheme, runs, units, and then
  every row's text segmented again to measure it. With the scratch
  timings (reverted) that was 1.67 s in release for the height pass
  alone, against 137 ms to segment the whole line once.
* **The approach: count the rows, lay out nothing.**
  `wrapped_measure` (`crates/pathlamp-layout/src/heights.rs`) collects
  each grapheme as the builder does (`collect`, the part of
  `Builder::push_item` that it now calls too) and places it in rows by
  the hard wrap's rules (`HardRows` in `wrap.rs`, beside
  `hard_wrap_items`, with `measure_after_run` shared by both), keeping
  only the row count, the first row with text and the widest row. A run
  of printable ASCII fills a row at a time.
* **Fewer graphemes segmented.** `line_units` (new, in
  `crates/pathlamp-text/src/width.rs`) walks a line's graphemes and gives
  runs of printable ASCII whole. Between two characters whose grapheme
  break property is Other (ASCII, Latin, Greek, Cyrillic, punctuation,
  kana, ideographs, most emoji; `other`, checked for every character it
  holds by a unit test) or beside a tab there is always a boundary, so
  only the text between such boundaries is segmented. It is in the text
  crate, which is optimised in debug builds too (sideways-reach-cost).
  A grapheme that follows one shown as itself does not join it, so it is
  measured alone without asking the builder's join rule.
* **A tab after a mark.** The builder measured the join of a tab's
  spaces with the grapheme before whenever that was not ASCII (`e` and a
  combining mark before a tab, in every 64 bytes of the test line). Now a
  tab whose first space does not join the grapheme before takes the quick
  path (`shown` in `builder.rs`); the result is the same, the join no
  longer allocated and measured.
* **Exactness.** New tests: `a_wrapped_line_measures_as_laid_out` (512
  cases of lines of ASCII, wide characters, combining marks alone and
  after a letter, tabs, ambiguous characters, flags, joined emoji, a
  prepended mark, controls and bidi characters, widths 1 to 24, tab
  widths 0 to 8, ambiguous narrow and wide, against the builder's layout;
  run once with 30 000 cases), rows starting with combining marks and
  tabs wider than a row; in `pieces.rs`, lines of several pieces cut
  beside a combining mark, a wide character, a tab, an ambiguous
  character and a flag, and a property over long lines of many pieces;
  `a_line_walks_as_its_graphemes` for `line_units` (2048 cases over every
  kind of character the segmentation rules treat apart; run once with
  50 000).
* **Times**, 16 MiB line that is not ASCII, 100x30, three runs each on a
  quiet machine (the writer's figures were taken with other work on it):

  | Turn | Debug before | Debug after | Release before | Release after |
  |---|---|---|---|---|
  | `end` (`view.goto line`) | 7884 | 246-255 | 1493 | 79-81 |
  | `G` (`view.goto bottom`) | 7962 | 239-245 | 1489 | 79-80 |
  | reload at the end | 8084 | 358-366 | 1549 | 112-114 |

  With the machine loaded (load average 10 to 27) the same turns took
  614 to 748 ms in debug and 159 to 257 ms in release. The height pass
  alone is now about 110 to 140 ms in release, of which 48 ms is
  `line_units`; the rest is a call and a row placement per grapheme.
