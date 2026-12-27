# TeX has its colours in `render` too

As somebody who prints a markdown file with `pathlamp render --color`
I want the TeX in it to have the colours it has in the viewer
so that both show the same.

## Refinement

* Found on 2026-12-27 by the demo of tex-colours, after its merge: the viewer paints the tokens of a formula,
  `render` does not. `apply_tokens` in pathlamp-layout gives token classes to runs of the class `code.block` only,
  and a formula has `math.inline` or `math.block`. The highlighting job gives `render` the tokens already.
* The contract of tex-colours holds: over `math.block` and `math.inline`, which the marks keep. A formula in a
  link keeps the link and its underline; in a heading a token has the plain token class, as in the viewer.

## Acceptance criteria

- [x] `pathlamp render --color` of a `$…$` in a paragraph, a heading, a link, a list and a table cell, of a
      `$$…$$` and of a `math` fence gives each piece the style the viewer gives it (a test that compares the two).
- [x] The marks have `math.block` and `math.inline`; prices and shell variables have no token classes.
- [x] Without formulas, and without colour, the output of `render` is as before, to the byte.

## Execution notes

* **Crates:** pathlamp-layout (`tokens.rs`); tests in the binary.
* **Depends on:** tex-colours.
* **Points:** 1. **Split roles** (P100). **Model:** opus for the tests, sonnet for the rest.

## As built

`apply_tokens` gives token classes to runs of `code.block`, `math.block`, `math.inline` and the marks that end in
`.math.inline` (`takes_tokens` in `tokens.rs`), so a formula in a link keeps the link.

**Verified** 2026-12-27 by the orchestrator: the diff read (no review of its own); `red` 2 of 2; full `ci` together with
deep-line-costs-little, 12,671 tests passed; tried with the release binary.
