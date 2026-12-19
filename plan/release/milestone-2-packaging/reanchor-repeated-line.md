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

- [x] Lines inserted, removed or changed elsewhere in the file: the cursor
      stays on its own line when that is blank, a lone `}`, or one of
      several equal lines (unit tests, and a property test over random
      texts with many repeated lines and one edit away from the line).
- [x] The line itself removed: the cursor goes to a neighbour, not to a
      twin far away.
- [x] End to end in the viewer: code and `blocks.md` with lines inserted
      above keep the cursor on its text and its row of the screen.
- [x] The cost is bounded for a large file of equal lines (16 MiB), in a
      budget test.

## Execution notes

* **Crates:** pathlamp-nav, pathlamp-tui (tests). **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
* **The writer's tests corrected (orchestrator, 2026-12-19):** four had a
  wrong premise, found by the implementer. Two counted the lines of the
  code text one off, one compared the status line, and one called two
  equal neighbourhoods different. Corrected, all four fail on the code of
  `main` because the cursor does not follow its text.

## As built (2026-12-19)

* **Where.** `crates/pathlamp-nav/src/lines.rs` (new) answers which line
  of the new text is a given old one; `anchor.rs` turns that into a place
  and a stage. `ReAnchor::new(old, new, headings…)` holds what the places
  of one reload share; `Open::reload` makes one for the location, the
  history, the marks and their top lines. `re_anchor` and
  `re_anchor_location` remain, for a single place.
* **The rule.**
  1. The whole lines both texts have in common at the top and at the
     bottom are counted once, byte for byte. A line with eight of them on
     either side, or the edge of the text, is found at once.
  2. Any other line is looked up by its trimmed text (the first 120
     bytes) among the lines in between. Its occurrences are ranked by: on
     how many sides the next line is the same; whether a cut line is the
     same to its end; how many lines in a row are the same, at most eight
     a side (reaching the edge of both texts counts as eight).
  3. A tie goes to the one nearest to the expected line: counted from the
     nearest line surely kept, one in common at the top or the bottom or
     one that both texts have once.
  4. An occurrence that agrees better with another old line is that
     line's own and is passed over.
  5. A blank line is found as itself the same way; when it is gone, the
     nearest line above it with text is looked for, as before.
* **A moved line or a twin.** With no neighbour in common a line is
  followed only when its text is not blank and occurs once in each text.
  Then no other line can be meant: it was moved, or all its neighbours
  were edited. A text that occurred twice in the old one may be the
  other one's, so the later stages decide. A moved block keeps its
  repeated lines too, because they have each other as neighbours.
* **The exact stage** could return a twin: in records of equal length, one
  inserted above puts another record's same bytes at the old offset. It
  now gives way when the line is found elsewhere with a neighbour beside
  it.
* **Bounds.** At most the 10 000 nearest occurrences of a line are looked
  at, the best 16 are tried against other old lines, and a surely kept
  line is looked for within 1000 lines.
* **Times** (development machine; before is `main`):

  | What | debug before | debug after | release before | release after |
  | --- | --- | --- | --- | --- |
  | `doc.reload`, 1 MiB, 1000 history entries, changed at both ends | 4.9 s | 0.10 s | 0.57 s | 0.03 s |
  | the same, every other line changed | 5.1 s | 1.4 s | 0.64 s | 0.11 s |
  | the places alone, file unchanged | - | 0.7 ms | - | 0.3 ms |
  | one place in 16 MiB of blank lines | - | 0.42 s | - | 0.10 s |
  | one place in 16 MiB of `}` lines | - | 0.21 s | - | 0.06 s |

  An unchanged file builds no index. The worst text tried, 1 MiB of
  nothing but `}` and blank lines with every 13th changed, takes 0.66 s
  for 1000 entries in release. Budget tests:
  `full_history_budget.rs` in pathlamp-nav (1000 entries), and
  `reload_history_budget.rs` in pathlamp-core through `doc.reload` with
  100 entries, which bounds that the work is shared, not the time of a
  full history.
* **Left as it is.**
  * The line stage uses the old line number also when lines were inserted
    above. A line removed from code, with others inserted above it,
    therefore lands off its neighbours by that many lines.
  * `nav.goto` copies the whole open document for each jump
    (`load_stamped` in `crates/pathlamp-core/src/commands/doc.rs`), about
    20 ms in a 1 MiB file.
  * In runs of equal lines (blank lines, equal list items) from which one
    was removed, which one is gone cannot be told.

## Verified (2026-12-19)

Orchestrator: `xtask red`: 5 of 5 red commits red; `ci --affected` passed;
the budgets run again in release: one place in 16 MiB 55 and 118 ms, a
reload with a history 32 to 78 ms. Merged and ticked.
