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

- [x] 100 kB of such rows take less than 100 MB more than an ordinary file, at widths 20, 80 and 200, in `render` and in the
      viewer.
- [x] The rows, their styles, the position map, copying and search are as before.

## Execution notes

* **Crates:** pathlamp-layout, perhaps pathlamp-tui.
* **Depends on:** deep-line-costs-little.
* **Split roles** (P100). **Points:** 3. **Model:** opus.

## As built (2026-12-31)

* A row's runs are a type of their own (`Runs`): a list shared with the other rows of its block, of what the containers draw before it, and the row's own. It is read as one list. All before a row is one unit of the position map.
* **Measured** (bytes of the layout, 100 kB, width 80): a list of 48 levels 31 MB, 16 quotes 28, quotes and items in turns 30, by calculation 290, 153 and 295 before. Blank lines of a fence and of a comment in such a list were worse than the story said, and take about what they take outside it. Ordinary documents: 2.6 MB of markdown 67 MB (72 before), 4.4 MB of source 68 MB (101 before), in the same time.
* `red` proven for 0db9080c0 and 7d76dc1c5. Split roles.
* **Verified:** a fresh review found no fault: 68,000 random documents (7.5 million rows) laid out as before, every cell and byte of the map; 500 random sessions of the old and the new viewer, 6,999 steps alike in text, cursor, selection and what was copied.
* **Not covered by the review:** rows with ANSI styles, the record view, `pathlamp render` as a program (its tests pass).
