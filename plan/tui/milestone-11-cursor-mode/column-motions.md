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

As built:

* The motions are in `codeless-tui`, `column_motion.rs`: a walk over
  the places of `column-cursor`, along a layout line and then to the
  nearest line that has a place. Only the layout lines crossed are
  read; `codeless-layout` did not change.
* What a place shows is the first character of what the line draws at
  its column, read from the line's runs: `find`, `till` and the word
  rule compare with that, so an entity is the character it is drawn
  as, and a combining sequence is found by its base character.
* The word rule is in `codeless-tui`, not `codeless-text`:
  `selection::is_word_char`, taken out of the double click's
  `word_at`, which is what it was. Alphanumeric (a wide CJK character
  too) or `_` is a word character; a run of other characters that are
  not spaces is a word; spaces separate.
* Two places next to one another are of one word when they are of one
  kind and nothing lies between: on one layout line no column (the
  cells of a table are apart), on two no white space in the source (a
  word too long for a row is one word, two words wrapped at their
  space are two).
* `word` and `word_end` do not stop on a line with no place. `word
  next` at or inside the last word does nothing, and `word prev` at
  the first; `word prev` from inside a word is its start; `word_end
  next` on a word's last character is the next word's end; `word_end
  prev` is the end of the word before.
* A count beyond the end goes as far as there is for `char`, `word`
  and `word_end`. `find` and `till` take the `count`th occurrence
  after (before) the cursor's own place and do nothing with fewer;
  the comparison is exact, and a space can be found. `till` onto the
  neighbour does not move.
* `count` is what it is for `block` and `heading`: 0 moves nothing, a
  negative count goes the other way.
* From a line with no place `char`, `word` and `word_end` go on to
  the nearest line that has one and apply their rule from its edge;
  `line_start`, `line_end`, `find` and `till` stay, without an error.
* A motion that goes nowhere leaves the cursor's kept offset, and so
  the sticky column, as it was. One that lands scrolls the viewport
  only as far as the scroll margin needs (`reveal_cursor`).
* Parameters: a missing `direction` is -32602 `view.no_direction`, as
  for `block`; `value` for `find` and `till` that is missing, empty
  or longer than one character is -32602 `view.bad_character`, and a
  digit may come as a number (a command string makes `value=1` one).
  They are checked before the column cursor is, so with the column
  off a missing `direction` is `view.no_direction`, not 1002.
* `value` is a number or a text now. A text for `line` or `percent`
  is -32602 `view.bad_value`, where it was `rpc.invalid_params` (the
  same code); a typed `count` still replaces it.
* The result is `view.goto`'s `{ top, line }`, nothing added.
* A selection's free end is not moved by these motions; that is
  `cursor-select`.
* Limit: in a table whose cells wrap, the places of a row are walked
  in drawn order (cell by cell along each layout line), which is not
  source order.

## Acceptance criteria

- [x] `view.goto target=char` steps one unit, `count` units, in both
      directions, over a wide character in one step, over `**` and a
      link's hidden target in no step, and from a line's end to the
      next line's first unit.
- [x] `target=word` and `word_end` on a line with words, punctuation,
      several spaces and wide characters stop where the rule above
      says, forwards and backwards, and across an empty line.
- [x] `target=line_start` and `line_end` on a wrapped line go to the
      first and the last unit of the source line.
- [x] `target=find value=x` and `till`, both directions, with one,
      several and no occurrence; with `count`.
- [x] Every one of them with the column off is 1002 `view.no_column`,
      and the existing targets of `view.goto` are what they were.
- [x] In a table cell and a code block with a gutter the cursor stays
      on text; at the document's first and last unit a motion does
      nothing.
- [x] Property test: any sequence of the seven motions leaves the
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
