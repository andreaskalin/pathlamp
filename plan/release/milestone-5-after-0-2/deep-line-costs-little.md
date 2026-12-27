# A line of very many quote and list marks costs little and loses nothing

As a reader of files that others wrote
I want a file with an absurdly nested line to open like any other
so that a small file cannot fill my memory.

## Refinement

* Found on 2026-12-27 while two mends for the patch 0.2.1 were measured. On `main`
  (comrak 1.4) 100 kB of `> - ` repeated on one line takes 1,010 MB in `pathlamp
  render`, 20 kB 216 MB: some 10 kB for each byte, whatever the width. A line of only
  `>` or `> ` is no trouble there. In 0.2.0 both are, and time grows with the square.
* Text that is nested more than 100 blocks deep is lost today (`MAX_DEPTH`).
* **The patch has the answer** (branch `patch-021-markdown`, into 0.2.1): at most 16 marks of
  containers on a line; what is after them is text, shown as it is written, with its places. Real
  files have at most 6 (1,883 looked at, 11 in the parser's own tests). The rule is at the head of
  its test file `nesting_limit.rs`. Bring the rule, its tests and its mend over by hand.
* Below about 34 columns a line 16 deep has one character to a row: 300 kB took 1.6 GB at a
  width of 30 in the patch. A room of some columns at least for text that is that deep, in the
  layout, belongs to this story.

## Acceptance criteria

- [ ] The rule and its tests of the patch hold on `main`: time and memory in proportion to the text
      for all its mixtures, no text lost, right places, ordinary documents unchanged.
- [ ] `pathlamp render` of 100 kB of `> - `, and of the other mixtures, takes less than 100 MB more than
      an ordinary file of that size, at widths 20, 30 and 80.
- [ ] The formulas of a line at the limit and past it are as the rule for formulas says.

## Execution notes

* **Crates:** pathlamp-markdown, pathlamp-layout.
* **Depends on:** the patch, formulas-in-the-model and parser-panic-ends-nothing, which change the
  same module.
* **Split roles** (P100). **Points:** 3. **Model:** opus.
