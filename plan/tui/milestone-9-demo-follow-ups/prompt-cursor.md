# The prompt shows its cursor

As a user editing a command line
I want to see where the cursor is
so that I can go back and fix a typo.

## Refinement

* Bug found on the term 4 demo (2026-10-10): Andreas went back with
  the arrows in `:term mouse enable=false` and saw no cursor.
* Cause: `prompt::draw` draws the cell under the cursor in the
  `status` style with the `reversed` modifier added, but `status` is
  already reversed (themes are foreground-only; the status line is
  drawn with the `reverse` attribute). Adding it again changes
  nothing, so the cursor cell looks like every other cell.
* The cursor cell is the one cell of the prompt row that is **not**
  reversed. At the end of the line it is a blank cell, which then
  shows as a gap in the bar; that is the cursor.
* Where the `status` style is not reversed (a theme that says so),
  the cursor cell is underlined.
* **Known limit:** the drawing code sees styles, not terminal
  capabilities. On a terminal with neither reverse video nor
  underline the cursor cell can look like its neighbours; the bold
  fallback belongs with the terminal tiers (term 5).

## Acceptance criteria

- [x] With the prompt open on `abc` and the cursor on `b`, the cell
      of `b` in the frame has a different style from the cells of `a`
      and `c` (virtual client; compare the cells, not a snapshot).
- [x] The same with the cursor at the end of the line: the cell after
      `c` differs from the rest of the row.
- [x] The search prompt (`/`) and the pane prompts (`f`, `/` in a
      pane) show it too.
- [x] In a theme or tier where `status` is not reversed, the cursor
      cell still differs.

## Execution notes

* **Crates:** codeless-tui (prompt.rs).
* **Commands:** none.
* **Depends on:** tui/milestone-4 line-editor.
* **Model:** haiku.
