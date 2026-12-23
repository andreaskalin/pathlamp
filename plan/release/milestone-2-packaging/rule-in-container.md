# A rule in a quote or a list fits what the container leaves

As a reader on a narrow screen or pane
I want a rule inside a quote to stop at the edge
so that it is not cut off.

## Refinement

* **Found 2026-12-23** by the opus review of 2026-12-22's merges; older, and
  with default options.
* `lay_out_rule` in `crates/pathlamp-layout/src/heading.rs` fills up to
  `b.width()` without taking off the containers' prefix
  (`context_width`, as tables do). `> ---` gives a row of 7 cells at width
  6, and of 6 at width 4. ambiguous-wide-rules tested rules at the top
  level only.

## Acceptance criteria

- [x] A rule in a quote, a list item and a quote in a list is no wider
      than the width, prefix included, at widths 4 to 100 and both
      ambiguous widths, where the container leaves room; where it leaves
      none it is one glyph, as other blocks are one character a line. A
      rule at the top level is unchanged.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.

## Test writer's notes (2026-12-23)

Tests in `crates/pathlamp-layout/tests/rule_in_container.rs`: every width
from 4 to 100 (exhaustive, no property test), both ambiguous widths, the
Unicode and Ascii glyphs, measured by `line_width`.

* Five `a_rule_in_..._stops_at_the_width` tests (quote and alert, bullet
  item, numbered item, quote in a list, nested quotes). Where the prefix
  leaves room, the rule is exactly `min(5, room)` cells, as at the top
  level with the width: as many glyphs as fit, a space for a cell left
  over (so a room of one cell with a two-cell `─` is a space).
* `a_rule_with_no_room_left_is_one_glyph`: where the prefix is as wide as
  the width or wider, the rule is one glyph past the edge. A paragraph, a
  heading and a code block there draw one character a line rather than
  nothing. The criterion's "no wider than the width" cannot hold there.
* Guard `a_rule_at_the_top_level_is_unchanged`, widths 1 to 100.
* A heading has no underline (it keeps its `#` marker), so there is no
  second place with this fault in `heading.rs`.

As built (2026-12-23): `lay_out_rule` takes `context_width` off the
width, as tables do, and draws one glyph where a container leaves no
room. At the top level nothing changes, width 0 included (an empty
rule). No snapshot changed, and the `map_compact` oracle was left as it
is.

**Verified (orchestrator, 2026-12-23):** `xtask red` 1 of 1, `xtask ci
--affected` passed. The `map_compact` oracle had the old rule and would have
failed in a random case; brought up to date, with a fixed test.
