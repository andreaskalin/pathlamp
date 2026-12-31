# Code after backticks that are never closed is still code

As a reader of text that an agent wrote
I want every code span to be shown as code
so that one stray pair of backticks does not spoil the rest of the paragraph.

## Refinement

* Found on 2026-12-27 by the tests of formulas-in-the-model; older, 0.2.0 has it.
  ``` ``x then `a` and `b` and `c` ``` shows only `a` as code: `b` and `c` are
  text, with their backticks. CommonMark has all three as code, and so has
  GitHub.
* The parser, comrak 1.4: it searches the paragraph once for closing backticks and
  remembers one place for each length (`scan_to_closing_backtick`,
  `scanned_for_backticks`); after a search that failed, the place known for one
  backtick is the first, and past that there is none.
* **First question of the story:** whether a later comrak has it mended; else a
  way round it on our side that stays linear. A report to comrak is written under
  Andreas's name, so he decides about that.
* **Answered 2026-12-27:** comrak mended it on its main branch, version 1.5.0, not released yet (1.4.0 is the newest on crates.io): once a search has
  failed, later ones no longer overwrite the places it found. By reading, not tried. No report is needed. **Waits for comrak 1.5.0** on crates.io; then the story
  is the update, these tests, and a look at what else 1.5.0 changes. A way round it here would be thrown away again.

## Acceptance criteria

- [ ] The example gives three code spans, with their places; the same in a table
      cell, a list and over two lines.
- [ ] Property: for random runs of backticks and words, the code spans are those of a
      plain model of CommonMark's rule.
- [ ] A line of 1 MB of backtick runs of all lengths is parsed in time that grows with
      the text.

## Execution notes

* **Crates:** pathlamp-markdown.
* **Split roles** (P100). **Points:** 3. **Model:** opus.
