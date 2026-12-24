# `n` keeps the direction of the search, and Enter on an empty line repeats it

As a reader used to `less` and vim
I want `n` and an empty `/` to do what they do there
so that my fingers are right.

## Refinement

* **Decided (P108, Andreas 2026-12-24):** as `less` and vim.
* After `?pattern` Enter, `n` goes to the match before and `N` to the one
  after; today `n` always goes forward. `search.next` goes on in the direction
  of the last accepted search and `search.prev` against it; a search by command
  has its `direction` too.
* Enter on an empty `/` or `?` line repeats the last accepted search of the
  document, from the cursor, in the direction of the prompt, which is then the
  direction of `n`; today it cancels. With no search before, it says so as `n`
  does, and closes the prompt. Backspace on an empty line and Escape are as
  before.
* To find out: what `n` does while a search is typed or by command in
  progress; a count; the `less` profile; what the status line says of the
  direction; whether the last pattern of another document counts (in vim it
  does; here a search belongs to its document).

## Acceptance criteria

- [x] `n` and `N`, with and without a count, after `/` and after `?`, and after
      `search.start direction=backward` and `search.accept`.
- [x] Enter on an empty line as above, by key and by `prompt.accept`: the
      match, the history entry, the highlights, `n` afterwards.
- [x] The descriptions of `search.next`, `search.prev`, `prompt.accept`, the
      help sheet and the user guide say it.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After
  command-prompt-keeps-column. Reviewed before its merge.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Settled by the orchestrator (2026-12-24)

* While a search is typed `n` is text, and `search.next` by command does what
  it does today. A count works as today, in the new direction. The `less`
  profile is the same. The status line says nothing new.
* A search still belongs to its document: `n` and an empty line in a document
  with no search of its own say so, though `less` and vim carry the pattern
  over. That would be a story of its own.
* An empty line after `/` makes the direction forward and after `?` backward,
  for `n` afterwards too, as in `less` and vim. `n` and `N` never change it.

## Test writer's notes (2026-12-24)

* Red: `search_direction.rs` (core and tui), `search_empty_line.rs` and
  `search_repeats_said.rs` (tui). Already right:
  `search_direction_guards.rs` (core), `search_empty_line_guards.rs`
  (tui).
* One existing test pins the old `n`:
  `an_accepted_search_replaces_the_one_before` in
  `search_prompt_gives_back_guards.rs`, its `?` case: after `?yy`, `n`
  from the first line wraps to line 18, not 8.
* Not fixed by a test: whether `prompt.accept` on an empty line with no
  search before answers with the error of `search.next` or succeeds; what
  an empty line does when the last pattern no longer matches (after a
  reload); which way `search.next` goes during a search in progress over
  an accepted backward one.
* Left to the implementer: the help sheet (its labels, "next match" and
  "previous match", stay true), the sentence in the user guide, and
  `docs/commands.md`, generated.

## Settled after the tests (2026-12-24)

* With no search before, and when the last pattern no longer matches, an empty
  line closes the prompt and answers with the error `n` gives
  (`search.no_pattern`, or the one for no match), which the status line shows.
  The description of `prompt.accept` says that this one closes the prompt.
* `search.next` during a search in progress goes forward, as today.
* The orchestrator changed the `?` case of
  `an_accepted_search_replaces_the_one_before`, which had the old `n`.

## Implementer's notes (2026-12-24)

* The direction is kept with the document's last accepted search
  (`Searched` in the core's `commands/open.rs`).
* The repeated search steps as `n` does: a match the cursor is on does not
  count, so `/` Enter right after a search goes to the next one. It starts
  where the session's cursor was before the prompt put the search at the
  start of the line.
* `prompt.accept` calls `repeat_search`, a function of the core for the
  client beside `search_number`, not a command: `search.start` takes a
  pattern, and counts a match at the cursor.
* Refused, it leaves the direction as it was too.
* **Open:** `enter_on_an_empty_question_mark_line_repeats_the_search_backward_in_every_profile`
  (`search_empty_line.rs`) fails. It expects `n` to go from line 15 to 5,
  past the `NEEDLE` on line 10, which smart case matches; two other tests
  of the file expect 10 there. With 10 in it the file passes.
* The help sheet's labels, "next match" and "previous match", are left.

* The orchestrator corrected one expectation in `search_empty_line.rs` after
  the implementation: from line 15 `n` goes back to `NEEDLE` on line 10, not to
  line 5, as the other tests of the file say.

## Review before the merge (2026-12-24)

* An opus review compared the branch with `less` 668 and vim 9.1 in tmux and
  with `n` in some 8,200 random cases: no wrong behaviour. Corrected: Enter on
  an empty line copied the whole document (374 ms in a file of 155 MB, `n` 15
  ms), and so did accepting a typed search, on `main` too.
* **Accepted:** a count before an empty line (`2/` Enter) is dropped, as before
  a typed pattern; `less` and vim count.
* Older, found on the way: the `/` prompt searches for plain text, where `less`
  and vim take a pattern (the user guide said it did); after a resize of the
  terminal the session's cursor sometimes goes from the match to the start of
  its line.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 5 of 5 in two runs;
full `xtask ci` passed, again after the correction from the review. The
orchestrator corrected one expectation of the test writer and one older test
that had the old `n`. The correction from the review (no copy of the document)
is of cost only: the reviewer measured the same change in a trial, and it has no
test of its own.
