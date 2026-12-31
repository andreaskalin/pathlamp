# An emoji the terminal draws at another width does not shift the row

As a reader in Apple's Terminal
I want a row to stay in its columns after an emoji
so that a table is still a table.

## Refinement

* **Seen 2026-12-25** in Apple's Terminal on macOS 15.8.3 with the published 0.1.0 (a
  screenshot from GitHub's Mac): a table row whose first cell is a woman, a joiner and a
  laptop (U+1F469 U+200D U+1F4BB) has its other columns some cells to the left of the
  header's. Rows with a single emoji, and with Chinese characters, are right. A warning sign
  with U+FE0F is drawn over the blank after it.
* Terminals disagree about the width of joined emoji, U+FE0F and flags
  (`docs/research/terminal-compatibility.md`, section 8). A frame writes a run of text with
  one cursor move at its start, so a width the terminal counts otherwise moves the rest.
* Direction: after a cluster whose width is disputed, `Frame::put` moves the cursor to the
  cell where the next one belongs; the cells after it are then right in every terminal, and
  at most the emoji itself looks odd. Nothing is asked of the terminal. Other text is written
  as before: a move costs bytes.

## Acceptance criteria

- [ ] A frame with a joined emoji, a flag, a character with U+FE0F and a family of four in a
      row has the cursor placed after each; a row without them is written as before (bytes).
- [ ] In a terminal emulator of the tests that counts the parts of a joined emoji one by one,
      the text after it is in its column.
- [ ] A screenshot from Apple's Terminal shows the table straight.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-text (which clusters are disputed). **Split roles**
  (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
