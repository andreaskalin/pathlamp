# Back goes to the row left also when the file changed above it

As a reader of files that an agent edits
I want Back to show the row I left
so that I go on reading there.

## Refinement

* **Found 2026-12-24** by the review of resize-keeps-match. In one long wrapped
  line, with the session on a match further up in it: open another document,
  lines are added above in the first one, `nav.back`: the cursor goes to the
  match's row and not to the row left. Without a change of the file the screen is
  right.
* Cause: `show_hinted` in `crates/pathlamp-tui/src/place.rs` drops the
  `cursor_row` of the entry (P107) when the offset is not the start of its line.
  Older by one route (`/word` Enter, `n`, Space); resize-keeps-match keeps the
  match in more cases, so links and scrolls meet it too.

## Acceptance criteria

- [ ] The two routes of the review (a link followed; paging in one long line) and
      the older one come back to the row left, on its row of the screen.
- [ ] The session is still at the match, so `n` goes on from it.

## Execution notes

* **Crates:** pathlamp-tui.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
