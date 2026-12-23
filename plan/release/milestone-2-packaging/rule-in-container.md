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

- [ ] A rule in a quote, a list item and a quote in a list is no wider
      than the width, prefix included, at widths 4 to 100 and both
      ambiguous widths; a rule at the top level is unchanged.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.
