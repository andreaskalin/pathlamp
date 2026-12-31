# Backslashes in inline HTML have their own places

As a reader who selects or searches in a paragraph with a comment in it
I want each character shown to belong to its place in the file
so that a copy is what I marked.

## Refinement

* **Found 2026-12-31** by the review of nul-is-no-white-space; older. In a markdown paragraph that holds
  `a<!--`, a line ending and ` \\zz-->`, every cell of the second row from its second column on belongs to one byte of the
  file, the second backslash or beside it. The text on the screen is right.
* The likely cause, not looked into: the layout's position map (`crates/pathlamp-layout/src/inline.rs`) takes a backslash
  before a punctuation character for an escape, which it is in text and not in HTML.

## Acceptance criteria

- [ ] The example maps cell by cell to the bytes it shows, over one line and over two, in a paragraph, a list and a quote.
- [ ] The property of the position map has HTML with backslashes and entities in it among its parts.
- [ ] What is selected with the mouse and with the keys there is copied as it is written.

## Execution notes

* **Crates:** pathlamp-layout.
* **Split roles** (P129: the source mapping). **Points:** 2. **Model:** sonnet.
