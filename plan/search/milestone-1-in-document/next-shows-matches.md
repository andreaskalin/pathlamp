# The next match is highlighted

As a reader
I want `n` and `N` to show the matches they step through
so that I can resume a search I left with Esc, or after `search.clear`,
without typing the pattern again to see the highlights.

Found by Andreas on 2026-10-17: after `/pattern` and Esc, `n` goes to
the next match but nothing is highlighted. Decided by him the same day:
`n` and `N` always turn the highlights of the pattern they search back
on, as less's `n` does after `ESC-u` (option a; the other option,
Esc forgetting the pattern as vim does, was not taken).

## Refinement

* *What exists.* `crates/codeless-core/src/commands/search.rs`:
  `step_match` (behind `search.next` and `search.prev`) takes
  `open.last_query()`, computes `find(&document.text, query)` and moves
  the cursor, but leaves the highlights as they are. `search.abort` and
  `search.clear` empty them with `open.set_highlights(path, Vec::new())`
  and keep the last query, so the next step finds matches that
  `search.matches` does not report (checked: `search.start`,
  `search.abort`, `search.next` jumps, `search.matches` is empty). The
  viewer's `search_marks::refresh` asks `search.matches` after each
  dispatch, so once the core holds the matches the viewer draws them
  with no client change.
* *Change.* `step_match` stores the matches it computed as the
  current document's highlights (`set_highlights`), so after any
  `search.next` or `search.prev` that finds a match, `search.matches`
  returns every match of the pattern it searched. A step that fails
  (no pattern, no match) changes nothing.
* *Descriptions.* `search.clear`'s says the matches stay empty
  until the next `search.start`, `search.update`, `search.next` or
  `search.prev`; `search.next`'s and `search.prev`'s say they make the
  pattern's matches the highlighted ones. `search.matches`'s "after
  `search.clear` or `search.abort`, `matches` is empty" gains "until
  the next step". The command reference is regenerated, never edited
  by hand. `docs/command-signatures.md` does not change (the result
  shape is the same).
* No key, no option, no contract change.

## Acceptance criteria

- [x] After `search.start`, `search.abort`, `search.next`,
      `search.matches` returns every match of the aborted pattern
      (same count and ranges as during the search).
- [x] After `search.start`, `search.accept`, `search.clear`,
      `search.prev`, `search.matches` returns every match again.
- [x] A `search.next` with no pattern (1002 `search.no_pattern`) or no
      match (1002 `search.no_match`) leaves `search.matches` as it was.
- [x] On the virtual client: `/` a pattern, Esc, `n`: the matches on
      screen are drawn reversed (as `search_highlight.rs` checks them
      after Enter).
- [x] The existing search tests pass; any test that pinned "no
      highlights after abort then next" is a test of the bug and is
      reported, not silently changed.

## Execution notes

* **Crates:** codeless-core (`commands/search.rs`). Tests:
  `crates/codeless-core/tests/search.rs`, `crates/codeless-tui/tests/
  search_highlight.rs`.
* **Commands:** `search.next`, `search.prev` (behaviour),
  `search.clear`, `search.matches` (descriptions).
* **Depends on:** search 1 (done).
* **Model:** sonnet.
* **Points:** 2.
* **Split roles:** no.

## As built (2026-10-17)

`step_match` in `crates/codeless-core/src/commands/search.rs` now calls
`open.set_highlights` with the matches it computed, after it has moved
the cursor; a failed step returns before that, so it changes nothing.
The descriptions of `search.next`, `search.prev`, `search.matches` and
`search.clear` say so. No generated command reference is checked in
under `docs/`, so there was nothing to regenerate. No existing test
pinned the old behaviour.

Tests: `a_step_after_abort_highlights_the_matches_of_the_aborted_pattern`,
`a_step_after_clear_highlights_the_matches_again` and
`a_failed_step_leaves_the_matches_as_they_were` in
`crates/codeless-core/tests/search.rs`;
`n_after_escape_marks_the_matches_again` in
`crates/codeless-tui/tests/search_highlight.rs`.

## Verified by the orchestrator (2026-10-17)

Red check 1 of 1; `cargo fmt --check`, clippy and `cargo xtask ci`
pass after rebasing on `main`. Merged.
