# A blank or repeated line is found again after an edit above

As a reader of a file an agent is editing
I want my place kept also on a line that occurs more than once
so that lines inserted above do not move me off what I read.

## Refinement

* **Found 2026-12-19** by reload-place-markdown; older than that day.
* `re_anchor` (`crates/pathlamp-nav/src/anchor.rs`) finds the cursor's
  line by its text only when that occurs once in the new text. A blank
  line takes the line above it. A lone `}`, an empty line or a list item
  that occurs twice falls through to the heading (in `blocks.md`, two
  lines inserted above take the cursor from line 30 to line 5) or, in
  code, to the old line number, so the text moves under the cursor.
* reanchor-snippet-line left this open ("still ambiguous: not guessed")
  and allowed a tie-break. **Decided (orchestrator, 2026-12-19):** a
  repeated line is told from its twins by the lines around it. The
  occurrence whose neighbours above and below agree with the old text's
  best is taken; a tie between equally good ones goes to the one nearest
  the old place shifted by what was inserted or removed above it. With no
  neighbour in common the later stages decide as now.
* The stage is still `text`: no change to `doc.reload`'s result or to the
  status line. `docs/configuration.md` ("Files that change") says "when
  that occurs once in the new file" and is updated.
* The same function serves history, marks and the top line of the view.

## Acceptance criteria

- [ ] Lines inserted, removed or changed elsewhere in the file: the cursor
      stays on its own line when that is blank, a lone `}`, or one of
      several equal lines (unit tests, and a property test over random
      texts with many repeated lines and one edit away from the line).
- [ ] The line itself removed: the cursor goes to a neighbour, not to a
      twin far away.
- [ ] End to end in the viewer: code and `blocks.md` with lines inserted
      above keep the cursor on its text and its row of the screen.
- [ ] The cost is bounded for a large file of equal lines (16 MiB), in a
      budget test.

## Execution notes

* **Crates:** pathlamp-nav, pathlamp-tui (tests). **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
* **The writer's tests corrected (orchestrator, 2026-12-19):** four had a
  wrong premise, found by the implementer. Two counted the lines of the
  code text one off, one compared the status line, and one called two
  equal neighbourhoods different. Corrected, all four fail on the code of
  `main` because the cursor does not follow its text.
