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

- [ ] The TeX of a `math` fence, a `$$…$$` block, and a `$…$` in a paragraph, a list, a heading and
      a table cell has the token classes that a ` ```latex ` fence gives the same formula
      between dollar signs. The marks keep `math.block` and `math.inline`.
- [ ] The same in the source view.
- [ ] A formula over two lines in a quote: the `>` between them has no colour of TeX.
- [ ] A document of 2 000 formulas has one highlighting job, and the first screen has its colours
      no later than the same text with code fences (a budget test).
- [ ] Prices and shell variables have none of these colours.
- [ ] A search match, the selection and the cursor look over them as over other code.
- [ ] With no colours in the terminal nothing is painted; the rows are the same with and without.

## Execution notes

* **Crates:** pathlamp-core (`highlight.rs`), pathlamp-tui (`tokens.rs`).
* **Depends on:** formulas-in-the-model.
* **Commands:** none new.
* **Points:** 3.
* **Split roles** (P100).
* **Model:** opus.
