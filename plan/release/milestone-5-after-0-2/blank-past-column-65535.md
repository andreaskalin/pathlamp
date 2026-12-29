# A row scrolled past column 65,535 shows its text

As a reader of a very long line in a code block
I want to scroll sideways as far as it goes
so that its end is not blank.

## Refinement

* **Found 2026-12-24** by the test writer of marks-of-a-chopped-long-line; older. With
  wrapping off, a row that is not cut in pieces (a code block in markdown) is drawn
  blank when scrolled past column 65,535, while matches are still painted reversed on
  the empty cells. Likely a `u16`: the place is not found yet.
* A plain file's long line is in pieces of 16 KiB and does not reach that column.

## Acceptance criteria

- [x] A code block with one line of 1 MB, wrapping off, shows the right text at column
      65,535, just after it, in the middle and at the end; marks are on their text.
- [x] A table wider than that, with a frozen column, as well.

## Execution notes

* **Crates:** pathlamp-tui. One implementer, test-first, and a fresh reviewer (P129: drawing, none of the risky parts). After marks-of-a-chopped-long-line.
* **Points:** 2. **Model:** sonnet.

## Verified

Merged 2026-12-29 (732364e9d). Mended already by 990847c1 (2026-12-26, a line scrolled sideways is drawn from its first column shown). Eight guards at the drawn screen (`crates/pathlamp-tui/tests/far_column.rs`, 71a72e5a); on the code before that commit the five that look at the text fail. Full `ci`: 14,240 passed, 0 failed.
