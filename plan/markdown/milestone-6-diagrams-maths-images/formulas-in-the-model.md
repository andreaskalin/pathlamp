# Formulas are known as formulas

As a reader of documents with formulas
I want pathlamp to tell a formula from a price
so that formulas can be drawn and ordinary text is left alone.

## Refinement

* Read: `$…$`, `$$…$$`, `` $`…`$ `` and a ` ```math ` block. `\(…\)` and
  `\[…\]` are not read, nor a `$$` with an empty line in it.
* comrak takes `$HOME/bin:$PATH` and `$A$B` for formulas. Our rule on top:
  the closing dollar sign is not followed by a letter or a digit, and the
  opening one does not follow one. What fails it stays ordinary text.
* A `$$…$$` or a fence alone in its paragraph is a `math` block;
  everything else is a `math` span. Both carry the TeX and the source
  range. Until they are drawn they look as they do today, dollar signs
  included, in a class of their own.
* Formulas in table cells, lists and quotes count. In code they do not.

## Adjusted (2026-12-27, against `117496f4`; comrak 1.4)

* **5 pts, was 3:** the rule cannot be a filter on what comrak found, see the
  first trap.
* **Contract** (in `docs/architecture.md`, the document model): the block kind
  `math(tex, fence?)`, the span kind `math` with `tex`, the classes
  `math.block` and `math.inline`. A `math` span is a container: its children are
  what is written, dollar signs included, as `text` and `break` leaves, so that
  it is laid out as text is. The spans of a `math` block are the same; one from a
  fence has its `fence` and is laid out as the code block it was.
* Within a formula nothing else is markdown: `$a_1 + b_1$` has no emphasis, as it
  has today. That is the one difference on the screen beside the class.

Traps:

* A formula that comrak found and our rule refuses has lost what was in it:
  `$HOME is *here*: $PATH` has emphasis and may hold a link or a true formula
  further on (`$A$B and $x$`). So the text must be read again without that dollar
  sign, by a stand-in or otherwise, and places must still be right.
* The time must stay in proportion to the text: a line of 100 kB of `$A$A$A…` must
  not be read again for each dollar sign.
* `\$` is a dollar sign, and `$` in a link's address, in an autolink, in a code
  span and in HTML is none of ours.
* Implicit links are found in text spans: `$src/main.rs$` is a formula.
* The formula of a table cell has no bar in it, but for `\|`.

## Acceptance criteria

- [x] `doc.parse` gives each form its kind, its TeX and its exact source
      range, also in a table cell, a heading, a list, a quote and emphasis, over
      two lines, and with CRLF.
- [x] `$5 and $10`, `$1,000`, `$HOME/bin:$PATH`, `$FOO and $BAR`,
      `echo $A$B` and `\$x$` hold no formula, and are what they are today: the
      same spans, emphasis and links in and round them included.
- [x] Property: prices and shell variables put at random into ordinary markdown
      give no formula and the document of today.
- [x] Property: true formulas put at random among those are all found, with
      their places.
- [x] A document with formulas has the rows it had, but for markdown within a
      formula; the classes are in both themes. `=`, links, search, the outline and
      copying are as before.
- [x] A text of 1 MB of dollar signs in any order is parsed in time that grows with
      the text (a test that compares times measured in turns).

## Execution notes

* **Crates:** pathlamp-model, pathlamp-markdown, pathlamp-layout,
  pathlamp-theme.
* **Depends on:** nothing. After it, markdown-source-colours has two classes more.
* **Commands:** `doc.parse`, `doc.blocks` (a new kind).
* **Split roles** (P100).
* **Model:** opus.

## As built

* The rule is in `docs/architecture.md` ("Which dollar signs are a formula's"). The text is
  parsed again with an image in the place of each formula; a net reads a paragraph as
  text where that would lose any of it.
* A table row that starts with `[^` or with a fence's marks holds no formula with a
  bracket or a backtick. `H$_2$O` and `2$\times$3` hold none; `$5 - 6$` does.
* The fuzzing found two faults that are older than this story: parser-panic-ends-nothing and
  code-spans-after-an-open-one, in release 5 and release 6.

**Verified** 2026-12-27 by the orchestrator: the diff read; `xtask red` 21 of 21; two opus
reviews found seven ways of losing text, a table row whose time was quadratic and a net that
caught too much, all mended; more than 170 million random texts; the full `ci` at
`45e1eaa7`, 12,231 tests.
