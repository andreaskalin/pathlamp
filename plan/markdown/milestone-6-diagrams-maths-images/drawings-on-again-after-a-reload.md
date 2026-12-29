# Drawings turned on again after a reload give the same rows

As a reader who turns drawings off and on
I want to stand at the same rows as if I had not
so that what I read stays where it was.

## Refinement

* Found 2026-12-29 by the implementer of search-in-a-selection-below-a-definition, with 1,221 of 5,000 cases of `a_definition_right_above_a_formula_changes_nothing_that_is_seen`
  (`pictured_paragraph_twins`), which has 24 in the suite. No search and no selection is in it.
* The steps: `j`, `view.draw` off, a reload that adds a paragraph, `view.draw` on. In a paragraph that begins with a formula, the viewer with `[a]: b` right above the formula has its rows one off from the one without.
* To find out first: which of the two is right, and whether the rows on the screen are wrong or only where it stands.

## Acceptance criteria

- [x] The steps give the same rows with and without a definition above the formula, and the place read stays on the screen where it was.
- [x] The property holds with 5,000 cases, and the case found is a test by name.

## Execution notes

* **Crates:** pathlamp-tui; perhaps pathlamp-core.
* **Depends on:** search-in-a-selection-below-a-definition.
* **Commands:** none new.
* **Points:** 1.
* **One implementer**, test-first (P129).
* **Model:** sonnet: a fault with its steps.

## As built

* Which drawing the cursor stands on is asked of the first character its row draws, not of the source where the row begins, which can be a definition that is drawn nowhere.

**Verified** 2026-12-29 by the orchestrator: the diff read; reviewed by a fresh agent; `red` proven (a963392eb); 5,000 cases by the implementer; the shared `ci --affected`, 14,324 passed.
