# The boundary property covers the units of the known library bug

As a maintainer
I want the grapheme boundary property to generate a prepended mark and
control characters
so that the known unicode-segmentation context bug cannot slip into
`grapheme_boundary_at_or_after` unseen.

## Refinement

* **Found 2026-12-15** by the opus review of the day's merges:
  `crates/pathlamp-text/tests/grapheme_boundary.rs` (about lines
  144-170) has no U+0600 and no `\n`, `\t`, `\x1b` among its units.
  Those are the inputs of the unicode-segmentation 1.13.3 bug that
  `joins` works around (chopped-turn-cost; the case
  `a_prepended_mark_does_not_join_a_control_after_it`). The review read
  `grapheme_boundary_at_or_after` as safe; the property would prove it.

## Acceptance criteria

- [ ] The property's units include U+0600 and the controls `\n`, `\t`,
      `\r`, `\x1b`, and the property passes (if it fails, the story
      stops and reports: a product bug).

## Execution notes

* **Crates:** pathlamp-text (tests).
* **Points:** 1.
* **Model:** sonnet.
