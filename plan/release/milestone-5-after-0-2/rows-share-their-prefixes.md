# Rows behind many bars and indents cost little

As a reader of files that others wrote
I want many short rows in a deep block to take little memory
so that a small file cannot fill it.

## Refinement

* Found on 2026-12-27 by the review of deep-line-costs-little; older. Each laid-out row holds all that its containers
  draw before it, a run for each. A list of 48 levels by two columns and then lines of `b\` take 399 MB in
  `pathlamp render` for 100 kB at a width of 80, and 1.15 GB for 300 kB: some 4 kB for each byte. Within 16 quotes it is
  221 MB for 100 kB. It grows with the text, not faster.
* The rows of a block have the same prefixes but for its first (the lead). A way: neighbouring runs of one class
  become one, so a row has one run of indent and not 48; or the rows of a block share them.
* `render` could also print a part of the document before it lays out the next, which it does for top-level blocks
  (`layout_in_parts`): one deep list is one block.

## Acceptance criteria

- [ ] 100 kB of such rows take less than 100 MB more than an ordinary file, at widths 20, 80 and 200, in `render` and in the
      viewer.
- [ ] The rows, their styles, the position map, copying and search are as before.

## Execution notes

* **Crates:** pathlamp-layout, perhaps pathlamp-tui.
* **Depends on:** deep-line-costs-little.
* **Split roles** (P100). **Points:** 3. **Model:** opus.
