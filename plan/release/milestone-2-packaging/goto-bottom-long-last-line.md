# Going to the bottom keeps the cursor on the screen

As a reader of a file whose last line wraps to many rows
I want `view.goto` `target=bottom` to put the cursor where I look
so that the next motion or reload does not move the screen.

## Refinement

* **Found 2026-12-19** by reload-place-regressions (reproduced): the top
  goes to the end of the line, the cursor to its first row, off the
  screen. A reload then goes to the cursor.

## Acceptance criteria

- [ ] After `target=bottom` the cursor is on a row of the screen, for a
      last line longer than the screen, wrapped, and formatted.
- [ ] A file whose last line has one row behaves as before.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
