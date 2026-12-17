# A tab after a prepended mark is laid out as wide as it is drawn

As a reader of a line with a prepended mark before a tab
I want the cursor, highlights and wrapping to sit where the text is drawn
so that nothing on that line is one cell off.

## Refinement

* **Found 2026-12-17** by chopped-measure-prepend-tab's implementer:
  `shown` in `crates/pathlamp-layout/src/builder.rs` gives a tab after
  a prepended mark (U+0600 and the other Prepend characters) its full
  width, but in the row drawn the tab's first space joins the mark, so
  the row as `width_of` measures it is one cell narrower. The builder's
  items and columns then run ahead of the row drawn.
  `chopped_measure` (heights.rs) now follows the row (its `ahead`
  counter); the builder does not.
* **One width rule:** the row as `pathlamp_text::width_of` measures it
  is the truth everywhere in the code (decided by the orchestrator,
  2026-12-17; what real terminals draw for Prepend is not uniform, and
  the code must at least agree with itself).
* The property `a_grapheme_is_shown_as_the_join_measures_it` pins a tab
  at full width in its model (`joined`), and the chopped oracle is
  built from `shown`: both change with this story, and
  `chopped_measure`'s `ahead` may then go away.

## Acceptance criteria

- [ ] A property: for any line, the sum of the builder's item widths on
      a row equals `width_of` of the row's text (red first, on a
      prepended mark before a tab).
- [ ] The chopped and wrapped paths agree on the line's width.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet (writer), sonnet (implementer).
