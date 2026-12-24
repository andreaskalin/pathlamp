# A reload keeps the cursor on its character when lines above it go away

As a reader in the cursor mode
I want the cursor on the same word after lines above it were removed
so that a selection or a lookup starts where I was.

## Refinement

* **Found 2026-12-20** by search-return-place; older by the code
  (`main` does the same steps), not run there.
* When a reload moves the cursor's character to a row above the top of the
  screen, the cursor stays on the top row, on other text; the next new
  layout then goes to the right character. `place_column` and then `settle`
  in `show_reloaded` (`crates/pathlamp-tui/src/held.rs`).
* Seen at 25 columns by 7 rows: a markdown paragraph, the cursor in "zeta"
  on its second row, a reload with the three lines above it removed: the
  cursor is on column 39 of the line, not 16.

## Acceptance criteria

- [x] In that case, and with lines removed inside a wrapped paragraph, the
      cursor is on its character after the reload and the character is on
      the screen.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

Tests: `reload_above_top.rs` (5, all red on b21dfd69) and
`reload_above_top_guards.rs` (3, green), in `crates/pathlamp-tui/tests/`.
No existing test was changed.

* The fault is still there: at 25 by 7, the cursor in `zeta`, three lines
  above removed, the cursor is on column 41, not 16.
* It needs joined lines, so only Markdown shows it. In text and code with
  wrapped lines a source line begins a row whatever is above it: guards.
* The cursor mode off has no character to keep: not tested.

## Implementer's notes (2026-12-24)

* **Cause:** `show_reloaded` (`held.rs`) put the cursor on its character and
  then brought it inside the screen of the row counted before, which left it on
  other text. Now the screen goes with the character, which keeps its row of
  the screen where the document allows it.
* The same happened below the screen, when lines were added above in the same
  paragraph: `reload_below_bottom.rs`.
* The comparison with `main` is in typed-place-after-resize.

**Verified (orchestrator, 2026-12-24):** made-with-ai-said,
typed-place-after-resize and reload-character-above-top were merged together:
full `xtask ci` passed on the combination, and `xtask red` for every red commit
of both branches (1 and 18). The two place stories had two opus reviews, whose
findings were corrected red tests first, and a re-check that found nothing to
stop the merge; what it left is in long-line-reload-cost and
prompt-over-several-reloads. The publish dry run and a trial install passed.
