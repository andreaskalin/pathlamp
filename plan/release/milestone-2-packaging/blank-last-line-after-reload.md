# The view and the session are on one line when the line left is blank now

As a reader whose file changed
I want the cursor I see to be the place that marks and `n` go by
so that they do what I expect.

## Refinement

* **Found 2026-12-24** by the implementer of panes-keep-match, older: when the
  line a place is on is blank in the new text, often the last one, the view shows
  the cursor on another line than the session has. `nav.goto` and `nav.back` to a
  blank last line do the same, and so does a reload.

## Acceptance criteria

- [ ] After `nav.goto`, `nav.back` and a reload to a blank line, also the last
      one, `session.info` and `view.info` give one line, and the row is shown.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
