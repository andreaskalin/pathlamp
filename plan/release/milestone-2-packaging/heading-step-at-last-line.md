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

- [ ] A next heading or block with nowhere to go moves neither cursor nor
      top, in code, text, JSON and JSON Lines; the same for the previous
      one at the start.
- [ ] `j` on the last entry of a wrapped directory keeps the cursor on the
      screen.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).
