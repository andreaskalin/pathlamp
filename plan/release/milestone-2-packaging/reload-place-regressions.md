# The place held over a reload is cheap, and gives way to a jump

As a reader following an agent's changes
I want a reload that jumps to the change to show the change
so that keeping my place never hides what I follow, or makes me wait.

## Refinement

* **Found 2026-12-19** by the day's review; both came with
  reload-keeps-screen the same day.
* **A jump after the reload:** with `user.follow` on, a change to the
  open file causes a reload and then a jump to the changed line, and the
  view catches up once after both. `follow` (`crates/pathlamp-tui/src/view.rs`,
  about lines 1962 and 2026) takes that for a plain reload and puts the
  old cursor's row and screen row on the new line. Proven with wrapped
  lines: the start of the changed line is above the screen (4 of 4 runs;
  before the story it was the first row). The same holds for any command
  that reloads and then jumps.
* **A long last line:** `show_held` asks `locate_from(line + 1)`. With the
  cursor on the last source line there is none, and the window grows
  until it holds every piece of that line. One `doc.reload`, release
  build: 85 ms for a last line of 1 MB, 348 ms for 4 MB, 1.45 s for 16 MB;
  13, 18 and 38 ms when a short line follows. Debug: 0.5, 2.1 and 8.5 s;
  40, 51 and 103 ms before the story. It breaks the rule that no command
  blocks the loop longer than a frame, at every save.

## Acceptance criteria

- [ ] A reload followed by a jump in the same catch-up shows the target
      as the jump alone would, for wrapped and unwrapped text, by
      `user.follow`'s path and by commands.
- [ ] A reload with the cursor on a last line of 16 MiB stays within the
      bound of `long_line_budget.rs`, in a budget test of its own.
- [ ] The tests of reload-keeps-screen and reload-place-while-formatting
      pass unedited.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
