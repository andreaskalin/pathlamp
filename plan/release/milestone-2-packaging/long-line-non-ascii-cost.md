# A very long line of text that is not ASCII opens within the budget

As a reader who opens a one-line file of several megabytes that is not
plain ASCII (minified JavaScript with non-ASCII strings, a log line of
another script)
I want it to open, and wrapping to turn off, within a frame
so that such a line stalls the viewer no more than an ASCII one does.

## Refinement

* **Found 2026-12-15** by long-line-layout-cost (the viewer half): the
  window now counts pieces, and a 16 MiB ASCII line is within the
  budget on every turn. On a 16 MiB line that is not ASCII two turns
  are not (100 by 30, debug / release, a machine shared with a mutants
  run):
  * the open: 638-1031 ms / 104-177 ms;
  * turning wrapping off: 859-1664 ms / 113-185 ms.

  Wrap on (101-178 / 14-22 ms) and a page scroll (2-4 / 0 ms) are
  within it. The two turns are the ignored test in
  `crates/pathlamp-tui/tests/long_line_budget.rs`
  (`a_line_of_16_mib_with_text_that_is_not_ascii_opens_and_turns_wrapping_off_within_the_budget`).
* **Why** (long-line-layout-cost's "As built"; both are the layout
  half's, `crates/pathlamp-layout`):
  * the piece table (`pathlamp_layout::pieces`, `cut_starts`) walks
    every grapheme of the whole line and counts its characters to find
    the cuts and their start columns: 448 ms in debug, 45 ms in
    release;
  * a chopped piece (wrapping off: one row of up to 16 KiB) is measured
    by laying it out and then laid out again, about 3.5 ms in release
    and 30 ms in debug; a screen of 28 chopped rows alone is 100 ms /
    800 ms.
* The ASCII wrap-off turn shares the second cause at a smaller cost
  (260-289 ms debug, 34-37 ms release); fixing it here gives the
  test's bound more room on CI runners.
* **Adjust before dispatch** (a strong model, against the code): the
  likely shape is finding a cut without walking the line from its
  start (a cut at a byte boundary moved to the next grapheme boundary,
  the start column counted lazily, or kept from a cheap count that
  does not segment graphemes), and laying a chopped piece out once,
  its width taken from that layout. Split if over 8 points.

## Acceptance criteria

- [ ] The ignored test in `long_line_budget.rs` runs (no `#[ignore]`)
      and passes, within the bound the test has (2 s debug, 400 ms
      release, chosen for CI runners in long-line-layout-cost).
- [ ] The window-equivalence properties
      (`crates/pathlamp-tui/src/window_tests/property.rs`) and the
      layout's piece properties still hold: every row maps to its
      source, start columns included.

## Execution notes

* **Depends on:** long-line-layout-cost (merged).
* **Crates:** pathlamp-layout (pieces, chopped layout), pathlamp-tui
  (tests).
* **Points:** 5 (estimate before adjustment).
* **Model:** opus.
