# TeX has its colours

As a reader of formulas that are shown as TeX
I want their commands, braces and numbers in colours
so that I can read them where no picture is shown.

## Refinement

* Split from mathematics on 2026-12-27. Andreas's wish (2026-12-26): TeX that is not drawn has
  LaTeX's syntax colours (P120).
* Useful alone: over mosh, in tmux, and in the source view (`=`), whatever becomes of pictures.
* In a `math` fence, a `$$…$$`, a `$…$` and a `` $`…`$ ``, by the highlighter there is: its
  syntaxes have LaTeX. No new dependency and no command.
* **Contract** (the orchestrator, before the tests), `docs/architecture.md`, the document
  model: "The TeX of a formula that is shown as source has the token classes of LaTeX, by the
  document's highlighting job, over `math.block` and `math.inline`, which its marks keep."

Traps:

* `units` in the core's `highlight.rs` takes `BlockKind::Code` with a language only. A `math`
  fence stopped being `Code` with formulas-in-the-model, so it has no colours at all today.
* `resolve_language` knows `latex` and `tex`, not `math`. Do not add `math` to the list: a
  ` ```math ` fence is no code block any more. Give the unit its language.
* The LaTeX syntax begins outside mathematics, where `x^2` may be plain text. **Not tried**:
  look first at what it gives for TeX without its dollar signs; the text may have to be
  given to it within them, and the places moved back.
* A `Unit` is made of whole lines, and a formula within a line is a piece of one. In a quote or
  a list a formula over several lines has the container's prefix in between.
* The two highlighting paths of the viewer's `tokens.rs`, rendered and as written
  (`written_pieces` gives the classes there), go by place in the file: one job serves both.
* A drawn diagram's code is not painted; a formula that will be drawn is to be treated so
  too (`is_drawn`), later.

## Acceptance criteria

- [x] The TeX of a `math` fence, a `$$…$$` block, and a `$…$` in a paragraph, a list, a heading and
      a table cell has the token classes that a ` ```latex ` fence gives the same formula
      between dollar signs. The marks keep `math.block` and `math.inline`.
- [x] The same in the source view.
- [x] A formula over two lines in a quote: the `>` between them has no colour of TeX.
- [x] A document of 2 000 formulas has one highlighting job, and the first screen has its colours
      no later than the same text with code fences (a budget test).
- [x] Prices and shell variables have none of these colours.
- [x] A search match, the selection and the cursor look over them as over other code.
- [x] With no colours in the terminal nothing is painted; the rows are the same with and without.

## Execution notes

* **Crates:** pathlamp-core (`highlight.rs`), pathlamp-tui (`tokens.rs`).
* **Depends on:** formulas-in-the-model.
* **Commands:** none new.
* **Points:** 3.
* **Split roles** (P100).
* **Model:** opus.

## As built

* Each formula is a unit of the document's highlighting job, begun afresh. The highlighter gets the formula's own
  opening sign before the TeX, `$` or `$$`, since LaTeX's syntax reads TeX as text without it; places are moved
  back past the sign and the backslash of a `\|`.
* Neighbouring formulas share an event: at most 100 of them, 500 lines and 4 kB of TeX.
* `Colours` in the viewer's `tokens.rs` paints every run while it is drawn, in both views; the painting after the
  whole screen (`tokens::paint`) is gone. A token in a link keeps the underline.
* A theme's `math.inline` no longer colours the numbers and operators of a formula.
* Left: `pathlamp render` gave formulas none of these colours (found by the demo after the
  merge, mended by tex-colours-in-render), and one fence of code with lines of 19 kB still holds a turn for 270 to 680 ms and gets no colours, as
  before (code-with-long-lines-coloured in release 5).

**Verified** 2026-12-27 by the orchestrator: the diffs read; `red` 7 of 7 (two of them by the new check of
red-builds-what-it-runs); an opus review, 200 random walks and 86,000 frames against `main` without a cell that
differs where no formula is, "merge", whose one finding (long formulas came late and held the loop) is mended; the
full `ci` at `85223e98`.
