# A step to the next heading at the end goes nowhere

As a reader at the end of a code or JSON file
I want "next heading" to do nothing when there is none
so that the key does not throw me back.

## Refinement

* **Found 2026-12-19** by the review of goto-bottom-long-last-line; older
  for `G`, new that day for `end`.
* In source-like documents whose last source line takes several rows,
  `view.goto` `target=heading` `direction=next` from the last row goes to
  the first row of that line (one-line JSON shown formatted: from row 47
  to 0, the start of the document). `docs/commands.md` says that it does
  nothing at the last one. The outline answers the cursor's own line when
  there is nowhere to go, and `locate` gives its first row
  (`crates/pathlamp-tui/src/motion.rs`, the `Block | Heading` arm).
* Also there: in a wrapped directory pane with a name longer than the
  screen, `j` after `end` goes to the name's first row, off the screen
  (`scroll`, `if by_entry`).

## Acceptance criteria

- [x] A next heading or block with nowhere to go moves neither cursor nor
      top, in code, text, JSON and JSON Lines; the same for the previous
      one at the start.
- [x] `j` on the last entry of a wrapped directory keeps the cursor on the
      screen.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

## Test writer's notes

Tests: `crates/pathlamp-tui/tests/heading_step_at_end.rs`. No existing
test was changed.

### Today

* Only `heading` in documents whose entries come from the outline (code,
  text, JSON, JSON Lines) is wrong: with no entry that way the view goes
  to the first row of the cursor's line. Also with `count=0`, in the
  contents pane (`j`), and with the column cursor.
* `block` everywhere and both targets in markdown are right: guards.
* A count larger than what is left goes to the last one: kept (guard).
* The second criterion (`j` in a wrapped directory) is met by
  list-cursor-by-entry: guard.

### Rules the tests hold

* A previous heading from a later row of the first entry's line, or of
  the lines above it, stays: it does not go to that line's first row.
* A previous `block` from a later row of the first block goes to the
  block's first row today, as in markdown. Not pinned either way.

## Settled by the orchestrator (2026-12-23)

* From a later row of the first entry's line, "previous heading" goes
  nowhere: the entry shown is the one the cursor is on.
* "Previous block" inside the first block goes to its first row, as today.

**Verified (orchestrator, 2026-12-23):** done together with its neighbour
(heading-step-at-last-line and format-and-abort-place, one branch): `xtask
red` 3 of 3; full `xtask ci` passed. The implementer left the acceptance tests
unchanged; the orchestrator corrected one that asked a step to pass by a real
heading. An opus review found two defects in the search part (a jump taken for
the end of the search, and all matches read as JSON on the main loop), fixed
with red tests first; its cases and 205 random sequences were run again: every
difference from `main` is one the stories ask for.
