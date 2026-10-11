# Moving the column cursor

As a reader in the cursor mode
I want to move the cursor by characters and words, to the ends of the
line, and to a character I name
so that I reach the text I want in a few keys.

## Refinement

* Seven targets of `view.goto`, as `docs/command-signatures.md` says:
  `char`, `word`, `word_end` (`direction=next|prev`, `count`),
  `line_start`, `line_end`, and `find`, `till` (`value`, one
  character, and `direction`). With the column off they are error
  1002 `view.no_column`.
* They move over the units the view shows. `char` at the end of a
  line goes to the first unit of the next line that has one (and the
  other way at the start); `line_start` and `line_end` are those of
  the source line, over all its rows.
* A word is what `click-select` (tui 5) calls a word: a run of
  alphanumeric characters or `_`; a run of other characters that are
  not spaces is a word too, as in vi's `w`. `word` goes to the start
  of the next or previous word, over line ends; `word_end` to the
  last character of the current or next word.
* `find` moves onto the next (or previous) occurrence of the
  character on the cursor's source line, `till` to the unit before
  (or after) it; without one, nothing moves and nothing is reported.
  The character is compared with what is shown.
* Each sets the sticky column.
* No key is bound here.
* Split roles (layout's source mapping).

## Acceptance criteria

- [ ] `view.goto target=char` steps one unit, `count` units, in both
      directions, over a wide character in one step, over `**` and a
      link's hidden target in no step, and from a line's end to the
      next line's first unit.
- [ ] `target=word` and `word_end` on a line with words, punctuation,
      several spaces and wide characters stop where the rule above
      says, forwards and backwards, and across an empty line.
- [ ] `target=line_start` and `line_end` on a wrapped line go to the
      first and the last unit of the source line.
- [ ] `target=find value=x` and `till`, both directions, with one,
      several and no occurrence; with `count`.
- [ ] Every one of them with the column off is 1002 `view.no_column`,
      and the existing targets of `view.goto` are what they were.
- [ ] In a table cell and a code block with a gutter the cursor stays
      on text; at the document's first and last unit a motion does
      nothing.
- [ ] Property test: any sequence of the seven motions leaves the
      cursor on the start of a drawn unit, and `char next` then `char
      prev` returns to the unit it left, except at the document's
      ends.

## Execution notes

* **Crates:** codeless-tui (`view.rs` or a module beside it);
  codeless-text for the word rule; codeless-layout only through
  `column-cursor`'s iterator.
* **Commands:** view.goto (new targets).
* **Depends on:** column-cursor.
* **Model:** sonnet.
