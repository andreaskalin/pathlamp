# Escape after several reloads gives the place the view would have

As a reader with a prompt open while a file changes several times
I want Escape to leave me where I would have been without the prompt
so that the prompt costs me nothing.

## Refinement

* **Found 2026-12-24** by the second review of typed-place-after-resize. After one
  reload no difference in some 8,000 rounds. After two and three reloads the `:`
  prompt and the finders differ in 16 and 31 of some 450 rounds each (10 and 12
  before that story): the prompt compares the text it opened in with the last one
  in a single step, the view goes reload by reload. For `/` it is the top row
  only, by 1 to 5 rows.
* Direction: the prompt's place is brought along at each reload, as the search's
  is (`took_over_reload` in `crates/pathlamp-tui/src/search_mode.rs`).

## Acceptance criteria

- [ ] After one to three reloads with a prompt open, Escape gives the row, the top
      row and the session's place of the same reloads without a prompt; a property
      test, for each kind of prompt.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  changed-line-with-new-number, which removes some of the cases.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
