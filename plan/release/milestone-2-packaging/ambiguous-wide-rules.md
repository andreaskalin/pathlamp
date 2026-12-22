# Rules and frames fit with ambiguous characters taken as wide

As a reader whose terminal draws ambiguous characters two cells wide
I want heading rules and code block frames to stay within the width
so that no line wraps or is cut off.

## Refinement

* **Found 2026-12-22** by table-wide-divider, which fixed the same fault in
  a table's divider (`fill` in `crates/pathlamp-layout/src/table.rs`).
* With `AmbiguousWidth::Wide` and the Unicode or Basic glyphs, `─`, `┌`,
  `┐`, `└`, `┘` and `│` are 2 cells each, but:
  * the heading rule (`lay_out_rule` in `heading.rs`) pushes up to
    `RULE_WIDTH` dashes, at most the width in count, not in cells;
  * the frame round a code block (`code.rs`) builds its borders and sides
    as one glyph per cell.
* No option sets `AmbiguousWidth::Wide` today, so no reader sees it yet.

## Acceptance criteria

- [x] A property: with ambiguous characters wide, no heading rule and no
      line of a framed code block (numbered or not, also at an odd width)
      is wider than the width, and every line of a frame is as wide as the
      others.
- [x] Narrow ambiguous width and the Ascii glyphs give what they gave
      before.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100). Reuse table.rs's
  `fill` (move it where both can use it).
* **Points:** 2. **Model:** sonnet.

## Test writer's notes (2026-12-22)

Tests in `crates/pathlamp-layout/tests/ambiguous_wide_rules.rs`, all with
`AmbiguousWidth::Wide`, widths by `line_width` with the same options:

* `a_rule_is_not_wider_than_the_width_with_ambiguous_wide` (property,
  widths 2..=100, Unicode and Basic, `---`/`***`/`___` and a heading
  followed by a rule). Width 1 is left out: one wide glyph cannot fit.
* `a_code_frame_fits_and_is_even_with_ambiguous_wide` (property, widths
  1..=40, numbered or not, label or not, code of `a-d`, space and a wide
  CJK char). Every line is within the width unless its `code.block` runs
  hold a single grapheme (the `code_wrap_width` exception); all lines
  that are not that exception are equally wide, checked from width 6
  (MIN_FRAME) up, since narrower blocks are not framed.
* `a_thematic_break_at_an_odd_width_fits_with_ambiguous_wide` (`---` at 7).
* `a_one_line_block_at_an_odd_width_is_framed_evenly_with_ambiguous_wide`
  (frame at 7: three lines, each at most 7, all equal).
* Guard `narrow_ambiguous_width_and_ascii_glyphs_draw_what_they_drew`:
  pins today's exact lines as text (Unicode and Ascii frame at width 8,
  a rule at 7 in both). Passes now; chosen over a computed comparison
  because a literal cannot move together with the code.

Red: the four wide tests fail on current code (frame `┌────┐` is 12 wide
at width 6; the rule `─────` is 10 wide at 7). Delete any generated
`*.proptest-regressions` file for the new test before committing.

## As built (2026-12-22)

* `fill` moved from `table.rs` to `builder.rs` (`pub(crate)`), and the
  table, the heading rule and the code frame all use it.
* The rule is `RULE_WIDTH` cells, or the width if smaller, filled by
  cells: with wide `─` that is two glyphs and a space at width 5 or more.
* The code frame measures its side borders and corners. A body row is
  two borders, two spaces and the code's room, so the room is the width
  less that; a top or bottom border is filled by cells to the width, with
  a space for a cell left over (odd widths). The gutter's and the
  scrolled frame's minimum widths follow the measured room, and
  `frozen_width` counts the measured left border.
* Decision: a frame whose wide Unicode borders would leave the code under
  two columns (below width 8) is drawn with the Ascii glyphs instead, so
  it still fits, is even and is framed from width 6 as before. The test
  writer's property needs this: at width 6 or 7 two-cell borders leave no
  room for a one-cell character.
* Narrow ambiguous width and the Ascii glyphs draw as before (the guard
  test). No `.proptest-regressions` file was kept.
