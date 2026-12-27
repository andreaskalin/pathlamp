# The first line of a file is copied without its byte order mark

As a reader of files that a Windows program wrote
I want a copied line to be the text I see
so that an unseen character does not break what I paste it into.

## Refinement

* **Found 2026-12-27** by the tests of code-behind-a-byte-order-mark; older. `sel.yank target=line` and a selection by lines copy the mark
  (U+FEFF) with the first line of the file, in both views and for any kind of file; so does a selection by characters from the top border
  of a rendered block of code.
* **Settled 2026-12-27,** as vim, which takes the mark for a property of the file and not for text: the text of a selection leaves out a mark at the
  very start of the file, wherever that text goes (`sel.get`, `sel.yank`, a send to a pane). A U+FEFF elsewhere is text and stays. The offsets of the
  range and `doc.text` do not change: they are about the file.

## Acceptance criteria

- [x] The first line, all lines and a selection by characters from the start are copied without the mark, in both views.
- [x] A U+FEFF that is not at the start of the file is copied.
- [x] A file that has the mark and nothing else says that there is nothing to copy, as an empty file does.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. **Split roles** (P100). After code-behind-a-byte-order-mark.
* **Points:** 1. **Model:** opus writes the tests, sonnet implements.

**Verified 2026-12-27:** 1 red commit proven (12 tests). The line of a file of nothing but the mark is copied as an empty text, as an empty file's is; a selection of the mark alone is `sel.none`. Full `ci` of the five joined (dff70d5a): passed, 13,034 tests.
